use chrono::{Datelike, Utc};
use rust_decimal::Decimal;
use sqlx::PgPool;
use uuid::Uuid;

use crate::accounts::service::AccountService;
use crate::categories::service::CategoryService;
use crate::debts::models::PaymentSource;
use crate::debts::models::{
    CreateDebtRequest, DEBT_TYPE_AUTOMATIC, Debt, DebtPayment, DebtResponse,
    RecordDebtPaymentRequest, UpdateDebtRequest, validate_debt_type,
};
use crate::one_off_payments::service::OneOffPaymentService;
use crate::shared::error::{AppError, AppResult};
use crate::subscriptions::models::{
    CreateSubscriptionRequest, Recurrence, UpdateSubscriptionRequest,
};
use crate::subscriptions::recurrence::{next_occurrence_on_or_after, validate_recurrence};
use crate::subscriptions::service::SubscriptionService;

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

        let first_payment = req.first_payment.unwrap_or_else(|| Utc::now().date_naive());
        let mut payment_days = req.payment_days.clone();
        if debt_type == DEBT_TYPE_AUTOMATIC {
            if payment_days.is_empty() {
                payment_days.push(first_payment.day() as u8);
            }
            payment_days.sort_unstable();
            payment_days.dedup();
            if payment_days.iter().any(|day| *day > 31) {
                return Err(AppError::BadRequest(
                    "Payment days must be 0-31 (0 = last day)".to_string(),
                ));
            }
        }
        let (monthly_payment, next_payment_date, subscription_id) =
            if debt_type == DEBT_TYPE_AUTOMATIC {
                let monthly = req.monthly_payment.ok_or_else(|| {
                    AppError::BadRequest("Automatic debts need a monthly payment".to_string())
                })?;
                if monthly <= Decimal::ZERO {
                    return Err(AppError::BadRequest(
                        "Monthly payment must be greater than zero".to_string(),
                    ));
                }
                let recurrence = Recurrence {
                    interval: 1,
                    unit: "month".into(),
                    days: payment_days.clone(),
                    ..Default::default()
                };
                validate_recurrence(&recurrence)?;
                let subscription = SubscriptionService::create(
                    pool,
                    user_id,
                    CreateSubscriptionRequest {
                        name: req.name.clone(),
                        amount: monthly,
                        currency: req.currency.clone(),
                        frequency: "monthly".into(),
                        schedule_day: Some(if payment_days.first() == Some(&0) {
                            31
                        } else {
                            i16::from(
                                payment_days
                                    .first()
                                    .copied()
                                    .unwrap_or(first_payment.day() as u8),
                            )
                        }),
                        schedule_month: None,
                        recurrence: Some(recurrence.clone()),
                        is_active: Some(true),
                        payment_anchor: first_payment,
                        end_date: None,
                        account_id,
                        category_id: Some(category_id),
                        notes: Some("Automatic debt payment".to_string()),
                        logo_url: req.logo_url.clone(),
                        first_payment: req.first_payment,
                        kind: "subscription".to_string(),
                    },
                )
                .await?;
                let next = req.first_payment.or_else(|| {
                    next_occurrence_on_or_after(first_payment, &recurrence, first_payment, None)
                });
                (Some(monthly), next, Some(subscription.id))
            } else {
                (None, None, None)
            };

        let debt = sqlx::query_as::<_, Debt>(
            r#"
            INSERT INTO debts (id, user_id, account_id, category_id, name, currency,
                total_amount, remaining_amount, debt_type, monthly_payment,
                payment_days, first_payment, next_payment_date, subscription_id, is_active, notes, logo_url, created_at, updated_at)
            VALUES ($1,$2,$3,$4,$5,$6,$7,$7,$8,$9,$10,$11,$12,$13,true,$14,$15,$16,$16)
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
        .bind(first_payment)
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
        // Toggling a debt must not process a due installment before pausing it.
        if req.is_active.is_none() {
            Self::process_due(pool, user_id).await?;
        }
        let existing =
            sqlx::query_as::<_, Debt>("SELECT * FROM debts WHERE id = $1 AND user_id = $2")
                .bind(id)
                .bind(user_id)
                .fetch_optional(pool)
                .await?
                .map(DebtResponse::from)
                .ok_or_else(|| AppError::NotFound("Debt not found".to_string()))?;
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
        let today = Utc::now().date_naive();
        let first_payment = req.first_payment.unwrap_or(if req.clear_first_payment {
            today
        } else {
            existing.first_payment
        });
        let is_active =
            remaining_amount > Decimal::ZERO && req.is_active.unwrap_or(existing.is_active);
        let resumed = is_active && !existing.is_active;
        let mut payment_days = req
            .payment_days
            .unwrap_or_else(|| existing.payment_days.clone());
        if debt_type == DEBT_TYPE_AUTOMATIC {
            if payment_days.is_empty() {
                payment_days.push(first_payment.day() as u8);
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
        let recurrence = Recurrence {
            interval: 1,
            unit: "month".into(),
            days: payment_days.clone(),
            ..Default::default()
        };
        if debt_type == DEBT_TYPE_AUTOMATIC {
            validate_recurrence(&recurrence)?;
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
            let schedule_changed =
                payment_days != existing.payment_days || first_payment != existing.first_payment;
            let schedule_day = if payment_days.first() == Some(&0) {
                31
            } else {
                i16::from(
                    payment_days
                        .first()
                        .copied()
                        .unwrap_or(first_payment.day() as u8),
                )
            };
            let missed_payment =
                resumed && existing.next_payment_date.is_none_or(|date| date < today);
            next_payment_date =
                if missed_payment || schedule_changed || existing.subscription_id.is_none() {
                    req.first_payment.filter(|date| *date >= today).or_else(|| {
                        next_occurrence_on_or_after(first_payment, &recurrence, today, None)
                    })
                } else {
                    existing.next_payment_date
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
                        frequency: Some("monthly".to_string()),
                        schedule_day: Some(schedule_day),
                        recurrence: Some(recurrence.clone()),
                        payment_anchor: Some(first_payment),
                        is_active: Some(is_active),
                        next_billing_date: next_payment_date,
                        clear_end_date: resumed,
                        account_id: Some(account_id),
                        category_id: Some(category_id),
                        ..Default::default()
                    },
                )
                .await?;
            } else {
                let subscription = SubscriptionService::create(
                    pool,
                    user_id,
                    CreateSubscriptionRequest {
                        name: req.name.clone().unwrap_or_else(|| existing.name.clone()),
                        amount: monthly,
                        currency: currency.clone(),
                        frequency: "monthly".into(),
                        schedule_day: Some(schedule_day),
                        schedule_month: None,
                        recurrence: Some(recurrence.clone()),
                        is_active: Some(is_active),
                        payment_anchor: first_payment,
                        end_date: None,
                        account_id,
                        category_id: Some(category_id),
                        notes: Some("Automatic debt payment".to_string()),
                        logo_url: req.logo_url.clone().or_else(|| existing.logo_url.clone()),
                        first_payment: next_payment_date,
                        kind: "subscription".to_string(),
                    },
                )
                .await?;
                subscription_id = Some(subscription.id);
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
        let logo_url = req.logo_url.or(existing.logo_url);
        let debt = sqlx::query_as::<_, Debt>(
            r#"
            UPDATE debts SET name=$1, total_amount=$2, remaining_amount=$3, currency=$4,
                account_id=$5, category_id=$6, debt_type=$7, monthly_payment=$8,
                payment_days=$9, first_payment=$10, next_payment_date=$11,
                subscription_id=$12, is_active=$13, notes=$14, logo_url=$15, updated_at=NOW()
            WHERE id=$16 AND user_id=$17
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
        .bind(first_payment)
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
        // The expenses its manual payments produced go with the debt.
        sqlx::query(
            "DELETE FROM one_off_payments WHERE id IN (SELECT one_off_payment_id FROM debt_payments WHERE debt_id = $1 AND one_off_payment_id IS NOT NULL)",
        )
        .bind(id)
        .execute(pool)
        .await?;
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
        let mut tx = pool.begin().await?;
        let missing = || AppError::NotFound("Source record not found".into());
        let mut expense = None;
        let mut payment = None;
        match req.source {
            None => (),
            Some(PaymentSource::Debt(source)) => {
                if source == id { return Err(AppError::BadRequest("Choose a different debt".into())); }
                // The old schedule stops, but its historical expenses remain in the ledger.
                let schedule: Option<Uuid> = sqlx::query_scalar("DELETE FROM debts WHERE user_id=$1 AND id=$2 RETURNING subscription_id")
                    .bind(user_id).bind(source).fetch_optional(&mut *tx).await?.ok_or_else(missing)?;
                if let Some(schedule) = schedule {
                    sqlx::query("DELETE FROM subscriptions WHERE user_id=$1 AND id=$2").bind(user_id).bind(schedule).execute(&mut *tx).await?;
                }
            }
            Some(PaymentSource::Plan(source)) => {
                if sqlx::query("DELETE FROM subscriptions WHERE user_id=$1 AND id=$2 AND NOT EXISTS (SELECT 1 FROM debts WHERE subscription_id=$2)").bind(user_id).bind(source).execute(&mut *tx).await?.rows_affected()==0 {return Err(missing());}
            }
            Some(PaymentSource::OneOff(source)) => {
                expense = Some(sqlx::query_scalar("SELECT id FROM one_off_payments WHERE user_id=$1 AND id=$2 AND NOT EXISTS (SELECT 1 FROM debt_payments WHERE one_off_payment_id=$2) FOR UPDATE").bind(user_id).bind(source).fetch_optional(&mut *tx).await?.ok_or_else(missing)?);
            }
            Some(PaymentSource::Amortization(source)) => {
                let (pid, old, amount): (Uuid,Uuid,Decimal) = sqlx::query_as("SELECT id,debt_id,amount FROM debt_payments WHERE user_id=$1 AND one_off_payment_id=$2 FOR UPDATE").bind(user_id).bind(source).fetch_optional(&mut *tx).await?.ok_or_else(missing)?;
                sqlx::query("UPDATE debts SET remaining_amount=remaining_amount+$3, is_active=is_active OR remaining_amount=0, updated_at=NOW() WHERE user_id=$1 AND id=$2").bind(user_id).bind(old).bind(amount).execute(&mut *tx).await?;
                expense=Some(source); payment=Some(pid);
            }
        }
        let debt =
            sqlx::query_as::<_, Debt>("SELECT * FROM debts WHERE user_id=$1 AND id=$2 FOR UPDATE")
                .bind(user_id)
                .bind(id)
                .fetch_optional(&mut *tx)
                .await?
                .ok_or_else(|| AppError::NotFound("Debt not found".into()))?;
        if req.amount > debt.remaining_amount {
            return Err(AppError::BadRequest(
                "Payment exceeds the remaining debt".into(),
            ));
        }
        let expense = expense.unwrap_or_else(Uuid::new_v4);
        sqlx::query("INSERT INTO one_off_payments (id,user_id,account_id,category_id,name,amount,currency,date,notes) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9) ON CONFLICT(id) DO UPDATE SET account_id=excluded.account_id,category_id=excluded.category_id,name=excluded.name,amount=excluded.amount,currency=excluded.currency,date=excluded.date,notes=excluded.notes,is_paused=false,updated_at=NOW()")
            .bind(expense).bind(user_id).bind(debt.account_id).bind(debt.category_id).bind(format!("Amortization: {}",debt.name)).bind(req.amount).bind(&debt.currency).bind(req.paid_on).bind(&req.note).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO debt_payments (id,user_id,debt_id,one_off_payment_id,amount,paid_on,note) VALUES ($1,$2,$3,$4,$5,$6,$7) ON CONFLICT(id) DO UPDATE SET debt_id=excluded.debt_id,amount=excluded.amount,paid_on=excluded.paid_on,note=excluded.note")
            .bind(payment.unwrap_or_else(Uuid::new_v4)).bind(user_id).bind(id).bind(expense).bind(req.amount).bind(req.paid_on).bind(&req.note).execute(&mut *tx).await?;
        sqlx::query("UPDATE debts SET remaining_amount=remaining_amount-$3,is_active=is_active AND remaining_amount>$3,updated_at=NOW() WHERE user_id=$1 AND id=$2").bind(user_id).bind(id).bind(req.amount).execute(&mut *tx).await?;
        tx.commit().await?;
        Self::get_by_id(pool, user_id, id).await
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
            "UPDATE debts SET remaining_amount = LEAST(total_amount, remaining_amount + $1), is_active = (is_active OR remaining_amount = 0), updated_at = NOW() WHERE id = $2 AND user_id = $3",
        )
        .bind(amount)
        .bind(id)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;

        if let Some(one_off_payment_id) = one_off_payment_id
            && let Err(error) =
                OneOffPaymentService::delete(pool, user_id, one_off_payment_id).await
        {
            // It may already be gone: the other direction did the deleting.
            tracing::debug!(%error, "the payment's one_off_payment was already removed");
        }

        Self::get_by_id(pool, user_id, id).await
    }

    /// The other direction: a one-off payment was deleted, so the history entry
    /// it came from goes too and the debt owes its money again.
    pub async fn reverse_payment_for_one_off_payment(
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
            "UPDATE debts SET remaining_amount = LEAST(total_amount, remaining_amount + $1), is_active = (is_active OR remaining_amount = 0), updated_at = NOW() WHERE id = $2 AND user_id = $3",
        )
        .bind(amount)
        .bind(debt_id)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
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
            let mut days = debt.payment_days.0.clone();
            if days.is_empty() {
                days.push(debt.first_payment.day() as u8);
            }
            let recurrence = Recurrence {
                interval: 1,
                unit: "month".into(),
                days,
                ..Default::default()
            };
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
                    debt.first_payment,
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
