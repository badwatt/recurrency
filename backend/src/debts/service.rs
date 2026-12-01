use chrono::{Datelike, Utc};
use rust_decimal::Decimal;
use sqlx::PgPool;
use uuid::Uuid;

use crate::accounts::service::AccountService;
use crate::categories::service::CategoryService;
use crate::debts::models::{
    CreateDebtRequest, DEBT_TYPE_AUTOMATIC, DEBT_TYPE_MANUAL, Debt, DebtPayment, DebtResponse,
    RecordDebtPaymentRequest, UpdateDebtRequest, validate_debt_type,
};
use crate::shared::error::{AppError, AppResult};
use crate::subscriptions::models::{
    CreateSubscriptionRequest, Recurrence, UpdateSubscriptionRequest,
};
use crate::subscriptions::recurrence::{
    first_payment_change, next_occurrence_on_or_after, validate_recurrence,
};
use crate::subscriptions::service::SubscriptionService;
use crate::one_off_payments::models::CreateOneOffPaymentRequest;
use crate::one_off_payments::service::OneOffPaymentService;

#[async_trait::async_trait]
pub trait DebtServiceTrait: Send + Sync {
    async fn create(&self, user_id: Uuid, req: CreateDebtRequest) -> AppResult<DebtResponse>;
    async fn get_all(&self, user_id: Uuid) -> AppResult<Vec<DebtResponse>>;
    async fn get_by_id(&self, user_id: Uuid, id: Uuid) -> AppResult<DebtResponse>;
    async fn update(
        &self,
        user_id: Uuid,
        id: Uuid,
        req: UpdateDebtRequest,
    ) -> AppResult<DebtResponse>;
    async fn delete(&self, user_id: Uuid, id: Uuid) -> AppResult<()>;
    async fn record_payment(
        &self,
        user_id: Uuid,
        id: Uuid,
        req: RecordDebtPaymentRequest,
    ) -> AppResult<DebtResponse>;
    async fn payments(&self, user_id: Uuid, id: Uuid) -> AppResult<Vec<DebtPayment>>;
    async fn delete_payment(
        &self,
        user_id: Uuid,
        id: Uuid,
        payment_id: Uuid,
    ) -> AppResult<DebtResponse>;
}

pub struct SqlxDebtService {
    pool: PgPool,
}

impl SqlxDebtService {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait::async_trait]
impl DebtServiceTrait for SqlxDebtService {
    async fn create(&self, user_id: Uuid, req: CreateDebtRequest) -> AppResult<DebtResponse> {
        DebtService::create(&self.pool, user_id, req).await
    }
    async fn get_all(&self, user_id: Uuid) -> AppResult<Vec<DebtResponse>> {
        DebtService::get_all(&self.pool, user_id).await
    }
    async fn get_by_id(&self, user_id: Uuid, id: Uuid) -> AppResult<DebtResponse> {
        DebtService::get_by_id(&self.pool, user_id, id).await
    }
    async fn update(
        &self,
        user_id: Uuid,
        id: Uuid,
        req: UpdateDebtRequest,
    ) -> AppResult<DebtResponse> {
        DebtService::update(&self.pool, user_id, id, req).await
    }
    async fn delete(&self, user_id: Uuid, id: Uuid) -> AppResult<()> {
        DebtService::delete(&self.pool, user_id, id).await
    }
    async fn record_payment(
        &self,
        user_id: Uuid,
        id: Uuid,
        req: RecordDebtPaymentRequest,
    ) -> AppResult<DebtResponse> {
        DebtService::record_payment(&self.pool, user_id, id, req).await
    }
    async fn payments(&self, user_id: Uuid, id: Uuid) -> AppResult<Vec<DebtPayment>> {
        DebtService::payments(&self.pool, user_id, id).await
    }
    async fn delete_payment(
        &self,
        user_id: Uuid,
        id: Uuid,
        payment_id: Uuid,
    ) -> AppResult<DebtResponse> {
        DebtService::delete_payment(&self.pool, user_id, id, payment_id).await
    }
}

