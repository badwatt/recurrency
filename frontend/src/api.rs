//! Authenticated REST access for the native screens.

use chrono::Local;
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::dashboard_data::{
    AccountBudget, CategoryBudget, DashboardData, UpcomingPayment, build_account_budgets,
    build_category_budgets, upcoming_payments,
};
use crate::debts::{CreateDebtRequest, RecordDebtPaymentRequest};
use crate::models::{
    Account, AccountWithCounts, AdminUser, AiSettings, CalendarItem, Category, CategoryWithCounts,
    Debt, DebtPayment, Rates, ReportResponse, Subscription, Transaction,
};
use crate::settings::{SettingsResponse, UpdateSettingsRequest};
use crate::subscriptions::CreateSubscriptionRequest;
use crate::transactions::CreateTransactionRequest;
use nsh_core::prelude::*;

pub struct Client {
    server: String,
    token: String,
}

/// A page of data, kept while the data revision and the server stay the same:
/// moving between screens shows what was already there instead of the loading
/// card again. A mutation bumps the revision (or the user logs into another
/// server) and the next mount fetches.
struct Cached<T>(std::cell::RefCell<Option<(u64, String, T)>>);

impl<T: Clone> Cached<T> {
    const fn new() -> Self {
        Self(std::cell::RefCell::new(None))
    }

    fn get(&self, server: &str) -> Option<T> {
        let revision = crate::ui::data_revision();
        self.0
            .borrow()
            .as_ref()
            .filter(|(at, host, _)| *at == revision && host == server)
            .map(|(_, _, value)| value.clone())
    }

    fn put(&self, server: &str, value: &T) {
        *self.0.borrow_mut() = Some((
            crate::ui::data_revision(),
            server.to_string(),
            value.clone(),
        ));
    }
}

thread_local! {
    static DASHBOARD_CACHE: Cached<DashboardData> = const { Cached::new() };
    static SUBSCRIPTIONS_CACHE: Cached<SubscriptionsData> = const { Cached::new() };
    static TRANSACTIONS_CACHE: Cached<TransactionsData> = const { Cached::new() };
    static DEBTS_CACHE: Cached<DebtsData> = const { Cached::new() };
}

/// A screen's data as it was last seen, so a mount can draw it at once instead
/// of a loading card while the fetch catches up.
pub fn cached_dashboard(server: &str) -> Option<DashboardData> {
    DASHBOARD_CACHE.with(|cache| cache.get(server))
}

pub fn cached_subscriptions(server: &str) -> Option<SubscriptionsData> {
    SUBSCRIPTIONS_CACHE.with(|cache| cache.get(server))
}

pub fn cached_transactions(server: &str) -> Option<TransactionsData> {
    TRANSACTIONS_CACHE.with(|cache| cache.get(server))
}

pub fn cached_debts(server: &str) -> Option<DebtsData> {
    DEBTS_CACHE.with(|cache| cache.get(server))
}

/// The dashboard's data as a resource, drawn from the last visit at once and
/// refreshed on every data revision.
pub fn dashboard_resource(
    server: String,
    token: String,
    currency: String,
) -> Resource<DashboardData, String> {
    let fetch = {
        let server = server.clone();
        move |_, _| {
            let server = server.clone();
            let token = token.clone();
            let currency = currency.clone();
            async move { load_dashboard(server, token, currency).await }
        }
    };
    match cached_dashboard(&server) {
        Some(seed) => resource_with_value(seed, || Some(crate::ui::data_revision()), fetch),
        None => resource(|| Some(crate::ui::data_revision()), fetch),
    }
}

pub fn subscriptions_resource(
    server: String,
    token: String,
    currency: String,
) -> Resource<SubscriptionsData, String> {
    let fetch = {
        let server = server.clone();
        move |_, _| {
            let server = server.clone();
            let token = token.clone();
            let currency = currency.clone();
            async move { load_subscriptions(server, token, currency).await }
        }
    };
    match cached_subscriptions(&server) {
        Some(seed) => resource_with_value(seed, || Some(crate::ui::data_revision()), fetch),
        None => resource(|| Some(crate::ui::data_revision()), fetch),
    }
}

pub fn transactions_resource(
    server: String,
    token: String,
    currency: String,
) -> Resource<TransactionsData, String> {
    let fetch = {
        let server = server.clone();
        move |_, _| {
            let server = server.clone();
            let token = token.clone();
            let currency = currency.clone();
            async move { load_transactions(server, token, currency).await }
        }
    };
    match cached_transactions(&server) {
        Some(seed) => resource_with_value(seed, || Some(crate::ui::data_revision()), fetch),
        None => resource(|| Some(crate::ui::data_revision()), fetch),
    }
}

pub fn debts_resource(
    server: String,
    token: String,
    currency: String,
) -> Resource<DebtsData, String> {
    let fetch = {
        let server = server.clone();
        move |_, _| {
            let server = server.clone();
            let token = token.clone();
            let currency = currency.clone();
            async move { load_debts(server, token, currency).await }
        }
    };
    match cached_debts(&server) {
        Some(seed) => resource_with_value(seed, || Some(crate::ui::data_revision()), fetch),
        None => resource(|| Some(crate::ui::data_revision()), fetch),
    }
}

