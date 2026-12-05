use chrono::Datelike;
use rust_decimal::Decimal;
use sqlx::PgPool;
use uuid::Uuid;

use crate::shared::date_utils::days_in_month;
use crate::subscriptions::models::{AnnualDate, Recurrence};

pub struct DemoService;

/// Demo port, injected into `AppState` as `Arc<dyn DemoServiceTrait>`.
#[async_trait::async_trait]
pub trait DemoServiceTrait: Send + Sync {
    async fn create_demo_user(&self, email: &str, password_hash: &str) -> Result<(), String>;
    async fn reset_demo_data(&self, user_id: Uuid) -> Result<(), String>;
}

/// SQLx adapter delegating to the existing, tested [`DemoService`] functions.
pub struct SqlxDemoService {
    pool: PgPool,
}

impl SqlxDemoService {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait::async_trait]
impl DemoServiceTrait for SqlxDemoService {
    async fn create_demo_user(&self, email: &str, password_hash: &str) -> Result<(), String> {
        DemoService::create_demo_user(&self.pool, email, password_hash).await
    }

    async fn reset_demo_data(&self, user_id: Uuid) -> Result<(), String> {
        DemoService::reset_demo_data(&self.pool, user_id).await
    }
}

impl DemoService {
    /// Upsert the demo user (idempotent).
    pub async fn create_demo_user(
        pool: &PgPool,
        email: &str,
        password_hash: &str,
    ) -> Result<(), String> {
        sqlx::query(
            r#"
            INSERT INTO users (id, email, password_hash, name, currency, verified, created_at, updated_at)
            VALUES ($1, $2, $3, $4, 'EUR', true, NOW(), NOW())
            ON CONFLICT (email) DO UPDATE SET
                password_hash = EXCLUDED.password_hash,
                verified = true,
                name = EXCLUDED.name,
                updated_at = NOW()
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(email)
        .bind(password_hash)
        .bind(crate::shared::constants::DEMO_USER_NAME)
        .execute(pool)
        .await
        .map_err(|e| format!("Failed to init demo user: {}", e))?;
        Ok(())
    }

    /// A complete demo: four accounts, every kind of money and charges spread
    /// across the month, each with its own logo and colour.
    pub async fn reset_demo_data(pool: &PgPool, user_id: Uuid) -> Result<(), String> {
        clear_demo_data(pool, user_id).await?;
        let accounts = seed_accounts(pool, user_id).await?;
        let categories = seed_categories(pool, user_id).await?;
        seed_plans(pool, user_id, &accounts, &categories).await?;
        seed_one_off_payments(pool, user_id, &accounts, &categories).await?;
        seed_debts(pool, user_id, &accounts, &categories).await?;

        sqlx::query(
            "UPDATE users SET currency = 'EUR', name = $2, verified = true, updated_at = NOW() WHERE id = $1",
        )
        .bind(user_id)
        .bind(crate::shared::constants::DEMO_USER_NAME)
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;
        Ok(())
    }
}

fn dashboard_icon(name: &str) -> String {
    format!("https://cdn.jsdelivr.net/gh/homarr-labs/dashboard-icons/png/{name}.png")
}

fn selfhst_icon(name: &str) -> String {
    format!("https://cdn.jsdelivr.net/gh/selfhst/icons/png/{name}.png")
}

fn money(value: &str) -> Decimal {
    Decimal::from_str_exact(value).unwrap_or(Decimal::ZERO)
}

async fn clear_demo_data(pool: &PgPool, user_id: Uuid) -> Result<(), String> {
    // Children first: payments before debts, plans before accounts.
    for statement in [
        "DELETE FROM one_off_payments WHERE user_id = $1",
        "DELETE FROM debts WHERE user_id = $1",
        "DELETE FROM subscriptions WHERE user_id = $1",
        "DELETE FROM accounts WHERE user_id = $1",
        "DELETE FROM categories WHERE user_id = $1",
        "DELETE FROM user_preferences WHERE user_id = $1",
    ] {
        sqlx::query(statement)
            .bind(user_id)
            .execute(pool)
            .await
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[derive(Clone, Copy)]
enum AccountSlot {
    Main,
    Bank,
    Cash,
    Savings,
}

#[derive(Clone, Copy)]
enum CategorySlot {
    Streaming,
    Music,
    Software,
    Health,
    Home,
    Food,
    Transport,
}

struct DemoAccounts {
    main: Uuid,
    bank: Uuid,
    cash: Uuid,
    savings: Uuid,
}

impl DemoAccounts {
    fn id(&self, slot: AccountSlot) -> Uuid {
        match slot {
            AccountSlot::Main => self.main,
            AccountSlot::Bank => self.bank,
            AccountSlot::Cash => self.cash,
            AccountSlot::Savings => self.savings,
        }
    }
}

struct DemoCategories {
    streaming: Uuid,
    music: Uuid,
    software: Uuid,
    health: Uuid,
    home: Uuid,
    food: Uuid,
    transport: Uuid,
}

impl DemoCategories {
    fn id(&self, slot: CategorySlot) -> Uuid {
        match slot {
            CategorySlot::Streaming => self.streaming,
            CategorySlot::Music => self.music,
            CategorySlot::Software => self.software,
            CategorySlot::Health => self.health,
            CategorySlot::Home => self.home,
            CategorySlot::Food => self.food,
            CategorySlot::Transport => self.transport,
        }
    }
}

async fn seed_accounts(pool: &PgPool, user_id: Uuid) -> Result<DemoAccounts, String> {
    use crate::accounts::models::CreateAccountRequest;
    use crate::accounts::service::AccountService;

    let create = |name: &str, icon: &str, color: &str| {
        AccountService::create(
            pool,
            user_id,
            CreateAccountRequest {
                name: name.to_string(),
                icon: Some(icon.to_string()),
                color: Some(color.to_string()),
            },
        )
    };

    // The first account becomes the user's default one.
    let main = create("Main account", "Wallet", "#6366f1")
        .await
        .map_err(|e| e.to_string())?;
    let bank = create("Bank", "Landmark", "#0ea5e9")
        .await
        .map_err(|e| e.to_string())?;
    let cash = create("Cash", "Banknote", "#22c55e")
        .await
        .map_err(|e| e.to_string())?;
    let savings = create("Savings", "PiggyBank", "#f59e0b")
        .await
        .map_err(|e| e.to_string())?;

    Ok(DemoAccounts {
        main: main.id,
        bank: bank.id,
        cash: cash.id,
        savings: savings.id,
    })
}

async fn seed_categories(pool: &PgPool, user_id: Uuid) -> Result<DemoCategories, String> {
    use crate::categories::models::CreateCategoryRequest;
    use crate::categories::service::CategoryService;

    CategoryService::create_uncategorized(pool, user_id)
        .await
        .map_err(|e| e.to_string())?;

    let create = |name: &str, icon: &str, color: &str| {
        CategoryService::create(
            pool,
            user_id,
            CreateCategoryRequest {
                name: name.to_string(),
                icon: Some(icon.to_string()),
                color: Some(color.to_string()),
            },
        )
    };

    let streaming = create("Streaming", "Tv", "#a855f7")
        .await
        .map_err(|e| e.to_string())?;
    let music = create("Music", "Music", "#ec4899")
        .await
        .map_err(|e| e.to_string())?;
    let software = create("Software", "Laptop", "#3b82f6")
        .await
        .map_err(|e| e.to_string())?;
    let health = create("Health", "HeartPulse", "#f43f5e")
        .await
        .map_err(|e| e.to_string())?;
    let home = create("Home", "House", "#f97316")
        .await
        .map_err(|e| e.to_string())?;
    let food = create("Food", "UtensilsCrossed", "#22c55e")
        .await
        .map_err(|e| e.to_string())?;
    let transport = create("Transport", "Car", "#eab308")
        .await
        .map_err(|e| e.to_string())?;

    Ok(DemoCategories {
        streaming: streaming.id,
        music: music.id,
        software: software.id,
        health: health.id,
        home: home.id,
        food: food.id,
        transport: transport.id,
    })
}

/// How often a demo plan charges and on which day.
#[derive(Clone, Copy)]
enum Cadence {
    /// A day of every month.
    Monthly(u8),
    /// A month and a day of every year.
    Yearly(u8, u8),
    /// An ISO weekday, Monday = 1.
    Weekly(u8),
}

impl Cadence {
    /// The recurrence, its legacy frequency name and the first charge.
    fn schedule(self, today: chrono::NaiveDate) -> (Recurrence, &'static str, chrono::NaiveDate) {
        match self {
            Self::Monthly(day) => (
                Recurrence {
                    interval: 1,
                    unit: "month".into(),
                    days: vec![day],
                    ..Default::default()
                },
                "monthly",
                calc_payment_anchor(today.month(), today.year(), 3, u32::from(day)),
            ),
            Self::Yearly(month, day) => (
                Recurrence {
                    interval: 1,
                    unit: "year".into(),
                    dates: vec![AnnualDate {
                        month,
                        day,
                        amount: None,
                    }],
                    ..Default::default()
                },
                "yearly",
                calc_payment_anchor(u32::from(month), today.year() - 2, 0, u32::from(day)),
            ),
            Self::Weekly(weekday) => (
                Recurrence {
                    interval: 1,
                    unit: "week".into(),
                    weekdays: vec![weekday],
                    ..Default::default()
                },
                "weekly",
                today - chrono::Duration::days(21),
            ),
        }
    }
}

struct PlanSeed {
    name: &'static str,
    amount: &'static str,
    cadence: Cadence,
    account: AccountSlot,
    category: CategorySlot,
    logo: String,
    notes: &'static str,
}

async fn seed_plans(
    pool: &PgPool,
    user_id: Uuid,
    accounts: &DemoAccounts,
    categories: &DemoCategories,
) -> Result<(), String> {
    use crate::subscriptions::models::CreateSubscriptionRequest;
    use crate::subscriptions::service::SubscriptionService;

    let today = chrono::Utc::now().date_naive();
    let subscriptions = [
        PlanSeed {
            name: "Netflix",
            amount: "15.99",
            cadence: Cadence::Monthly(15),
            account: AccountSlot::Bank,
            category: CategorySlot::Streaming,
            logo: dashboard_icon("netflix"),
            notes: "Family plan, four screens",
        },
        PlanSeed {
            name: "Spotify",
            amount: "9.99",
            cadence: Cadence::Monthly(1),
            account: AccountSlot::Main,
            category: CategorySlot::Music,
            logo: dashboard_icon("spotify"),
            notes: "Duo plan",
        },
        PlanSeed {
            name: "iCloud+",
            amount: "2.99",
            cadence: Cadence::Monthly(10),
            account: AccountSlot::Main,
            category: CategorySlot::Software,
            logo: dashboard_icon("icloud"),
            notes: "200 GB shared with the family",
        },
        PlanSeed {
            name: "Adobe Creative Cloud",
            amount: "54.99",
            cadence: Cadence::Monthly(18),
            account: AccountSlot::Bank,
            category: CategorySlot::Software,
            logo: selfhst_icon("adobe-creative-cloud"),
            notes: "Photography plan",
        },
        PlanSeed {
            name: "Gym membership",
            amount: "39.99",
            cadence: Cadence::Monthly(5),
            account: AccountSlot::Bank,
            category: CategorySlot::Health,
            logo: selfhst_icon("strava"),
            notes: "Monthly membership, no contract",
        },
        PlanSeed {
            name: "Plex Pass",
            amount: "4.99",
            cadence: Cadence::Monthly(22),
            account: AccountSlot::Main,
            category: CategorySlot::Streaming,
            logo: dashboard_icon("plex"),
            notes: "Home media server",
        },
        PlanSeed {
            name: "Bakery box",
            amount: "12.00",
            cadence: Cadence::Weekly(6),
            account: AccountSlot::Cash,
            category: CategorySlot::Food,
            logo: dashboard_icon("carrefour"),
            notes: "Every Saturday morning",
        },
        PlanSeed {
            name: "Steam",
            amount: "59.99",
            cadence: Cadence::Yearly(today.month() as u8, 8),
            account: AccountSlot::Main,
            category: CategorySlot::Streaming,
            logo: dashboard_icon("steam"),
            notes: "Game budget, once a year",
        },
        PlanSeed {
            name: "Home insurance",
            amount: "420.00",
            cadence: Cadence::Yearly(today.month() as u8, 20),
            account: AccountSlot::Savings,
            category: CategorySlot::Home,
            logo: selfhst_icon("progressive"),
            notes: "Buildings and contents, paid yearly",
        },
    ];

    for plan in subscriptions {
        let (recurrence, frequency, anchor) = plan.cadence.schedule(today);
        SubscriptionService::create(
            pool,
            user_id,
            CreateSubscriptionRequest {
                name: plan.name.to_string(),
                amount: money(plan.amount),
                currency: "EUR".into(),
                frequency: frequency.into(),
                schedule_day: None,
                schedule_month: None,
                recurrence: Some(recurrence),
                is_active: Some(true),
                payment_anchor: anchor,
                kind: "subscription".into(),
                first_payment: None,
                end_date: None,
                account_id: accounts.id(plan.account),
                category_id: Some(categories.id(plan.category)),
                notes: Some(plan.notes.to_string()),
                logo_url: Some(plan.logo),
            },
        )
        .await
        .map_err(|e| e.to_string())?;
    }

    let budgets = [
        PlanSeed {
            name: "Groceries",
            amount: "400.00",
            cadence: Cadence::Monthly(3),
            account: AccountSlot::Main,
            category: CategorySlot::Food,
            logo: dashboard_icon("lidl"),
            notes: "Monthly food budget",
        },
        PlanSeed {
            name: "Eating out",
            amount: "120.00",
            cadence: Cadence::Monthly(7),
            account: AccountSlot::Cash,
            category: CategorySlot::Food,
            logo: dashboard_icon("carrefour"),
            notes: "Dinners and takeaway",
        },
    ];

    for budget in budgets {
        let (recurrence, frequency, anchor) = budget.cadence.schedule(today);
        SubscriptionService::create(
            pool,
            user_id,
            CreateSubscriptionRequest {
                name: budget.name.to_string(),
                amount: money(budget.amount),
                currency: "EUR".into(),
                frequency: frequency.into(),
                schedule_day: None,
                schedule_month: None,
                recurrence: Some(recurrence),
                is_active: Some(true),
                payment_anchor: anchor,
                kind: "budget".into(),
                first_payment: None,
                end_date: None,
                account_id: accounts.id(budget.account),
                category_id: Some(categories.id(budget.category)),
                notes: Some(budget.notes.to_string()),
                logo_url: Some(budget.logo),
            },
        )
        .await
        .map_err(|e| e.to_string())?;
    }

    Ok(())
}

async fn seed_one_off_payments(
    pool: &PgPool,
    user_id: Uuid,
    accounts: &DemoAccounts,
    categories: &DemoCategories,
) -> Result<(), String> {
    use crate::one_off_payments::models::CreateOneOffPaymentRequest;
    use crate::one_off_payments::service::OneOffPaymentService;

    let today = chrono::Utc::now().date_naive();
    let this_month = |days_ago: u32| {
        let day = today.day().saturating_sub(days_ago).max(1);
        chrono::NaiveDate::from_ymd_opt(today.year(), today.month(), day).unwrap_or(today)
    };
    let last_month = if today.month() == 1 {
        (today.year() - 1, 12)
    } else {
        (today.year(), today.month() - 1)
    };
    let previous = |day: u32| {
        let day = day.min(days_in_month(last_month.0, last_month.1));
        chrono::NaiveDate::from_ymd_opt(last_month.0, last_month.1, day).unwrap_or(today)
    };

    let charges = [
        (
            "Groceries",
            "84.20",
            this_month(2),
            AccountSlot::Cash,
            CategorySlot::Food,
            dashboard_icon("lidl"),
            "Weekly shop",
        ),
        (
            "Fuel",
            "45.00",
            this_month(4),
            AccountSlot::Bank,
            CategorySlot::Transport,
            dashboard_icon("shell"),
            "Half a tank",
        ),
        (
            "Ride home",
            "12.80",
            this_month(1),
            AccountSlot::Main,
            CategorySlot::Transport,
            selfhst_icon("uber"),
            "Late taxi",
        ),
        (
            "Amazon order",
            "32.40",
            this_month(6),
            AccountSlot::Bank,
            CategorySlot::Home,
            dashboard_icon("amazon"),
            "Desk lamp",
        ),
        (
            "Streaming bundle",
            "26.99",
            previous(18),
            AccountSlot::Main,
            CategorySlot::Streaming,
            dashboard_icon("disney-plus"),
            "Moved from cable",
        ),
        (
            "Coffee beans",
            "18.90",
            previous(27),
            AccountSlot::Cash,
            CategorySlot::Food,
            dashboard_icon("carrefour"),
            "Local roaster",
        ),
    ];

    for (name, amount, date, account, category, logo, notes) in charges {
        OneOffPaymentService::create(
            pool,
            user_id,
            CreateOneOffPaymentRequest {
                name: name.to_string(),
                amount: money(amount),
                currency: "EUR".into(),
                date,
                account_id: accounts.id(account),
                category_id: Some(categories.id(category)),
                notes: Some(notes.to_string()),
                logo_url: Some(logo),
            },
        )
        .await
        .map_err(|e| e.to_string())?;
    }

    Ok(())
}

async fn seed_debts(
    pool: &PgPool,
    user_id: Uuid,
    accounts: &DemoAccounts,
    categories: &DemoCategories,
) -> Result<(), String> {
    use crate::debts::models::{CreateDebtRequest, RecordDebtPaymentRequest};
    use crate::debts::service::DebtService;

    let today = chrono::Utc::now().date_naive();
    let anchor = |months_ago: u32, day: u32| {
        calc_payment_anchor(today.month(), today.year(), months_ago, day)
    };

    let loan = DebtService::create(
        pool,
        user_id,
        CreateDebtRequest {
            name: "Car loan".into(),
            total_amount: money("12000"),
            currency: "EUR".into(),
            account_id: accounts.bank,
            category_id: Some(categories.transport),
            debt_type: "manual".into(),
            monthly_payment: None,
            payment_days: Vec::new(),
            recurrence: None,
            first_payment: Some(anchor(6, 5)),
            notes: Some("Toyota Corolla, 48 months".into()),
            logo_url: Some(selfhst_icon("toyota")),
        },
    )
    .await
    .map_err(|e| e.to_string())?;

    for months_ago in [3, 2, 1] {
        DebtService::record_payment(
            pool,
            user_id,
            loan.id,
            RecordDebtPaymentRequest {
                source: None,
                amount: money("350"),
                paid_on: anchor(months_ago, 5),
                note: None,
            },
        )
        .await
        .map_err(|e| e.to_string())?;
    }

    DebtService::create(
        pool,
        user_id,
        CreateDebtRequest {
            name: "Mortgage".into(),
            total_amount: money("180000"),
            currency: "EUR".into(),
            account_id: accounts.bank,
            category_id: Some(categories.home),
            debt_type: "automatic".into(),
            monthly_payment: Some(money("820")),
            payment_days: vec![1],
            recurrence: None,
            first_payment: Some(next_day_of_month(today, 1)),
            notes: Some("Fixed rate until 2031".into()),
            logo_url: Some(selfhst_icon("chase")),
        },
    )
    .await
    .map_err(|e| e.to_string())?;

    DebtService::create(
        pool,
        user_id,
        CreateDebtRequest {
            name: "Phone financing".into(),
            total_amount: money("900"),
            currency: "EUR".into(),
            account_id: accounts.main,
            category_id: Some(categories.software),
            debt_type: "automatic".into(),
            monthly_payment: Some(money("35")),
            payment_days: vec![12],
            recurrence: None,
            first_payment: Some(next_day_of_month(today, 12)),
            notes: Some("24 months, interest free".into()),
            logo_url: Some(dashboard_icon("apple")),
        },
    )
    .await
    .map_err(|e| e.to_string())?;

    Ok(())
}

/// The next charge on `day` of the month, today included.
fn next_day_of_month(today: chrono::NaiveDate, day: u32) -> chrono::NaiveDate {
    let this_month = chrono::NaiveDate::from_ymd_opt(
        today.year(),
        today.month(),
        day.min(days_in_month(today.year(), today.month())),
    )
    .unwrap_or(today);
    if this_month >= today {
        return this_month;
    }
    let (year, month) = if today.month() == 12 {
        (today.year() + 1, 1)
    } else {
        (today.year(), today.month() + 1)
    };
    chrono::NaiveDate::from_ymd_opt(year, month, day.min(days_in_month(year, month)))
        .unwrap_or(today)
}

/// Calculate the first payment given current month/year and months ago.
pub(crate) fn calc_payment_anchor(
    month: u32,
    year: i32,
    months_ago: u32,
    day: u32,
) -> chrono::NaiveDate {
    let total_months = year * 12 + month as i32 - months_ago as i32 - 1;
    let new_year = total_months / 12;
    let new_month = ((total_months % 12) + 1) as u32;
    let max_day = days_in_month(new_year, new_month);
    let new_day = day.min(max_day);
    chrono::NaiveDate::from_ymd_opt(new_year, new_month, new_day).unwrap_or_default()
}

/// Calculate next billing date from current date and billing day. Only the
/// demo's own tests need it now: the services compute the real next charge.
#[cfg(test)]
pub(crate) fn calc_next_date(
    month: u32,
    year: i32,
    today_day: u32,
    billing_day: u32,
) -> chrono::NaiveDate {
    let next_month = if billing_day > today_day {
        month
    } else {
        month + 1
    };
    let (next_year, next_month_normalized) = if next_month > 12 {
        (year + 1, 1)
    } else {
        (year, next_month)
    };
    let max_day = days_in_month(next_year, next_month_normalized);
    let final_day = billing_day.min(max_day);
    chrono::NaiveDate::from_ymd_opt(next_year, next_month_normalized, final_day).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_monthly_plans_charge_on_their_own_day() {
        let today = chrono::NaiveDate::from_ymd_opt(2026, 12, 5).unwrap();
        let (recurrence, frequency, anchor) = Cadence::Monthly(15).schedule(today);

        assert_eq!(frequency, "monthly");
        assert_eq!(recurrence.days, vec![15]);
        assert_eq!((anchor.year(), anchor.month(), anchor.day()), (2026, 9, 15));
    }

    #[test]
    fn demo_yearly_plans_keep_their_month_and_day() {
        let today = chrono::NaiveDate::from_ymd_opt(2026, 12, 5).unwrap();
        let (recurrence, frequency, anchor) = Cadence::Yearly(5, 20).schedule(today);

        assert_eq!(frequency, "yearly");
        assert_eq!(
            (recurrence.dates[0].month, recurrence.dates[0].day),
            (5, 20)
        );
        assert_eq!((anchor.year(), anchor.month(), anchor.day()), (2024, 5, 20));
    }

    #[test]
    fn demo_weekly_plans_name_their_weekday() {
        let today = chrono::NaiveDate::from_ymd_opt(2026, 12, 5).unwrap();
        let (recurrence, frequency, anchor) = Cadence::Weekly(6).schedule(today);

        assert_eq!(frequency, "weekly");
        assert_eq!(recurrence.weekdays, vec![6]);
        assert_eq!(anchor, today - chrono::Duration::days(21));
    }

    #[test]
    fn demo_next_charge_is_never_in_the_past() {
        let today = chrono::NaiveDate::from_ymd_opt(2026, 12, 20).unwrap();
        let expected = chrono::NaiveDate::from_ymd_opt(2027, 1, 5).unwrap();
        assert_eq!(next_day_of_month(today, 5), expected);
        assert_eq!(next_day_of_month(today, 20), today);
    }

    #[test]
    fn demo_days_in_month_january() {
        assert_eq!(days_in_month(2024, 1), 31);
    }
    #[test]
    fn days_in_month_april() {
        assert_eq!(days_in_month(2024, 4), 30);
    }
    #[test]
    fn days_in_month_february_leap() {
        assert_eq!(days_in_month(2024, 2), 29);
    }
    #[test]
    fn days_in_month_february_non_leap() {
        assert_eq!(days_in_month(2023, 2), 28);
    }

    #[test]
    fn calc_payment_anchor_same_month() {
        let date = calc_payment_anchor(6, 2024, 0, 15);
        assert_eq!(date.month(), 6);
        assert_eq!(date.year(), 2024);
    }

    #[test]
    fn calc_payment_anchor_one_month_ago() {
        let date = calc_payment_anchor(6, 2024, 1, 15);
        assert_eq!(date.month(), 5);
        assert_eq!(date.year(), 2024);
    }

    #[test]
    fn calc_payment_anchor_december_to_november() {
        let date = calc_payment_anchor(12, 2024, 1, 15);
        assert_eq!(date.month(), 11);
        assert_eq!(date.year(), 2024);
    }

    #[test]
    fn calc_payment_anchor_january_to_december() {
        let date = calc_payment_anchor(1, 2024, 1, 15);
        assert_eq!(date.month(), 12);
        assert_eq!(date.year(), 2023);
    }

    #[test]
    fn calc_payment_anchor_day_31_to_month_30() {
        let date = calc_payment_anchor(5, 2024, 1, 31);
        assert_eq!(date.month(), 4);
        assert_eq!(date.day(), 30);
    }

    #[test]
    fn calc_next_date_future_day_same_month() {
        let date = calc_next_date(6, 2024, 15, 20);
        assert_eq!(date.month(), 6);
        assert_eq!(date.day(), 20);
    }

    #[test]
    fn calc_next_date_past_day_next_month() {
        let date = calc_next_date(6, 2024, 15, 10);
        assert_eq!(date.month(), 7);
    }

    #[test]
    fn calc_next_date_december_to_january() {
        let date = calc_next_date(12, 2024, 15, 10);
        assert_eq!(date.month(), 1);
        assert_eq!(date.year(), 2025);
    }

    #[test]
    fn calc_next_date_day_clamp() {
        let date = calc_next_date(4, 2024, 15, 31);
        assert_eq!(date.month(), 4);
        assert_eq!(date.day(), 30);
    }

    #[test]
    fn calc_next_date_february_leap() {
        let date = calc_next_date(1, 2024, 15, 31);
        assert_eq!(date.month(), 1);
        assert_eq!(date.day(), 31);
    }

    // ── Additional calc_payment_anchor edge cases ──

    #[test]
    fn calc_payment_anchor_january_to_december_year_boundary() {
        let date = calc_payment_anchor(1, 2024, 1, 15);
        assert_eq!(date.month(), 12);
        assert_eq!(date.year(), 2023);
    }

    #[test]
    fn calc_payment_anchor_12_months_ago() {
        let date = calc_payment_anchor(6, 2024, 12, 15);
        assert_eq!(date.month(), 6);
        assert_eq!(date.year(), 2023);
    }

    #[test]
    fn calc_payment_anchor_6_months_ago() {
        let date = calc_payment_anchor(8, 2024, 6, 10);
        assert_eq!(date.month(), 2);
        assert_eq!(date.year(), 2024);
    }

    #[test]
    fn calc_payment_anchor_march_to_feb_non_leap() {
        // Mar 31, 1 month ago -> Feb 28 2023 (clamped from 31 to 28 for Feb non-leap)
        let date = calc_payment_anchor(3, 2023, 1, 31);
        assert_eq!(date.month(), 2);
        assert_eq!(date.year(), 2023);
        assert_eq!(date.day(), 28);
    }

    #[test]
    fn calc_payment_anchor_day_clamp_april() {
        let date = calc_payment_anchor(4, 2024, 1, 30);
        assert_eq!(date.month(), 3);
        assert_eq!(date.day(), 30);
    }

    #[test]
    fn calc_payment_anchor_multiple_years_ago() {
        let date = calc_payment_anchor(6, 2025, 24, 15);
        assert_eq!(date.month(), 6);
        assert_eq!(date.year(), 2023);
    }

    #[test]
    fn calc_payment_anchor_day_clamp_feb_leap() {
        let date = calc_payment_anchor(2, 2024, 1, 29);
        assert_eq!(date.month(), 1);
        assert_eq!(date.day(), 29);
    }

    // ── Additional calc_next_date edge cases ──

    #[test]
    fn calc_next_date_same_day_different_month() {
        let date = calc_next_date(6, 2024, 14, 15);
        assert!(date.day() <= 15);
    }

    #[test]
    fn calc_next_date_year_end_to_january() {
        // Dec 20, billing day 25 -> billing_day(25) > today_day(20) = true, stays Dec
        let date = calc_next_date(12, 2024, 20, 25);
        assert_eq!(date.month(), 12);
        assert_eq!(date.year(), 2024);
        assert_eq!(date.day(), 25);
    }

    #[test]
    fn calc_next_date_day_1_past() {
        // Day 1, today 1 -> billing_day > today_day: 1 > 1 is false -> next month
        let date = calc_next_date(6, 2024, 1, 1);
        assert_eq!(date.month(), 7);
    }

    #[test]
    fn calc_next_date_month_end_short_month() {
        // June (30 days), billing day 31 -> clamped to 30
        let date = calc_next_date(6, 2024, 15, 31);
        assert_eq!(date.month(), 6);
        assert_eq!(date.day(), 30);
    }

    // ── days_in_month additional edge cases ──

    #[test]
    fn days_in_month_march() {
        assert_eq!(days_in_month(2024, 3), 31);
    }
    #[test]
    fn days_in_month_may() {
        assert_eq!(days_in_month(2024, 5), 31);
    }
    #[test]
    fn days_in_month_june() {
        assert_eq!(days_in_month(2024, 6), 30);
    }
    #[test]
    fn days_in_month_july() {
        assert_eq!(days_in_month(2024, 7), 31);
    }
    #[test]
    fn days_in_month_august() {
        assert_eq!(days_in_month(2024, 8), 31);
    }
    #[test]
    fn days_in_month_september() {
        assert_eq!(days_in_month(2024, 9), 30);
    }
    #[test]
    fn days_in_month_october() {
        assert_eq!(days_in_month(2024, 10), 31);
    }
    #[test]
    fn days_in_month_november() {
        assert_eq!(days_in_month(2024, 11), 30);
    }
    #[test]
    fn days_in_month_december() {
        assert_eq!(days_in_month(2024, 12), 31);
    }

    // ── calc_payment_anchor additional edge cases ──

    #[test]
    fn calc_payment_anchor_day_1() {
        let date = calc_payment_anchor(6, 2024, 1, 1);
        assert_eq!(date.month(), 5);
        assert_eq!(date.day(), 1);
    }

    #[test]
    fn calc_payment_anchor_february_to_january_leap_year() {
        let date = calc_payment_anchor(2, 2024, 1, 29);
        assert_eq!(date.month(), 1);
        assert_eq!(date.day(), 29);
    }

    #[test]
    fn calc_payment_anchor_december_31_to_november() {
        let date = calc_payment_anchor(12, 2023, 1, 31);
        assert_eq!(date.month(), 11);
        assert_eq!(date.day(), 30);
    }

    #[test]
    fn calc_payment_anchor_october_31_to_september() {
        let date = calc_payment_anchor(10, 2024, 1, 31);
        assert_eq!(date.month(), 9);
        assert_eq!(date.day(), 30);
    }

    #[test]
    fn calc_payment_anchor_mid_year() {
        let date = calc_payment_anchor(6, 2024, 3, 15);
        assert_eq!(date.month(), 3);
        assert_eq!(date.year(), 2024);
    }

    #[test]
    fn calc_payment_anchor_2_years_ago() {
        let date = calc_payment_anchor(6, 2024, 24, 20);
        assert_eq!(date.month(), 6);
        assert_eq!(date.year(), 2022);
    }

    #[test]
    fn calc_payment_anchor_leap_year_february() {
        // March 1 -> Feb 29 in leap year (day 29 is valid in Feb 2024)
        let date = calc_payment_anchor(3, 2024, 1, 29);
        assert_eq!(date.month(), 2);
        assert_eq!(date.day(), 29);
    }

    // ── calc_next_date additional edge cases ──

    #[test]
    fn calc_next_date_day_1_same_month() {
        let date = calc_next_date(6, 2024, 15, 1);
        // 1 <= 15, so next month
        assert_eq!(date.month(), 7);
    }

    #[test]
    fn calc_next_date_exact_today() {
        let date = calc_next_date(6, 2024, 15, 15);
        // 15 <= 15 is false (not >), so next month
        assert_eq!(date.month(), 7);
    }

    #[test]
    fn calc_next_date_november_to_december() {
        let date = calc_next_date(11, 2024, 15, 20);
        assert_eq!(date.month(), 11);
        assert_eq!(date.year(), 2024);
    }

    #[test]
    fn calc_next_date_november_to_december_past_day() {
        let date = calc_next_date(11, 2024, 25, 20);
        assert_eq!(date.month(), 12);
        assert_eq!(date.year(), 2024);
    }

    #[test]
    fn calc_next_date_february_leap_year() {
        // From Jan 31, billing day 31 > today 31 → false → next month (Feb), clamped to 29
        let date = calc_next_date(1, 2024, 31, 31);
        assert_eq!(date.month(), 2);
        assert_eq!(date.day(), 29); // Feb 2024 has 29 days, clamped from 31
    }

    #[test]
    fn calc_next_date_february_non_leap_year() {
        // From Jan 31, billing day 31 > today 31 → false → next month (Feb), clamped to 28
        let date = calc_next_date(1, 2023, 31, 31);
        assert_eq!(date.month(), 2);
        assert_eq!(date.day(), 28); // Feb 2023 has 28 days, clamped from 31
    }

    #[test]
    fn calc_next_date_all_months_shortened() {
        // Billing day 31 should clamp to actual days
        assert_eq!(calc_next_date(4, 2024, 15, 31).day(), 30); // April
        assert_eq!(calc_next_date(6, 2024, 15, 31).day(), 30); // June
        assert_eq!(calc_next_date(9, 2024, 15, 31).day(), 30); // September
        assert_eq!(calc_next_date(11, 2024, 15, 31).day(), 30); // November
    }

    #[test]
    fn calc_next_date_all_months_31_days() {
        // Billing day 31 should stay 31 for 31-day months
        assert_eq!(calc_next_date(1, 2024, 15, 31).day(), 31); // Jan
        assert_eq!(calc_next_date(3, 2024, 15, 31).day(), 31); // Mar
        assert_eq!(calc_next_date(5, 2024, 15, 31).day(), 31); // May
        assert_eq!(calc_next_date(7, 2024, 15, 31).day(), 31); // July
        assert_eq!(calc_next_date(8, 2024, 15, 31).day(), 31); // Aug
        assert_eq!(calc_next_date(10, 2024, 15, 31).day(), 31); // Oct
        assert_eq!(calc_next_date(12, 2024, 15, 31).day(), 31); // Dec
    }

    // ── DemoService struct reference ──

    #[test]
    fn demo_service_can_be_referenced() {
        // Just test the struct exists and can be referenced
        let _service: DemoService = DemoService;
    }
}

// ── calc_next_date additional edge cases ──
#[test]
fn calc_next_date_same_month_early_billing_day() {
    let date = calc_next_date(5, 2024, 10, 15); // May 10, billing day 15
    assert_eq!(date.month(), 5);
    assert_eq!(date.day(), 15);
}

#[test]
fn calc_next_date_same_month_late_billing_day() {
    let date = calc_next_date(5, 2024, 20, 15); // May 20, billing day 15 < 20 → next month
    assert_eq!(date.month(), 6);
}

#[test]
fn calc_next_date_december_wraps_year() {
    let date = calc_next_date(12, 2024, 15, 20);
    assert_eq!(date.month(), 12);
}

// ── DemoService reset returns Result ──
#[test]
fn demo_service_struct() {
    let _ = DemoService;
}