pub struct DebtService;

impl DebtService {
    pub async fn create(
        pool: &PgPool,
        user_id: Uuid,
        req: CreateDebtRequest,
    ) -> AppResult<DebtResponse> {
        let debt_type = req.debt_type.trim().to_lowercase();
        if !validate_debt_type(&debt_type) {
            return Err(AppError::BadRequest(
                "Debt type must be manual or automatic".to_string(),
            ));
        }
        if req.total_amount <= Decimal::ZERO {
            return Err(AppError::BadRequest(
                "Debt amount must be greater than zero".to_string(),
            ));
        }
        if req.name.trim().is_empty() {
            return Err(AppError::BadRequest("Debt name is required".to_string()));
        }
        let account_id = if req.account_id.is_nil() {
            AccountService::get_default(pool, user_id).await?.id
        } else {
            AccountService::get_by_id(pool, user_id, req.account_id)
                .await?
                .id
        };
        let category_id = match req.category_id {
            Some(id) => CategoryService::get_by_id(pool, user_id, id).await?.id,
            None => CategoryService::get_default(pool, user_id).await?.id,
        };

        let start_date = req
            .first_payment
            .or(req.start_date)
            .unwrap_or_else(|| Utc::now().date_naive());
        let mut payment_days = req.payment_days.clone();
        if debt_type == DEBT_TYPE_AUTOMATIC {
            if payment_days.is_empty() {
                payment_days.push(start_date.day() as u8);
            }
            payment_days.sort_unstable();
            payment_days.dedup();
            if payment_days.iter().any(|day| *day > 31) {
                return Err(AppError::BadRequest(
                    "Payment days must be 0-31 (0 = last day)".to_string(),
                ));
            }
        }
        let recurrence = req.recurrence.clone().unwrap_or_else(|| Recurrence {
            interval: 1,
            unit: "month".into(),
            days: payment_days.clone(),
            ..Default::default()
        });
        if debt_type == DEBT_TYPE_AUTOMATIC {
            validate_recurrence(&recurrence)?;
            if recurrence.unit == "month" {
                payment_days = recurrence.days.clone();
            }
        }
        let frequency = match recurrence.unit.as_str() {
            "day" => "daily",
            "week" => "weekly",
            "year" => "yearly",
            _ => "monthly",
        };
        let schedule_day = match recurrence.unit.as_str() {
            "month" => recurrence
                .days
                .first()
                .map(|day| if *day == 0 { 31 } else { i16::from(*day) }),
            "week" => recurrence.weekdays.first().map(|day| i16::from(*day)),
            "year" => recurrence.dates.first().map(|date| i16::from(date.day)),
            _ => None,
        };
        let schedule_month = recurrence.dates.first().map(|date| i16::from(date.month));
        let (monthly_payment, next_payment_date, subscription_id) = if debt_type
            == DEBT_TYPE_AUTOMATIC
        {
            let monthly = req.monthly_payment.ok_or_else(|| {
                AppError::BadRequest("Automatic debts need a monthly payment".to_string())
            })?;
            if monthly <= Decimal::ZERO {
                return Err(AppError::BadRequest(
                    "Monthly payment must be greater than zero".to_string(),
                ));
            }
            let subscription = SubscriptionService::create(
                pool,
                user_id,
                CreateSubscriptionRequest {
                    kind: "subscription".to_string(),
                    name: req.name.clone(),
                    amount: monthly,
                    currency: req.currency.clone(),
                    frequency: frequency.to_string(),
                    schedule_day,
                    schedule_month,
                    recurrence: Some(recurrence.clone()),
                    is_active: Some(true),
                    start_date,
                    first_payment: req.first_payment,
                    end_date: None,
                    account_id,
                    category_id: Some(category_id),
                    notes: Some("Automatic debt payment".to_string()),
                    logo_url: req.logo_url.clone(),},
            )
            .await?;
            let next = req
                .first_payment
                .or_else(|| next_occurrence_on_or_after(start_date, &recurrence, start_date, None))
                .unwrap_or(start_date);
            (Some(monthly), Some(next), Some(subscription.id))
        } else {
            (None, None, None)
        };

        let debt = sqlx::query_as::<_, Debt>(
            r#"
            INSERT INTO debts (id, user_id, account_id, category_id, name, currency,
                total_amount, remaining_amount, debt_type, monthly_payment,
                payment_days, recurrence, start_date, next_payment_date, subscription_id, is_active, notes, logo_url, created_at, updated_at)
            VALUES ($1,$2,$3,$4,$5,$6,$7,$7,$8,$9,$10,$11,$12,$13,$14,true,$15,$16,$17,$17)
            RETURNING *
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(user_id)
        .bind(account_id)
        .bind(category_id)
        .bind(req.name.trim())
        .bind(req.currency.to_uppercase())
        .bind(req.total_amount)
        .bind(&debt_type)
        .bind(monthly_payment)
        .bind(sqlx::types::Json(&payment_days))
        .bind(sqlx::types::Json(&recurrence))
        .bind(start_date)
        .bind(next_payment_date)
        .bind(subscription_id)
        .bind(req.notes)
        .bind(req.logo_url)
        .bind(Utc::now())
        .fetch_one(pool)
        .await?;
        Ok(debt.into())
    }

    pub async fn get_all(pool: &PgPool, user_id: Uuid) -> AppResult<Vec<DebtResponse>> {
        Self::process_due(pool, user_id).await?;
        let debts = sqlx::query_as::<_, Debt>(
            "SELECT * FROM debts WHERE user_id = $1 ORDER BY is_active DESC, created_at DESC",
        )
        .bind(user_id)
        .fetch_all(pool)
        .await?;
        Ok(debts.into_iter().map(Into::into).collect())
    }

    pub async fn get_by_id(pool: &PgPool, user_id: Uuid, id: Uuid) -> AppResult<DebtResponse> {
        Self::process_due(pool, user_id).await?;
        let debt = sqlx::query_as::<_, Debt>("SELECT * FROM debts WHERE id = $1 AND user_id = $2")
            .bind(id)
            .bind(user_id)
            .fetch_optional(pool)
            .await?
            .ok_or_else(|| AppError::NotFound("Debt not found".to_string()))?;
        Ok(debt.into())
    }

    pub async fn update(
        pool: &PgPool,
        user_id: Uuid,
        id: Uuid,
        req: UpdateDebtRequest,
    ) -> AppResult<DebtResponse> {
        let existing = Self::get_by_id(pool, user_id, id).await?;
        let debt_type = req
            .debt_type
            .unwrap_or_else(|| existing.debt_type.clone())
            .trim()
            .to_lowercase();
        if !validate_debt_type(&debt_type) {
            return Err(AppError::BadRequest(
                "Debt type must be manual or automatic".to_string(),
            ));
        }
        let total_amount = req.total_amount.unwrap_or(existing.total_amount);
        if total_amount <= Decimal::ZERO {
            return Err(AppError::BadRequest(
                "Debt amount must be greater than zero".to_string(),
            ));
        }
        let paid = existing.total_amount - existing.remaining_amount;
        let remaining_amount = if total_amount == existing.total_amount {
            existing.remaining_amount
        } else {
            (total_amount - paid).max(Decimal::ZERO)
        };
        let currency = req
            .currency
            .unwrap_or_else(|| existing.currency.clone())
            .to_uppercase();
        let account_id = match req.account_id {
            Some(account_id) if !account_id.is_nil() => {
                AccountService::get_by_id(pool, user_id, account_id)
                    .await?
                    .id
            }
            _ => existing.account_id,
        };
        let category_id = match req.category_id {
            Some(category_id) => {
                CategoryService::get_by_id(pool, user_id, category_id)
                    .await?
                    .id
            }
            None => existing.category_id,
        };
        let requested_first_payment = if req.clear_first_payment {
            None
        } else {
            // A first payment the form mirrors from the anchor is not a change.
            first_payment_change(req.first_payment, existing.start_date)
        };
        let start_date = requested_first_payment
            .or(req.start_date)
            .unwrap_or(existing.start_date);
        let mut payment_days = req
            .payment_days
            .unwrap_or_else(|| existing.payment_days.clone());
        if debt_type == DEBT_TYPE_AUTOMATIC {
            if payment_days.is_empty() {
                payment_days.push(start_date.day() as u8);
            }
            payment_days.sort_unstable();
            payment_days.dedup();
            if payment_days.iter().any(|day| *day > 31) {
                return Err(AppError::BadRequest(
                    "Payment days must be 0-31 (0 = last day)".to_string(),
                ));
            }
        } else {
            payment_days.clear();
        }
        let recurrence = req
            .recurrence
            .clone()
            .unwrap_or_else(|| existing.recurrence.clone());
        if debt_type == DEBT_TYPE_AUTOMATIC {
            validate_recurrence(&recurrence)?;
            if recurrence.unit == "month" {
                payment_days = recurrence.days.clone();
            }
        }

        let mut monthly_payment = None;
        let mut next_payment_date = None;
        let mut subscription_id = existing.subscription_id;
        if debt_type == DEBT_TYPE_AUTOMATIC {
            let monthly = req
                .monthly_payment
                .or(existing.monthly_payment)
                .ok_or_else(|| {
                    AppError::BadRequest("Automatic debts need a monthly payment".to_string())
                })?;
            if monthly <= Decimal::ZERO {
                return Err(AppError::BadRequest(
                    "Monthly payment must be greater than zero".to_string(),
                ));
            }
            monthly_payment = Some(monthly);
            let schedule_changed = recurrence != existing.recurrence
                || start_date != existing.start_date
                || requested_first_payment.is_some()
                || req.clear_first_payment;
            let schedule_day = match recurrence.unit.as_str() {
                "month" => recurrence
                    .days
                    .first()
                    .map(|day| if *day == 0 { 31 } else { i16::from(*day) }),
                "week" => recurrence.weekdays.first().map(|day| i16::from(*day)),
                "year" => recurrence.dates.first().map(|date| i16::from(date.day)),
                _ => None,
            };
            let schedule_month = recurrence.dates.first().map(|date| i16::from(date.month));
            let frequency = match recurrence.unit.as_str() {
                "day" => "daily",
                "week" => "weekly",
                "year" => "yearly",
                _ => "monthly",
            };
            if let Some(existing_subscription) = existing.subscription_id {
                SubscriptionService::update(
                    pool,
                    user_id,
                    existing_subscription,
                    UpdateSubscriptionRequest {
                        name: req.name.clone(),
                        amount: Some(monthly),
                        currency: Some(currency.clone()),
                        frequency: Some(frequency.to_string()),
                        schedule_day,
                        schedule_month,
                        recurrence: Some(recurrence.clone()),
                        start_date: Some(start_date),
                        first_payment: requested_first_payment,
                        clear_first_payment: req.clear_first_payment,
                        account_id: Some(account_id),
                        category_id: Some(category_id),
                        ..Default::default()
                    },
                )
                .await?;
                if let Some(first) = requested_first_payment {
                    next_payment_date = Some(first);
                } else if req.clear_first_payment || schedule_changed {
                    next_payment_date = next_occurrence_on_or_after(
                        start_date,
                        &recurrence,
                        Utc::now().date_naive(),
                        None,
                    );
                } else {
                    next_payment_date = existing.next_payment_date;
                }
            } else {
                let subscription = SubscriptionService::create(
                    pool,
                    user_id,
                    CreateSubscriptionRequest {
                        kind: "subscription".to_string(),
                        name: req.name.clone().unwrap_or_else(|| existing.name.clone()),
                        amount: monthly,
                        currency: currency.clone(),
                        frequency: frequency.to_string(),
                        schedule_day,
                        schedule_month,
                        recurrence: Some(recurrence.clone()),
                        is_active: Some(true),
                        start_date,
                        first_payment: requested_first_payment,
                        end_date: None,
                        account_id,
                        category_id: Some(category_id),
                        notes: Some("Automatic debt payment".to_string()),
                        logo_url: req.logo_url.clone().or_else(|| existing.logo_url.clone()),},
                )
                .await?;
                subscription_id = Some(subscription.id);
                next_payment_date = requested_first_payment.or_else(|| {
                    next_occurrence_on_or_after(start_date, &recurrence, start_date, None)
                });
            }
            if remaining_amount <= Decimal::ZERO
                && let Some(subscription_id) = subscription_id
            {
                let _ = SubscriptionService::update(
                    pool,
                    user_id,
                    subscription_id,
                    UpdateSubscriptionRequest {
                        is_active: Some(false),
                        end_date: Some(existing.start_date),
                        ..Default::default()
                    },
                )
                .await;
            }
        } else if let Some(linked_subscription) = subscription_id {
            let _ = SubscriptionService::delete(pool, user_id, linked_subscription).await;
            subscription_id = None;
        }

        let name = req.name.unwrap_or(existing.name);
        let notes = if req.clear_notes {
            None
        } else {
            match req.notes {
                Some(value) if value.trim().is_empty() => None,
                Some(value) => Some(value),
                None => existing.notes,
            }
        };
        let logo_url = if req.clear_logo {
            None
        } else {
            req.logo_url.or(existing.logo_url)
        };
        let is_active = remaining_amount > Decimal::ZERO;
        let debt = sqlx::query_as::<_, Debt>(
            r#"
            UPDATE debts SET name=$1, total_amount=$2, remaining_amount=$3, currency=$4,
                account_id=$5, category_id=$6, debt_type=$7, monthly_payment=$8,
                payment_days=$9, recurrence=$10, start_date=$11, next_payment_date=$12,
                subscription_id=$13, is_active=$14, notes=$15, logo_url=$16, updated_at=NOW()
            WHERE id=$17 AND user_id=$18
            RETURNING *
            "#,
        )
        .bind(name)
        .bind(total_amount)
        .bind(remaining_amount)
        .bind(currency)
        .bind(account_id)
        .bind(category_id)
        .bind(&debt_type)
        .bind(monthly_payment)
        .bind(sqlx::types::Json(&payment_days))
        .bind(sqlx::types::Json(&recurrence))
        .bind(start_date)
        .bind(next_payment_date)
        .bind(subscription_id)
        .bind(is_active)
        .bind(notes)
        .bind(logo_url)
        .bind(id)
        .bind(user_id)
        .fetch_one(pool)
        .await?;
        Ok(debt.into())
    }

    pub async fn delete(pool: &PgPool, user_id: Uuid, id: Uuid) -> AppResult<()> {
        let debt = sqlx::query_as::<_, Debt>("SELECT * FROM debts WHERE id = $1 AND user_id = $2")
            .bind(id)
            .bind(user_id)
            .fetch_optional(pool)
            .await?
            .ok_or_else(|| AppError::NotFound("Debt not found".to_string()))?;
        if let Some(subscription_id) = debt.subscription_id {
            let _ = SubscriptionService::delete(pool, user_id, subscription_id).await;
        }
        sqlx::query("DELETE FROM debts WHERE id = $1 AND user_id = $2")
            .bind(id)
            .bind(user_id)
            .execute(pool)
            .await?;
        Ok(())
    }

    pub async fn record_payment(
        pool: &PgPool,
        user_id: Uuid,
        id: Uuid,
        req: RecordDebtPaymentRequest,
    ) -> AppResult<DebtResponse> {
        if req.amount <= Decimal::ZERO {
            return Err(AppError::BadRequest(
                "Payment must be greater than zero".to_string(),
            ));
        }
        let debt = sqlx::query_as::<_, Debt>("SELECT * FROM debts WHERE id = $1 AND user_id = $2")
            .bind(id)
            .bind(user_id)
            .fetch_optional(pool)
            .await?
            .ok_or_else(|| AppError::NotFound("Debt not found".to_string()))?;
        if debt.remaining_amount <= Decimal::ZERO {
            return Err(AppError::BadRequest("Debt is already paid".to_string()));
        }
        if req.amount > debt.remaining_amount {
            return Err(AppError::BadRequest(
                "Payment exceeds the remaining debt".to_string(),
            ));
        }
        let remaining = debt.remaining_amount - req.amount;
        let payment_id = Uuid::new_v4();
        let mut tx = pool.begin().await?;
        sqlx::query(
            "INSERT INTO debt_payments (id, debt_id, user_id, amount, paid_on, note) VALUES ($1,$2,$3,$4,$5,$6)",
        )
        .bind(payment_id)
        .bind(id)
        .bind(user_id)
        .bind(req.amount)
        .bind(req.paid_on)
        .bind(&req.note)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE debts SET remaining_amount=$1, is_active=$2, updated_at=NOW() WHERE id=$3 AND user_id=$4",
        )
        .bind(remaining)
        .bind(remaining > Decimal::ZERO)
        .bind(id)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;

        // Manual payments become normal one_off_payments so reports see the expense.
        // Automatic debts are already represented by their linked subscription.
        if debt.debt_type == DEBT_TYPE_MANUAL {
            match OneOffPaymentService::create(
                pool,
                user_id,
                CreateOneOffPaymentRequest {
                    name: format!("Debt payment: {}", debt.name),
                    amount: req.amount,
                    currency: debt.currency.clone(),
                    date: req.paid_on,
                    account_id: debt.account_id,
                    category_id: Some(debt.category_id),
                    notes: req.note.clone(),
                    logo_url: None,
                },
            )
            .await
            {
                // The two rows belong together: deleting either removes the
                // other, so the link is written as soon as it exists.
                Ok(one_off_payment) => {
                    if let Err(error) = sqlx::query(
                        "UPDATE debt_payments SET one_off_payment_id = $1 WHERE id = $2",
                    )
                    .bind(one_off_payment.id)
                    .bind(payment_id)
                    .execute(pool)
                    .await
                    {
                        tracing::warn!(%error, "could not link the debt payment to its one_off_payment");
                    }
                }
                Err(error) => {
                    tracing::warn!(%error, "could not record the debt payment as a one_off_payment");
                }
            }
        }

        Self::get_by_id(pool, user_id, id).await
    }