/// Why a body that is not JSON usually is not JSON: the address serves the
/// page, not the API.
fn unexpected(body: &str) -> String {
    if body.trim_start().starts_with('<') {
        "The address answered with a web page, not the API: point this device at the \nserver's own address (or put a proxy in front)".to_string()
    } else {
        "The server returned an unexpected response".to_string()
    }
}

impl Client {
    pub fn new(server: String, token: String) -> Self {
        Self { server, token }
    }

    pub async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, String> {
        let request = HttpRequest::get(format!("{}{path}", self.server.trim_end_matches('/')))
            .header("Authorization", format!("Bearer {}", self.token));
        let response = fetch(request).await?;
        if !response.ok() {
            return Err(format!("The server answered {}", response.status()));
        }
        let body = response.text();
        serde_json::from_str(&body).map_err(|_| unexpected(&body))
    }

    pub async fn post<T: DeserializeOwned, B: Serialize>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T, String> {
        let json = serde_json::to_string(body).map_err(|error| error.to_string())?;
        let request =
            HttpRequest::post(format!("{}{path}", self.server.trim_end_matches('/')), json)
                .header("Authorization", format!("Bearer {}", self.token))
                .header("Content-Type", "application/json");
        let response = fetch(request).await?;
        if !response.ok() {
            return Err(format!("The server answered {}", response.status()));
        }
        crate::ui::bump_data();
        let body = response.text();
        serde_json::from_str(&body).map_err(|_| unexpected(&body))
    }

    pub async fn put<T: DeserializeOwned, B: Serialize>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T, String> {
        let json = serde_json::to_string(body).map_err(|error| error.to_string())?;
        let request = HttpRequest::new(
            "PUT",
            format!("{}{path}", self.server.trim_end_matches('/')),
        )
        .header("Authorization", format!("Bearer {}", self.token))
        .header("Content-Type", "application/json")
        .body(json);
        let response = fetch(request).await?;
        if !response.ok() {
            return Err(format!("The server answered {}", response.status()));
        }
        crate::ui::bump_data();
        let body = response.text();
        serde_json::from_str(&body).map_err(|_| unexpected(&body))
    }

    pub async fn delete(&self, path: &str) -> Result<(), String> {
        let request = HttpRequest::new(
            "DELETE",
            format!("{}{path}", self.server.trim_end_matches('/')),
        )
        .header("Authorization", format!("Bearer {}", self.token));
        let response = fetch(request).await?;
        if response.ok() {
            crate::ui::bump_data();
            Ok(())
        } else {
            Err(format!("The server answered {}", response.status()))
        }
    }

    async fn rates(&self, currency: &str) -> Rates {
        self.get(&format!("/api/currency/rates?base={currency}"))
            .await
            .unwrap_or_default()
    }
}