    /// Removes one entry of the history and gives its amount back to the debt.
    /// The one-off payment it produced goes with it.
    pub async fn delete_payment(
        pool: &PgPool,
        user_id: Uuid,
        id: Uuid,
        payment_id: Uuid,
    ) -> AppResult<DebtResponse> {
        let payment = sqlx::query_as::<_, (Decimal, Option<Uuid>)>(
            "SELECT amount, one_off_payment_id FROM debt_payments WHERE id = $1 AND debt_id = $2 AND user_id = $3",
        )
        .bind(payment_id)
        .bind(id)
        .bind(user_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Payment not found".to_string()))?;
        let (amount, one_off_payment_id) = payment;

        let mut tx = pool.begin().await?;
        sqlx::query("DELETE FROM debt_payments WHERE id = $1")
            .bind(payment_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "UPDATE debts SET remaining_amount = LEAST(total_amount, remaining_amount + $1), is_active = true, updated_at = NOW() WHERE id = $2 AND user_id = $3",
        )
        .bind(amount)
        .bind(id)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;

        if let Some(one_off_payment_id) = one_off_payment_id
            && let Err(error) = OneOffPaymentService::delete(pool, user_id, one_off_payment_id).await
        {
            // It may already be gone: the other direction did the deleting.
            tracing::debug!(%error, "the payment's one_off_payment was already removed");
        }

        Self::get_by_id(pool, user_id, id).await
    }

    /// The other direction: a one-off payment was deleted, so the history entry
    /// it came from goes too and the debt owes its money again.
    pub async fn reverse_payment_for_transaction(
        pool: &PgPool,
        user_id: Uuid,
        one_off_payment_id: Uuid,
    ) -> AppResult<()> {
        let payment = sqlx::query_as::<_, (Uuid, Uuid, Decimal)>(
            "SELECT id, debt_id, amount FROM debt_payments WHERE one_off_payment_id = $1 AND user_id = $2",
        )
        .bind(one_off_payment_id)
        .bind(user_id)
        .fetch_optional(pool)
        .await?;
        let Some((payment_id, debt_id, amount)) = payment else {
            return Ok(());
        };
        let mut tx = pool.begin().await?;
        sqlx::query("DELETE FROM debt_payments WHERE id = $1")
            .bind(payment_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "UPDATE debts SET remaining_amount = LEAST(total_amount, remaining_amount + $1), is_active = true, updated_at = NOW() WHERE id = $2 AND user_id = $3",
        )
        .bind(amount)
        .bind(debt_id)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn payments(pool: &PgPool, user_id: Uuid, id: Uuid) -> AppResult<Vec<DebtPayment>> {
        let exists: Option<Uuid> =
            sqlx::query_scalar("SELECT id FROM debts WHERE id = $1 AND user_id = $2")
                .bind(id)
                .bind(user_id)
                .fetch_optional(pool)
                .await?;
        if exists.is_none() {
            return Err(AppError::NotFound("Debt not found".to_string()));
        }
        Ok(sqlx::query_as::<_, DebtPayment>(
            "SELECT * FROM debt_payments WHERE debt_id = $1 AND user_id = $2 ORDER BY paid_on DESC, created_at DESC",
        )
        .bind(id)
        .bind(user_id)
        .fetch_all(pool)
        .await?)
    }

    async fn process_due(pool: &PgPool, user_id: Uuid) -> AppResult<()> {
        let today = Utc::now().date_naive();
        let due = sqlx::query_as::<_, Debt>(
            "SELECT * FROM debts WHERE user_id = $1 AND debt_type = 'automatic' AND is_active = true AND remaining_amount > 0 AND next_payment_date IS NOT NULL AND next_payment_date <= $2",
        )
        .bind(user_id)
        .bind(today)
        .fetch_all(pool)
        .await?;

        for debt in due {
            let Some(monthly) = debt.monthly_payment else {
                continue;
            };
            if monthly <= Decimal::ZERO {
                continue;
            }
            let mut remaining = debt.remaining_amount;
            let mut next = debt
                .next_payment_date
                .ok_or_else(|| AppError::Internal("Missing next payment date".into()))?;
            let mut last_paid = next;
            let recurrence = debt.recurrence.0.clone();
            let mut tx = pool.begin().await?;
            while next <= today && remaining > Decimal::ZERO {
                let amount = monthly.min(remaining);
                sqlx::query(
                    "INSERT INTO debt_payments (id, debt_id, user_id, amount, paid_on, note) VALUES ($1,$2,$3,$4,$5,$6)",
                )
                .bind(Uuid::new_v4())
                .bind(debt.id)
                .bind(user_id)
                .bind(amount)
                .bind(next)
                .bind("Automatic payment")
                .execute(&mut *tx)
                .await?;
                remaining -= amount;
                last_paid = next;
                let Some(following) = next_occurrence_on_or_after(
                    debt.start_date,
                    &recurrence,
                    next + chrono::Duration::days(1),
                    None,
                ) else {
                    break;
                };
                next = following;
            }
            sqlx::query(
                "UPDATE debts SET remaining_amount=$1, is_active=$2, next_payment_date=$3, updated_at=NOW() WHERE id=$4 AND user_id=$5",
            )
            .bind(remaining)
            .bind(remaining > Decimal::ZERO)
            .bind((remaining > Decimal::ZERO).then_some(next))
            .bind(debt.id)
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
            if remaining <= Decimal::ZERO
                && let Some(subscription_id) = debt.subscription_id
            {
                sqlx::query(
                    "UPDATE subscriptions SET is_active=false, end_date=$1, next_billing_date=NULL, updated_at=NOW() WHERE id=$2 AND user_id=$3",
                )
                .bind(last_paid)
                .bind(subscription_id)
                .bind(user_id)
                .execute(&mut *tx)
                .await?;
            }
            tx.commit().await?;
        }
        Ok(())
    }
}