/// Fills the screens' caches once, in the background: the first visit to each
/// screen then has something to draw while it refreshes.
pub fn prefetch(server: String, token: String, currency: String) {
    let cached_server = server.clone();
    spawn(async move {
        let _ = load_subscriptions(cached_server.clone(), token.clone(), currency.clone()).await;
        let _ = load_transactions(cached_server.clone(), token.clone(), currency.clone()).await;
        let _ = load_debts(cached_server.clone(), token.clone(), currency.clone()).await;
        let _ = load_dashboard(server, token, currency).await;
    });
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SubscriptionsData {
    pub subscriptions: Vec<Subscription>,
    pub accounts: Vec<Account>,
    pub categories: Vec<Category>,
    pub rates: Rates,
}

pub async fn load_dashboard(
    server: String,
    token: String,
    currency: String,
) -> Result<DashboardData, String> {
    if crate::local::enabled() {
        let accounts = crate::local::accounts();
        let subscriptions = crate::local::subscriptions();
        let transactions = crate::local::transactions();
        let debts = crate::local::debts();
        let categories = crate::local::categories();
        let rates = crate::local::rates();
        let today = Local::now().date_naive();
        return Ok(DashboardData {
            accounts: build_account_budgets(
                &accounts,
                &subscriptions,
                &transactions,
                today,
                &rates,
            ),
            categories: build_category_budgets(
                &categories,
                &subscriptions,
                &transactions,
                today,
                &rates,
            ),
            upcoming: upcoming_payments(&subscriptions, &transactions, &debts, &accounts, today),
            rates,
            active_subscriptions: subscriptions.iter().filter(|item| item.is_active).count(),
        });
    }
    let api = Client::new(server.clone(), token);
    let accounts: Vec<Account> = api.get("/api/accounts").await?;
    let subscriptions: Vec<Subscription> = api.get("/api/subscriptions").await?;
    let transactions: Vec<Transaction> = api.get("/api/one-off-payments").await?;
    let debts: Vec<Debt> = api.get("/api/debts").await?;
    let categories: Vec<Category> = api.get("/api/categories").await?;
    let rates = api.rates(&currency).await;

    let today = Local::now().date_naive();
    let account_budgets: Vec<AccountBudget> =
        build_account_budgets(&accounts, &subscriptions, &transactions, today, &rates);
    let category_budgets: Vec<CategoryBudget> =
        build_category_budgets(&categories, &subscriptions, &transactions, today, &rates);
    let upcoming: Vec<UpcomingPayment> =
        upcoming_payments(&subscriptions, &transactions, &debts, &accounts, today);
    let active_subscriptions = subscriptions
        .iter()
        .filter(|subscription| subscription.is_active)
        .count();

    let data = DashboardData {
        accounts: account_budgets,
        categories: category_budgets,
        upcoming,
        rates,
        active_subscriptions,
    };
    DASHBOARD_CACHE.with(|cache| cache.put(&server, &data));
    Ok(data)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TransactionsData {
    pub transactions: Vec<Transaction>,
    pub accounts: Vec<Account>,
    pub categories: Vec<Category>,
    pub rates: Rates,
}

pub async fn load_transactions(
    server: String,
    token: String,
    currency: String,
) -> Result<TransactionsData, String> {
    if crate::local::enabled() {
        return Ok(TransactionsData {
            transactions: crate::local::transactions(),
            accounts: crate::local::accounts(),
            categories: crate::local::categories(),
            rates: crate::local::rates(),
        });
    }
    if let Some(value) = TRANSACTIONS_CACHE.with(|cache| cache.get(&server)) {
        return Ok(value);
    }
    let api = Client::new(server.clone(), token);
    let transactions: Vec<Transaction> = api.get("/api/one-off-payments").await?;
    let accounts: Vec<Account> = api.get("/api/accounts").await?;
    let categories: Vec<Category> = api.get("/api/categories").await?;
    let rates = api.rates(&currency).await;
    let data = TransactionsData {
        transactions,
        accounts,
        categories,
        rates,
    };
    TRANSACTIONS_CACHE.with(|cache| cache.put(&server, &data));
    Ok(data)
}

pub async fn create_transaction(
    server: String,
    token: String,
    request: &CreateTransactionRequest,
) -> Result<Transaction, String> {
    if crate::local::enabled() {
        return crate::local::create_transaction(request);
    }
    Client::new(server, token)
        .post("/api/one-off-payments", request)
        .await
}

pub async fn update_transaction<B: Serialize>(
    server: String,
    token: String,
    id: uuid::Uuid,
    request: &B,
) -> Result<Transaction, String> {
    if crate::local::enabled() {
        let patch = serde_json::to_value(request).map_err(|error| error.to_string())?;
        return crate::local::update_entity("transactions", id, &patch);
    }
    Client::new(server, token)
        .put(&format!("/api/one-off-payments/{id}"), request)
        .await
}

pub async fn delete_transaction(
    server: String,
    token: String,
    id: uuid::Uuid,
) -> Result<(), String> {
    if crate::local::enabled() {
        let name = match "delete_transaction" {
            "delete_transaction" => "transactions",
            "delete_subscription" => "subscriptions",
            _ => "debts",
        };
        return crate::local::delete_entity(name, id);
    }
    Client::new(server, token)
        .delete(&format!("/api/one-off-payments/{id}"))
        .await
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DebtsData {
    pub debts: Vec<Debt>,
    pub accounts: Vec<Account>,
    pub categories: Vec<Category>,
    pub rates: Rates,
}

pub async fn load_debts(
    server: String,
    token: String,
    currency: String,
) -> Result<DebtsData, String> {
    if crate::local::enabled() {
        return Ok(DebtsData {
            debts: crate::local::debts(),
            accounts: crate::local::accounts(),
            categories: crate::local::categories(),
            rates: crate::local::rates(),
        });
    }
    if let Some(value) = DEBTS_CACHE.with(|cache| cache.get(&server)) {
        return Ok(value);
    }
    let api = Client::new(server.clone(), token);
    let debts: Vec<Debt> = api.get("/api/debts").await?;
    let accounts: Vec<Account> = api.get("/api/accounts").await?;
    let categories: Vec<Category> = api.get("/api/categories").await?;
    let rates = api.rates(&currency).await;
    let data = DebtsData {
        debts,
        accounts,
        categories,
        rates,
    };
    DEBTS_CACHE.with(|cache| cache.put(&server, &data));
    Ok(data)
}

pub async fn create_debt(
    server: String,
    token: String,
    request: &CreateDebtRequest,
) -> Result<Debt, String> {
    if crate::local::enabled() {
        return crate::local::create_debt(request);
    }
    Client::new(server, token).post("/api/debts", request).await
}

pub async fn update_debt<B: Serialize>(
    server: String,
    token: String,
    id: uuid::Uuid,
    request: &B,
) -> Result<Debt, String> {
    if crate::local::enabled() {
        let patch = serde_json::to_value(request).map_err(|error| error.to_string())?;
        return crate::local::update_entity("debts", id, &patch);
    }
    Client::new(server, token)
        .put(&format!("/api/debts/{id}"), request)
        .await
}

pub async fn delete_debt(server: String, token: String, id: uuid::Uuid) -> Result<(), String> {
    if crate::local::enabled() {
        return crate::local::delete_entity("debts", id);
    }
    Client::new(server, token)
        .delete(&format!("/api/debts/{id}"))
        .await
}

pub async fn load_debt_payments(
    server: String,
    token: String,
    debt_id: uuid::Uuid,
) -> Result<Vec<DebtPayment>, String> {
    if crate::local::enabled() {
        return Ok(crate::local::payments()
            .into_iter()
            .filter(|payment| payment.debt_id == debt_id)
            .collect());
    }
    Client::new(server, token)
        .get(&format!("/api/debts/{debt_id}/payments"))
        .await
}

pub async fn record_debt_payment(
    server: String,
    token: String,
    debt_id: uuid::Uuid,
    request: &RecordDebtPaymentRequest,
) -> Result<crate::models::Debt, String> {
    if crate::local::enabled() {
        return crate::local::record_payment(debt_id, request);
    }
    Client::new(server, token)
        .post(&format!("/api/debts/{debt_id}/payments"), request)
        .await
}

/// Removes one entry of a debt's history; the one-off payment behind it goes
/// with it and the debt owes that money again.
pub async fn delete_debt_payment(
    server: String,
    token: String,
    debt_id: uuid::Uuid,
    payment_id: uuid::Uuid,
) -> Result<(), String> {
    if crate::local::enabled() {
        return crate::local::delete_payment(debt_id, payment_id).map(|_| ());
    }
    Client::new(server, token)
        .delete(&format!("/api/debts/{debt_id}/payments/{payment_id}"))
        .await
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CalendarData {
    pub items: Vec<CalendarItem>,
    pub transactions: Vec<Transaction>,
    pub rates: Rates,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReportsData {
    pub report: ReportResponse,
    pub categories: Vec<Category>,
}

pub async fn load_ai_settings(server: String, token: String) -> Result<AiSettings, String> {
    Client::new(server, token).get("/api/ai/settings").await
}

pub async fn update_ai_settings<B: Serialize>(
    server: String,
    token: String,
    request: &B,
) -> Result<AiSettings, String> {
    Client::new(server, token)
        .put("/api/ai/settings", request)
        .await
}

pub async fn load_money_counts(
    server: String,
    token: String,
) -> Result<(Vec<AccountWithCounts>, Vec<CategoryWithCounts>), String> {
    if crate::local::enabled() {
        return Ok(crate::local::money_counts());
    }
    let api = Client::new(server, token);
    let accounts: Vec<AccountWithCounts> = api.get("/api/accounts/with-counts").await?;
    let categories: Vec<CategoryWithCounts> = api.get("/api/categories/with-counts").await?;
    Ok((accounts, categories))
}

/// The account, as stored, for a form that needs its icon too.
pub async fn fetch_account(
    server: String,
    token: String,
    id: uuid::Uuid,
) -> Result<Option<Account>, String> {
    if crate::local::enabled() {
        return Ok(crate::local::accounts()
            .into_iter()
            .find(|account| account.id == id));
    }
    let accounts: Vec<Account> = Client::new(server, token).get("/api/accounts").await?;
    Ok(accounts.into_iter().find(|account| account.id == id))
}

pub async fn create_account(
    server: String,
    token: String,
    name: &str,
    icon: Option<&str>,
    color: Option<&str>,
) -> Result<Account, String> {
    if crate::local::enabled() {
        return crate::local::create_account(name, icon, color);
    }
    Client::new(server, token)
        .post(
            "/api/accounts",
            &serde_json::json!({ "name": name, "icon": icon, "color": color }),
        )
        .await
}

pub async fn set_default_account(
    server: String,
    token: String,
    id: uuid::Uuid,
) -> Result<Account, String> {
    if crate::local::enabled() {
        return crate::local::set_default_account(id);
    }
    Client::new(server, token)
        .put("/api/accounts/default", &serde_json::json!({ "id": id }))
        .await
}

pub async fn update_account(
    server: String,
    token: String,
    id: uuid::Uuid,
    name: &str,
    icon: Option<&str>,
    color: Option<&str>,
) -> Result<Account, String> {
    if crate::local::enabled() {
        let patch = serde_json::json!({ "name": name, "icon": icon, "color": color });
        return crate::local::update_entity("accounts", id, &patch);
    }
    let mut body = serde_json::Map::new();
    body.insert("name".to_string(), serde_json::json!(name));
    if let Some(icon) = icon {
        body.insert("icon".to_string(), serde_json::json!(icon));
    }
    if let Some(color) = color {
        body.insert("color".to_string(), serde_json::json!(color));
    }
    Client::new(server, token)
        .put(
            &format!("/api/accounts/{id}"),
            &serde_json::Value::Object(body),
        )
        .await
}

pub async fn delete_account_by_id(
    server: String,
    token: String,
    id: uuid::Uuid,
) -> Result<(), String> {
    if crate::local::enabled() {
        return crate::local::delete_entity("accounts", id);
    }
    Client::new(server, token)
        .delete(&format!("/api/accounts/{id}"))
        .await
}

pub async fn create_category(
    server: String,
    token: String,
    name: &str,
    icon: Option<&str>,
    color: Option<&str>,
) -> Result<Category, String> {
    if crate::local::enabled() {
        return crate::local::create_category(name, icon, color);
    }
    Client::new(server, token)
        .post(
            "/api/categories",
            &serde_json::json!({ "name": name, "icon": icon, "color": color }),
        )
        .await
}

pub async fn update_category(
    server: String,
    token: String,
    id: uuid::Uuid,
    name: &str,
    icon: Option<&str>,
    color: Option<&str>,
) -> Result<Category, String> {
    if crate::local::enabled() {
        let patch = serde_json::json!({ "name": name, "icon": icon, "color": color });
        return crate::local::update_entity("categories", id, &patch);
    }
    let mut body = serde_json::Map::new();
    body.insert("name".to_string(), serde_json::json!(name));
    if let Some(icon) = icon {
        body.insert("icon".to_string(), serde_json::json!(icon));
    }
    if let Some(color) = color {
        body.insert("color".to_string(), serde_json::json!(color));
    }
    Client::new(server, token)
        .put(
            &format!("/api/categories/{id}"),
            &serde_json::Value::Object(body),
        )
        .await
}

pub async fn delete_category_by_id(
    server: String,
    token: String,
    id: uuid::Uuid,
) -> Result<(), String> {
    if crate::local::enabled() {
        return crate::local::delete_entity("categories", id);
    }
    Client::new(server, token)
        .delete(&format!("/api/categories/{id}"))
        .await
}

#[derive(Clone, Debug, serde::Deserialize, PartialEq)]
pub struct Preferences {
    pub theme: String,
    #[serde(default)]
    pub theme_is_set: bool,
    #[serde(default = "default_first_day")]
    pub first_day_of_week: String,
    #[serde(default = "default_date_format")]
    pub date_format: String,
}

fn default_first_day() -> String {
    "monday".to_string()
}
fn default_date_format() -> String {
    "DD/MM/YYYY".to_string()
}

#[derive(Serialize)]
struct ThemeBody<'a> {
    theme: &'a str,
}

pub async fn load_preferences(server: String, token: String) -> Result<Preferences, String> {
    Client::new(server, token).get("/api/preferences").await
}

#[derive(Serialize)]
struct PreferencesPatch<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    theme: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    first_day_of_week: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    date_format: Option<&'a str>,
}

pub async fn save_first_day(
    server: String,
    token: String,
    first_day: &str,
) -> Result<Preferences, String> {
    Client::new(server, token)
        .put(
            "/api/preferences",
            &PreferencesPatch {
                theme: None,
                first_day_of_week: Some(first_day),
                date_format: None,
            },
        )
        .await
}

pub async fn save_date_format(
    server: String,
    token: String,
    date_format: &str,
) -> Result<Preferences, String> {
    Client::new(server, token)
        .put(
            "/api/preferences",
            &PreferencesPatch {
                theme: None,
                first_day_of_week: None,
                date_format: Some(date_format),
            },
        )
        .await
}

pub async fn save_theme(server: String, token: String, theme: &str) -> Result<Preferences, String> {
    Client::new(server, token)
        .put("/api/preferences", &ThemeBody { theme })
        .await
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AiMessage {
    pub role: String,
    pub content: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct AiChatResponse {
    #[serde(default)]
    pub reply: String,
    #[serde(default)]
    pub actions: Vec<serde_json::Value>,
}

#[derive(Serialize)]
struct AiChatRequest<'a> {
    messages: &'a [AiMessage],
}

#[derive(Serialize)]
struct AiModelsRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    base_url: Option<String>,
}

#[derive(Deserialize)]
struct AiModelsResponse {
    #[serde(default)]
    models: Vec<String>,
}

pub async fn transcribe(
    server: String,
    token: String,
    audio_base64: &str,
    mime_type: &str,
) -> Result<String, String> {
    #[derive(Deserialize)]
    struct Response {
        text: String,
    }
    let response: Response = Client::new(server, token)
        .post(
            "/api/ai/transcribe",
            &serde_json::json!({ "audio_base64": audio_base64, "mime_type": mime_type }),
        )
        .await?;
    Ok(response.text)
}

pub async fn ai_models(
    server: String,
    token: String,
    base_url: Option<String>,
) -> Result<Vec<String>, String> {
    let response: AiModelsResponse = Client::new(server, token)
        .post("/api/ai/models", &AiModelsRequest { base_url })
        .await?;
    Ok(response.models)
}

pub async fn ai_chat(
    server: String,
    token: String,
    messages: &[AiMessage],
) -> Result<AiChatResponse, String> {
    Client::new(server, token)
        .post("/api/ai/chat", &AiChatRequest { messages })
        .await
}

pub async fn admin_export_backup(server: String, token: String) -> Result<String, String> {
    let value: serde_json::Value = Client::new(server, token).get("/api/admin/backup").await?;
    serde_json::to_string_pretty(&value).map_err(|error| error.to_string())
}

pub async fn admin_import_backup(
    server: String,
    token: String,
    value: &serde_json::Value,
) -> Result<serde_json::Value, String> {
    Client::new(server, token)
        .post("/api/admin/backup/restore", value)
        .await
}

#[derive(Clone, Debug, Deserialize)]
pub struct Notification {
    pub id: uuid::Uuid,
    pub title: String,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub is_read: bool,
    #[serde(default)]
    pub created_at: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct NotificationList {
    #[serde(default)]
    pub notifications: Vec<Notification>,
    #[serde(default)]
    pub unread_count: i64,
}

const LATEST_RELEASE_URL: &str = "https://api.github.com/repos/badwatt/recurrency/releases/latest";

#[derive(Clone, Debug, Deserialize)]
pub struct ReleaseAsset {
    pub name: String,
    pub browser_download_url: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Release {
    pub tag_name: String,
    pub html_url: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub assets: Vec<ReleaseAsset>,
}

pub async fn latest_release() -> Option<Release> {
    let request =
        HttpRequest::get(LATEST_RELEASE_URL).header("Accept", "application/vnd.github+json");
    let response = fetch(request).await.ok()?;
    if !response.ok() {
        return None;
    }
    serde_json::from_str::<Release>(&response.text()).ok()
}

#[derive(Clone, Debug, Deserialize)]
pub struct LogoResult {
    pub url: String,
    #[serde(default)]
    pub thumbnail: String,
}

#[derive(Deserialize)]
struct LogoSearchResponse {
    #[serde(default)]
    results: Vec<LogoResult>,
}

pub async fn search_logos(server: String, query: String) -> Result<Vec<LogoResult>, String> {
    let encoded = query.replace(' ', "%20");
    let request = HttpRequest::get(format!(
        "{}/api/logos/search?q={encoded}",
        server.trim_end_matches('/')
    ));
    let response = fetch(request).await?;
    if !response.ok() {
        return Err(format!("The server answered {}", response.status()));
    }
    let body = response.text();
    let parsed: LogoSearchResponse = serde_json::from_str(&body).map_err(|_| unexpected(&body))?;
    Ok(parsed.results)
}

#[derive(Clone, Debug, Deserialize)]
pub struct DeliveryChannel {
    pub provider: String,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub config: serde_json::Value,
}

pub async fn load_delivery_channels(
    server: String,
    token: String,
) -> Result<Vec<DeliveryChannel>, String> {
    Client::new(server, token)
        .get("/api/settings/notification-channels")
        .await
}

pub async fn update_delivery_channel(
    server: String,
    token: String,
    provider: &str,
    enabled: bool,
    config: serde_json::Value,
) -> Result<DeliveryChannel, String> {
    let path = format!("/api/settings/notification-channels/{provider}");
    Client::new(server, token)
        .put(
            &path,
            &serde_json::json!({ "enabled": enabled, "config": config }),
        )
        .await
}

pub async fn test_delivery_channel(
    server: String,
    token: String,
    provider: &str,
    config: serde_json::Value,
) -> Result<(), String> {
    let path = format!("/api/settings/notification-channels/{provider}/test");
    let _: serde_json::Value = Client::new(server, token)
        .post(&path, &serde_json::json!({ "config": config }))
        .await?;
    Ok(())
}

#[derive(Clone, Debug, Deserialize)]
pub struct SummarySettings {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub frequency: String,
    #[serde(default)]
    pub hour: i16,
    #[serde(default)]
    pub minute: i16,
    #[serde(default)]
    pub timezone: String,
    #[serde(default)]
    pub weekday: Option<i16>,
    #[serde(default)]
    pub day_of_month: Option<i16>,
    #[serde(default)]
    pub period: String,
    #[serde(default)]
    pub next_run_at: Option<String>,
    #[serde(default)]
    pub last_error: Option<String>,
}

#[derive(Serialize)]
struct SummaryUpdate<'a> {
    enabled: bool,
    frequency: &'a str,
    weekday: Option<i16>,
    day_of_month: Option<i16>,
    hour: i16,
    minute: i16,
    timezone: &'a str,
    period: &'a str,
}

#[derive(Clone, Debug, Deserialize)]
pub struct CurrencySettings {
    pub provider: String,
    #[serde(default)]
    pub fixer_configured: bool,
}

pub async fn load_currency_settings(
    server: String,
    token: String,
) -> Result<CurrencySettings, String> {
    Client::new(server, token)
        .get("/api/currency/settings")
        .await
}

pub async fn save_currency_settings(
    server: String,
    token: String,
    provider: &str,
    fixer_api_key: Option<String>,
    clear_fixer_api_key: bool,
) -> Result<CurrencySettings, String> {
    Client::new(server, token)
        .put(
            "/api/currency/settings",
            &serde_json::json!({
                "provider": provider,
                "fixer_api_key": fixer_api_key,
                "clear_fixer_api_key": clear_fixer_api_key,
            }),
        )
        .await
}

pub async fn load_summary(server: String, token: String) -> Result<SummarySettings, String> {
    Client::new(server, token)
        .get("/api/settings/summary-notification")
        .await
}

pub async fn save_summary(
    server: String,
    token: String,
    enabled: bool,
    frequency: &str,
    weekday: Option<i16>,
    day_of_month: Option<i16>,
    hour: i16,
    minute: i16,
    timezone: &str,
    period: &str,
) -> Result<SummarySettings, String> {
    Client::new(server, token)
        .put(
            "/api/settings/summary-notification",
            &SummaryUpdate {
                enabled,
                frequency,
                weekday,
                day_of_month,
                hour,
                minute,
                timezone,
                period,
            },
        )
        .await
}

pub async fn send_summary_now(server: String, token: String) -> Result<(), String> {
    let _: serde_json::Value = Client::new(server, token)
        .post(
            "/api/settings/summary-notification/test",
            &serde_json::json!({}),
        )
        .await?;
    Ok(())
}

pub async fn load_notifications(server: String, token: String) -> Result<NotificationList, String> {
    Client::new(server, token).get("/api/notifications").await
}

pub async fn mark_notification_read(
    server: String,
    token: String,
    id: uuid::Uuid,
) -> Result<(), String> {
    let _: serde_json::Value = Client::new(server, token)
        .post(
            &format!("/api/notifications/{id}/read"),
            &serde_json::json!({}),
        )
        .await?;
    Ok(())
}

pub async fn mark_all_notifications_read(server: String, token: String) -> Result<(), String> {
    let _: serde_json::Value = Client::new(server, token)
        .post("/api/notifications/read-all", &serde_json::json!({}))
        .await?;
    Ok(())
}

pub async fn delete_notification(
    server: String,
    token: String,
    id: uuid::Uuid,
) -> Result<(), String> {
    Client::new(server, token)
        .delete(&format!("/api/notifications/{id}"))
        .await
}

pub async fn load_admin_users(server: String, token: String) -> Result<Vec<AdminUser>, String> {
    Client::new(server, token).get("/api/admin/users").await
}

#[derive(Serialize)]
struct RoleBody {
    is_admin: bool,
}

#[derive(Serialize)]
struct RegistrationBody {
    registration_enabled: bool,
}

#[derive(Clone, Debug, serde::Deserialize, PartialEq)]
pub struct AdminSettings {
    pub registration_enabled: bool,
}

pub async fn update_admin_role(
    server: String,
    token: String,
    id: uuid::Uuid,
    is_admin: bool,
) -> Result<AdminUser, String> {
    Client::new(server, token)
        .put(
            &format!("/api/admin/users/{id}/role"),
            &RoleBody { is_admin },
        )
        .await
}

pub async fn delete_admin_user(
    server: String,
    token: String,
    id: uuid::Uuid,
) -> Result<(), String> {
    Client::new(server, token)
        .delete(&format!("/api/admin/users/{id}"))
        .await
}

pub async fn load_admin_settings(server: String, token: String) -> Result<AdminSettings, String> {
    Client::new(server, token).get("/api/admin/settings").await
}

pub async fn update_admin_settings(
    server: String,
    token: String,
    registration_enabled: bool,
) -> Result<AdminSettings, String> {
    Client::new(server, token)
        .put(
            "/api/admin/settings",
            &RegistrationBody {
                registration_enabled,
            },
        )
        .await
}

pub async fn import_backup(
    server: String,
    token: String,
    backup: &serde_json::Value,
) -> Result<serde_json::Value, String> {
    if crate::local::enabled() {
        crate::local::import_backup(backup)?;
        return Ok(backup.clone());
    }
    Client::new(server, token)
        .post("/api/backup/import", backup)
        .await
}

pub async fn export_backup(server: String, token: String) -> Result<String, String> {
    if crate::local::enabled() {
        return serde_json::to_string_pretty(&crate::local::export_backup())
            .map_err(|error| error.to_string());
    }
    let request = HttpRequest::get(format!("{}/api/backup", server.trim_end_matches('/')))
        .header("Authorization", format!("Bearer {token}"));
    let response = fetch(request).await?;
    if response.ok() {
        Ok(response.text())
    } else {
        Err(format!("The server answered {}", response.status()))
    }
}

pub async fn delete_account(server: String, token: String, password: String) -> Result<(), String> {
    if crate::local::enabled() {
        let _ = password;
        crate::local::reset();
        return Ok(());
    }
    Client::new(server, token)
        .post(
            "/api/settings/account",
            &serde_json::json!({"password": password}),
        )
        .await
}

pub async fn update_settings(
    server: String,
    token: String,
    request: &UpdateSettingsRequest,
) -> Result<SettingsResponse, String> {
    if crate::local::enabled() {
        let mut session = crate::local::session();
        if let Some(name) = request.name.clone() {
            session.user.name = Some(name);
        }
        if let Some(email) = request.email.clone() {
            session.user.email = email;
        }
        if let Some(currency) = request.currency.clone() {
            session.user.currency = currency;
        }
        if let Some(avatar) = request.avatar.clone() {
            session.user.avatar = (!avatar.is_empty()).then_some(avatar);
        }
        crate::auth::store_session(&session);
        return Ok(SettingsResponse { user: session.user });
    }
    Client::new(server, token)
        .put("/api/settings", request)
        .await
}

pub async fn load_report(
    server: String,
    token: String,
    year: i32,
    month: u32,
) -> Result<ReportsData, String> {
    if crate::local::enabled() {
        return Ok(ReportsData {
            report: crate::local::report(year, month),
            categories: crate::local::categories(),
        });
    }
    let api = Client::new(server, token);
    let report: ReportResponse = api
        .get(&format!("/api/reports/summary?year={year}&month={month}"))
        .await?;
    let categories: Vec<Category> = api.get("/api/categories").await?;
    Ok(ReportsData { report, categories })
}

pub async fn load_calendar(
    server: String,
    token: String,
    currency: String,
    year: i32,
    month: u32,
) -> Result<CalendarData, String> {
    if crate::local::enabled() {
        let (items, transactions) = crate::local::calendar(year, month);
        return Ok(CalendarData {
            items,
            transactions,
            rates: crate::local::rates(),
        });
    }
    let api = Client::new(server, token);
    let items: Vec<CalendarItem> = api
        .get(&format!(
            "/api/subscriptions/calendar?year={year}&month={month}"
        ))
        .await?;
    let transactions: Vec<Transaction> = api.get("/api/one-off-payments").await?;
    let rates = api.rates(&currency).await;
    Ok(CalendarData {
        items,
        transactions,
        rates,
    })
}

pub async fn load_subscriptions(
    server: String,
    token: String,
    currency: String,
) -> Result<SubscriptionsData, String> {
    if crate::local::enabled() {
        return Ok(SubscriptionsData {
            subscriptions: crate::local::subscriptions(),
            accounts: crate::local::accounts(),
            categories: crate::local::categories(),
            rates: crate::local::rates(),
        });
    }
    if let Some(value) = SUBSCRIPTIONS_CACHE.with(|cache| cache.get(&server)) {
        return Ok(value);
    }
    let api = Client::new(server.clone(), token);
    let subscriptions: Vec<Subscription> = api.get("/api/subscriptions").await?;
    let accounts: Vec<Account> = api.get("/api/accounts").await?;
    let categories: Vec<Category> = api.get("/api/categories").await?;
    let rates = api.rates(&currency).await;
    let data = SubscriptionsData {
        subscriptions,
        accounts,
        categories,
        rates,
    };
    SUBSCRIPTIONS_CACHE.with(|cache| cache.put(&server, &data));
    Ok(data)
}

pub async fn create_subscription(
    server: String,
    token: String,
    request: &CreateSubscriptionRequest,
) -> Result<Subscription, String> {
    if crate::local::enabled() {
        return crate::local::create_subscription(request);
    }
    Client::new(server, token)
        .post("/api/subscriptions", request)
        .await
}

pub async fn update_subscription<B: Serialize>(
    server: String,
    token: String,
    id: uuid::Uuid,
    request: &B,
) -> Result<Subscription, String> {
    if crate::local::enabled() {
        let patch = serde_json::to_value(request).map_err(|error| error.to_string())?;
        return crate::local::update_entity("subscriptions", id, &patch);
    }
    Client::new(server, token)
        .put(&format!("/api/subscriptions/{id}"), request)
        .await
}

pub async fn delete_subscription(
    server: String,
    token: String,
    id: uuid::Uuid,
) -> Result<(), String> {
    if crate::local::enabled() {
        let name = match "delete_subscription" {
            "delete_transaction" => "transactions",
            "delete_subscription" => "subscriptions",
            _ => "debts",
        };
        return crate::local::delete_entity(name, id);
    }
    Client::new(server, token)
        .delete(&format!("/api/subscriptions/{id}"))
        .await
}

#[cfg(test)]
mod tests {
    #[test]
    fn deleting_a_debt_uses_local_storage_in_local_mode() {
        let source = include_str!("api.rs");
        let start = source.find("pub async fn delete_debt").unwrap();
        let end = source[start..]
            .find("pub async fn load_debt_payments")
            .unwrap()
            + start;
        assert!(source[start..end].contains("crate::local::delete_entity(\"debts\", id)"));
    }
}
