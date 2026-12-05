use chrono::NaiveDate;
use dioxus::prelude::*;
use rust_decimal::Decimal;
use uuid::Uuid;

use crate::components::button::{Button, ButtonSize, ButtonVariant};
use crate::components::date_picker::DatePicker;
use crate::components::dialog::Dialog;
use crate::components::field::Field;
use crate::components::input::Input;
use crate::components::logo_search::LogoSearch;
use crate::components::molecules::billing_schedule::BillingSchedule;
use crate::components::molecules::money_title::{MoneyTitle, MoneyTitleKind};
use crate::components::select_menu::{SelectMenu, SelectOption};
use crate::components::textarea::Textarea;
use crate::components::{AccountCombobox, CategoryCombobox};
use crate::state::accounts::ACCOUNTS;
use crate::state::categories::CATEGORIES;
use crate::storage::provider::Storage;
use crate::utils::constants::CURRENCIES;

/// What the shared editor is editing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditKind {
    Subscription,
    Budget,
    OneOff,
    Debt,
    Amortization,
}

impl EditKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Subscription => "Subscription",
            Self::Budget => "Budget",
            Self::OneOff => "One-off payment",
            Self::Debt => "Debt",
            Self::Amortization => "Amortization",
        }
    }
}

const DEBT_TYPES: [(&str, &str); 2] = [
    ("manual", "Manual — I record each payment"),
    ("automatic", "Automatic — paid month by month"),
];

fn title_kind(kind: EditKind) -> MoneyTitleKind {
    match kind {
        EditKind::Subscription => MoneyTitleKind::Subscription,
        EditKind::Budget => MoneyTitleKind::Budget,
        EditKind::OneOff => MoneyTitleKind::OneOff,
        EditKind::Debt => MoneyTitleKind::Debt,
        EditKind::Amortization => MoneyTitleKind::Amortization,
    }
}

fn edit_kind(kind: MoneyTitleKind) -> EditKind {
    match kind {
        MoneyTitleKind::Subscription => EditKind::Subscription,
        MoneyTitleKind::Budget => EditKind::Budget,
        MoneyTitleKind::OneOff => EditKind::OneOff,
        MoneyTitleKind::Debt => EditKind::Debt,
        MoneyTitleKind::Amortization => EditKind::Amortization,
    }
}

fn subtitle_for(kind: EditKind, editing: bool) -> &'static str {
    match (kind, editing) {
        (EditKind::Subscription | EditKind::Budget, true) => {
            "Update the recurring expense or subscription."
        }
        (EditKind::Subscription | EditKind::Budget, false) => {
            "Add a new recurring expense or subscription."
        }
        (EditKind::OneOff, true) => "Update the one-off payment.",
        (EditKind::OneOff, false) => "Add a one-off payment.",
        (EditKind::Amortization, _) => "Apply a payment to the selected debt.",
        (EditKind::Debt, true) => "Update the debt and its payment plan.",
        (EditKind::Debt, false) => "Add a manual debt or a month-by-month plan.",
    }
}

fn name_placeholder(kind: EditKind) -> &'static str {
    match kind {
        EditKind::Subscription | EditKind::Budget => "Netflix, Spotify, etc.",
        EditKind::Amortization => "",
        EditKind::Debt => "Mortgage, car loan…",
        EditKind::OneOff => "Coffee, taxi, etc.",
    }
}

/// Subscriptions and budgets share one table; every other kind has its own.
fn family(kind: EditKind) -> u8 {
    match kind {
        EditKind::Subscription | EditKind::Budget => 0,
        EditKind::OneOff => 1,
        EditKind::Debt => 2,
        EditKind::Amortization => 3,
    }
}

fn plan_kind(kind: EditKind) -> String {
    if kind == EditKind::Budget {
        "budget".to_string()
    } else {
        "subscription".to_string()
    }
}

/// The form's values, independent of the kind of money it is editing.
struct Draft {
    debt_id: Option<Uuid>,
    source: Option<crate::models::debt::PaymentSource>,
    kind: EditKind,
    name: String,
    amount: Decimal,
    charge: Decimal,
    currency: String,
    day: NaiveDate,
    end_date: Option<NaiveDate>,
    account_id: Option<Uuid>,
    category_id: Option<Uuid>,
    notes: String,
    logo_url: String,
    frequency: String,
    schedule_day: Option<i16>,
    monthly_payment: Option<Decimal>,
    debt_type: String,
    recurrence: crate::models::subscription::Recurrence,
}

impl Draft {
    async fn save_payment(&self) -> Result<(), crate::api::client::ApiError> {
        let debt = self
            .debt_id
            .ok_or_else(|| crate::api::client::ApiError::Http(400, "Choose a debt".into()))?;
        Storage::record_debt_payment(
            &debt,
            &crate::models::debt::RecordDebtPaymentRequest {
                source: self.source,
                amount: self.amount,
                paid_on: self.day,
                note: Some(self.notes.clone()),
            },
        )
        .await
        .map(|_| ())
    }

    fn plan_request(&self) -> crate::models::subscription::CreateSubscriptionRequest {
        crate::models::subscription::CreateSubscriptionRequest {
            kind: plan_kind(self.kind),
            name: self.name.clone(),
            amount: self.charge,
            currency: self.currency.clone(),
            frequency: if self.frequency.is_empty() {
                "monthly".to_string()
            } else {
                self.frequency.clone()
            },
            schedule_day: self.schedule_day,
            schedule_month: None,
            is_active: Some(true),
            recurrence: Some(self.recurrence.clone()),
            payment_anchor: self.day,
            first_payment: None,
            end_date: self.end_date,
            account_id: self.account_id.unwrap_or(Uuid::nil()),
            category_id: self.category_id,
            notes: Some(self.notes.clone()),
            logo_url: Some(self.logo_url.clone()),
        }
    }

    fn one_off_request(&self) -> crate::models::transaction::CreateTransactionRequest {
        crate::models::transaction::CreateTransactionRequest {
            name: self.name.clone(),
            amount: self.charge,
            currency: self.currency.clone(),
            date: self.day,
            account_id: self.account_id.unwrap_or(Uuid::nil()),
            category_id: self.category_id,
            notes: Some(self.notes.clone()),
            logo_url: Some(self.logo_url.clone()),
        }
    }

    fn debt_request(&self) -> crate::models::debt::CreateDebtRequest {
        crate::models::debt::CreateDebtRequest {
            name: self.name.clone(),
            total_amount: self.amount,
            currency: self.currency.clone(),
            account_id: self.account_id.unwrap_or(Uuid::nil()),
            category_id: self.category_id,
            debt_type: if self.debt_type.is_empty() {
                "manual".to_string()
            } else {
                self.debt_type.clone()
            },
            monthly_payment: self.monthly_payment,
            payment_days: self.recurrence.days.clone(),
            first_payment: Some(self.day),
            clear_first_payment: false,
            notes: Some(self.notes.clone()),
            logo_url: Some(self.logo_url.clone()),
        }
    }

    async fn create(&self) -> Result<(), crate::api::client::ApiError> {
        match self.kind {
            EditKind::Subscription | EditKind::Budget => {
                Storage::create_subscription(&self.plan_request())
                    .await
                    .map(|_| ())
            }
            EditKind::OneOff => Storage::create_transaction(&self.one_off_request())
                .await
                .map(|_| ()),
            EditKind::Amortization => self.save_payment().await,
            EditKind::Debt => Storage::create_debt(&self.debt_request()).await.map(|_| ()),
        }
    }

    async fn update(&self, id: Uuid) -> Result<(), crate::api::client::ApiError> {
        match self.kind {
            EditKind::Subscription | EditKind::Budget => {
                let request = crate::models::subscription::UpdateSubscriptionRequest {
                    kind: Some(plan_kind(self.kind)),
                    account_id: self.account_id,
                    category_id: self.category_id,
                    name: Some(self.name.clone()),
                    amount: Some(self.charge),
                    currency: Some(self.currency.clone()),
                    frequency: Some(if self.frequency.is_empty() {
                        "monthly".to_string()
                    } else {
                        self.frequency.clone()
                    }),
                    payment_anchor: Some(self.day),
                    recurrence: Some(self.recurrence.clone()),
                    schedule_day: self.schedule_day,
                    end_date: self.end_date,
                    clear_end_date: self.end_date.is_none(),
                    notes: Some(self.notes.clone()),
                    logo_url: Some(self.logo_url.clone()),
                    ..Default::default()
                };
                Storage::update_subscription(&id, &request)
                    .await
                    .map(|_| ())
            }
            EditKind::OneOff => {
                let request = crate::models::transaction::UpdateTransactionRequest {
                    debt_payment_id: None,
                    debt_id: None,
                    is_paused: None,
                    name: Some(self.name.clone()),
                    amount: Some(self.charge),
                    currency: Some(self.currency.clone()),
                    date: Some(self.day),
                    account_id: self.account_id,
                    category_id: self.category_id,
                    notes: Some(self.notes.clone()),
                    logo_url: Some(self.logo_url.clone()),
                };
                Storage::update_transaction(&id, &request).await.map(|_| ())
            }
            EditKind::Amortization => self.save_payment().await,
            EditKind::Debt => {
                let request = crate::models::debt::UpdateDebtRequest {
                    name: Some(self.name.clone()),
                    total_amount: Some(self.amount),
                    currency: Some(self.currency.clone()),
                    account_id: self.account_id,
                    category_id: self.category_id,
                    debt_type: Some(self.debt_type.clone()),
                    monthly_payment: self.monthly_payment,
                    payment_days: Some(self.recurrence.days.clone()),
                    first_payment: Some(self.day),
                    notes: Some(self.notes.clone()),
                    logo_url: Some(self.logo_url.clone()),
                    ..Default::default()
                };
                Storage::update_debt(&id, &request).await.map(|_| ())
            }
        }
    }
}

/// The record leaves its table when the editor saves it as another kind.
async fn delete_converted(kind: EditKind, id: Uuid) -> Result<(), crate::api::client::ApiError> {
    match kind {
        EditKind::Subscription | EditKind::Budget => Storage::delete_subscription(&id).await,
        EditKind::Amortization | EditKind::OneOff => Storage::delete_transaction(&id).await,
        EditKind::Debt => Storage::delete_debt(&id).await,
    }
}

/// Everything the editor needs to open on an existing record.
#[derive(Debug, Clone, PartialEq)]
pub struct EditTarget {
    /// Original or preselected parent of an amortization.
    pub debt_id: Option<Uuid>,
    pub kind: EditKind,
    /// No id: the dialog is creating rather than editing.
    pub id: Option<Uuid>,
    pub name: String,
    pub amount: String,
    pub currency: String,
    pub date: NaiveDate,
    /// Whether the record already carries that date; a new one may start empty.
    pub has_date: bool,
    pub end_date: Option<NaiveDate>,
    pub account_id: Uuid,
    pub category_id: Uuid,
    pub notes: String,
    pub frequency: String,
    pub monthly_payment: String,
    pub debt_type: String,
    pub logo_url: String,
    pub schedule_day: String,
    pub recurrence: crate::models::subscription::Recurrence,
}

/// One dialog for every kind of money: the same fields, the same endpoints.
#[component]
pub fn EntityDialog(target: Signal<Option<EditTarget>>, on_saved: EventHandler<()>) -> Element {
    let mut selected_debt = use_signal(String::new);
    let mut name = use_signal(String::new);
    let mut amount = use_signal(String::new);
    let mut date = use_signal(String::new);
    let mut end_date = use_signal(String::new);
    let mut currency = use_signal(String::new);
    let mut account = use_signal(String::new);
    let mut category = use_signal(String::new);
    let mut notes = use_signal(String::new);
    let mut frequency = use_signal(String::new);
    let mut monthly = use_signal(String::new);
    let mut logo = use_signal(String::new);
    let mut schedule_day = use_signal(String::new);
    let mut debt_type = use_signal(String::new);
    let mut recurrence = use_signal(crate::models::subscription::Recurrence::default);
    // What the record was when the editor opened: saving it as another family
    // moves it to that table instead of updating the old one.
    let mut origin_kind = use_signal(|| Option::<EditKind>::None);
    let mut origin_loaded = use_signal(|| false);
    let mut saving = use_signal(|| false);
    let mut error = use_signal(String::new);

    // Load the lists the pickers read, once.
    use_hook(move || {
        spawn(async move {
            if crate::state::debts::DEBTS().debts.is_empty() {
                match Storage::list_debts().await {
                    Ok(debts) => crate::state::debts::DEBTS.write().set_data(debts),
                    Err(e) => crate::state::debts::DEBTS.write().set_error(e.to_string()),
                }
            }
            if CATEGORIES().categories.is_empty()
                && let Ok(data) = Storage::list_categories().await
            {
                CATEGORIES.write().set_data(data);
            }
            if ACCOUNTS().accounts.is_empty()
                && let Ok(data) = Storage::list_accounts().await
            {
                ACCOUNTS.write().set_data(data);
            }
        });
    });

    // Filling the form depends only on the target: a newly created account or
    // category must stay selected instead of being reset by a list refresh.
    let opening = target();
    use_effect(use_reactive!(|(opening,)| {
        let Some(record) = opening else {
            origin_loaded.set(false);
            return;
        };
        if !origin_loaded() {
            selected_debt.set(record.debt_id.map(|id| id.to_string()).unwrap_or_default());
            origin_kind.set(Some(record.kind));
            origin_loaded.set(true);
        }
        name.set(record.name.clone());
        amount.set(record.amount.clone());
        date.set(if record.has_date {
            record.date.to_string()
        } else {
            String::new()
        });
        end_date.set(
            record
                .end_date
                .map(|value| value.to_string())
                .unwrap_or_default(),
        );
        currency.set(record.currency.clone());
        account.set(record.account_id.to_string());
        let fallback = CATEGORIES()
            .categories
            .iter()
            .find(|category| category.is_system || category.is_default)
            .map(|category| category.id.to_string())
            .unwrap_or_default();
        let chosen = record.category_id.to_string();
        category.set(if chosen.starts_with("00000000") {
            fallback
        } else {
            chosen
        });
        notes.set(record.notes.clone());
        frequency.set(record.frequency.clone());
        monthly.set(record.monthly_payment.clone());
        logo.set(record.logo_url.clone());
        schedule_day.set(record.schedule_day.clone());
        debt_type.set(record.debt_type.clone());
        recurrence.set(record.recurrence.clone());
        error.set(String::new());
    }));

    let Some(record) = target() else {
        return rsx! {};
    };
    let kind = record.kind;
    let id = record.id;
    let saving_value = saving();
    let currency_options = CURRENCIES
        .iter()
        .map(|(code, name)| SelectOption::new(*code, *name))
        .collect::<Vec<_>>();
    let debt_type_options = DEBT_TYPES
        .iter()
        .map(|(value, label)| SelectOption::new(*value, *label))
        .collect::<Vec<_>>();
    let subtitle = subtitle_for(kind, id.is_some()).to_string();
    let name_placeholder = name_placeholder(kind).to_string();

    use crate::models::debt::PaymentSource;
    let source = origin_kind().zip(id).map(|(origin, id)| match origin {
        EditKind::Debt => PaymentSource::Debt(id),
        EditKind::Amortization => PaymentSource::Amortization(id),
        EditKind::Budget | EditKind::Subscription => PaymentSource::Plan(id),
        EditKind::OneOff => PaymentSource::OneOff(id),
    });
    let debts = crate::state::debts::DEBTS.read();
    let chosen = Uuid::parse_str(&selected_debt()).ok();
    let debt_options: Vec<_> = debts
        .debts
        .iter()
        .filter(|d| {
            Some(PaymentSource::Debt(d.id)) != source
                && (d.remaining_amount > Decimal::ZERO || record.debt_id == Some(d.id))
        })
        .map(|d| SelectOption::new(d.id.to_string(), &d.name))
        .collect();
    let parent = debts.debts.iter().find(|d| Some(d.id) == chosen);
    let balance = parent.map(|d| {
        let credit =
            if record.debt_id == chosen && matches!(source, Some(PaymentSource::Amortization(_))) {
                crate::state::transactions::TRANSACTIONS
                    .read()
                    .transactions
                    .iter()
                    .find(|t| Some(t.id) == id)
                    .map_or(Decimal::ZERO, |t| t.amount)
            } else {
                Decimal::ZERO
            };
        d.remaining_amount + credit
    });
    let preview = parent.zip(balance).map(|(d, available)| {
        use crate::utils::format::{format_currency, parse_amount};
        let current = format_currency(d.remaining_amount, &d.currency);
        match parse_amount(&amount()).filter(|v| *v > Decimal::ZERO && *v <= available) {
            Some(v) => format!(
                "Remaining: {current} → {}",
                format_currency(available - v, &d.currency)
            ),
            None => format!("Remaining: {current}"),
        }
    });
    let save = move |_| {
        let Some(value) = crate::utils::format::parse_amount(&amount()) else {
            error.set("Write an amount".to_string());
            return;
        };
        let written = date().parse::<NaiveDate>().ok();
        if kind == EditKind::Amortization {
            let Some(limit) = balance else {
                error.set("Choose a debt".into());
                return;
            };
            if value <= Decimal::ZERO {
                error.set("The amount has to be positive".into());
                return;
            }
            if value > limit {
                error.set("Payment exceeds the remaining debt".into());
                return;
            }
        }
        if matches!(kind, EditKind::OneOff | EditKind::Amortization) && written.is_none() {
            error.set("Write a date".to_string());
            return;
        }
        // Without a first payment, the first charge is the next scheduled day.
        let day = written.unwrap_or_else(|| {
            crate::utils::recurrence::first_scheduled_charge(
                chrono::Local::now().date_naive(),
                recurrence(),
            )
        });
        let draft = Draft {
            debt_id: chosen,
            source,
            kind,
            name: name(),
            amount: value,
            // A debt converts into the charge a plan or one-off would carry.
            charge: if origin_kind() == Some(EditKind::Debt) && kind != EditKind::Debt {
                crate::utils::format::parse_amount(&monthly()).unwrap_or(value)
            } else {
                value
            },
            currency: currency(),
            day,
            end_date: end_date().parse::<NaiveDate>().ok(),
            account_id: Uuid::parse_str(&account()).ok(),
            category_id: Uuid::parse_str(&category()).ok(),
            notes: notes(),
            logo_url: logo(),
            frequency: frequency(),
            schedule_day: schedule_day().trim().parse::<i16>().ok(),
            monthly_payment: crate::utils::format::parse_amount(&monthly()),
            debt_type: debt_type(),
            recurrence: recurrence(),
        };
        let origin = origin_kind();
        let id = id;
        saving.set(true);

        spawn(async move {
            let saved = match (origin, id) {
                (Some(from), Some(id))
                    if draft.kind != EditKind::Amortization
                        && family(from) != family(draft.kind) =>
                {
                    match draft.create().await {
                        Ok(()) => delete_converted(from, id).await,
                        Err(failure) => Err(failure),
                    }
                }
                (_, Some(id)) => draft.update(id).await,
                (_, None) => draft.create().await,
            };

            match saved {
                Ok(()) => {
                    target.set(None);
                    on_saved.call(());
                }
                Err(failure) => error.set(failure.to_string()),
            }
            saving.set(false);
        });
    };

    let footer = Some(rsx! {
        Button {
            variant: ButtonVariant::Outline,
            size: ButtonSize::Sm,
            aria_label: Some("Cancel editing".to_string()),
            onclick: move |_| target.set(None),
            "Cancel"
        }
        Button {
            variant: ButtonVariant::Primary,
            size: ButtonSize::Sm,
            disabled: saving_value || (kind == EditKind::Amortization && balance.is_none()),
            aria_label: Some(if kind == EditKind::Amortization {"Confirm amortization"} else {"Save item"}.to_string()),
            onclick: save,
            if saving_value { "Saving…" } else { "Save" }
        }
    });

    let title = rsx! {
        MoneyTitle {
            verb: (if id.is_some() { "Edit" } else { "Add" }).to_string(),
            kind: title_kind(kind),
            on_change: move |next: MoneyTitleKind| {
                // Carry what is already typed: switching kind must not wipe the form.
                let mut record = record.clone();
                record.kind = edit_kind(next);
                record.name = name();
                record.amount = amount();
                record.currency = currency();
                record.notes = notes();
                record.frequency = frequency();
                record.monthly_payment = monthly();
                record.debt_type = debt_type();
                record.logo_url = logo();
                record.schedule_day = schedule_day();
                record.recurrence = recurrence();
                record.end_date = end_date().parse::<NaiveDate>().ok();
                if let Ok(written) = date().parse::<NaiveDate>() {
                    record.date = written;
                    record.has_date = true;
                }
                if let Ok(account) = Uuid::parse_str(&account()) {
                    record.account_id = account;
                }
                if let Ok(category) = Uuid::parse_str(&category()) {
                    record.category_id = category;
                }
                target.set(Some(record));
            },
        }
    };

    rsx! {
        Dialog {
            open: true,
            on_close: move |_| target.set(None),
            title: format!("{} {}", if id.is_some() { "Edit" } else { "Add" }, kind.label()),
            subtitle: subtitle,
            title_element: title,
            wide: true,
            footer: footer,
            div { class: "space-y-3 px-1 sm:px-2",
                if kind == EditKind::Amortization {
                    Field { label: "Debt", required: true,
                        SelectMenu {
                            value: selected_debt(),
                            options: debt_options.clone(),
                            placeholder: "Choose a debt".to_string(),
                            searchable: true,
                            class: "w-full",
                            on_change: move |value: String| selected_debt.set(value),
                        }
                    }
                    if debt_options.is_empty() {
                        p { class: "text-sm text-muted-foreground",
                            "No debt still owes something. Add a debt first."
                        }
                    }
                    if matches!(source, Some(PaymentSource::Debt(_))) {
                        p { class: "text-sm text-muted-foreground",
                            "This replaces the original debt and stops its schedule. Past payments stay in your spending history."
                        }
                    }
                    Field { label: "Amount", required: true,
                        Input {
                            value: amount(),
                            r#type: "text",
                            inputmode: "decimal",
                            placeholder: "0.00".to_string(),
                            on_input: move |value: String| amount.set(value),
                        }
                    }
                    if let Some(preview) = preview {
                        p { class: "amount-sensitive -mt-1 text-sm text-muted-foreground", {preview} }
                    }
                    Field { label: "Paid on", required: true,
                        DatePicker {
                            value: date(),
                            on_input: move |value: String| date.set(value),
                        }
                    }
                    Field { label: "Notes",
                        Textarea {
                            value: notes(),
                            placeholder: "Additional notes…".to_string(),
                            on_input: move |value: String| notes.set(value),
                        }
                    }
                } else {
                Field { label: "Name", required: true,
                    Input {
                        value: name(),
                        placeholder: name_placeholder.clone(),
                        on_input: move |value: String| name.set(value),
                    }
                }
                div { class: "grid gap-3 sm:grid-cols-2",
                    Field { label: "Amount", required: true,
                        Input {
                            value: amount(),
                            r#type: "text",
                            placeholder: "9.99".to_string(),
                            on_input: move |value: String| amount.set(value),
                        }
                    }
                    Field { label: "Currency", required: true,
                        SelectMenu {
                            value: currency(),
                            options: currency_options.clone(),
                            on_change: move |value: String| currency.set(value),
                            searchable: true,
                            class: "w-full",
                        }
                    }
                }

                if kind == EditKind::Debt {
                    Field { label: "Type",
                        SelectMenu {
                            value: debt_type(),
                            options: debt_type_options.clone(),
                            on_change: move |value: String| debt_type.set(value),
                            searchable: false,
                            class: "w-full",
                        }
                    }
                    if debt_type() == "automatic" {
                        div { class: "grid gap-3 sm:grid-cols-2",
                            Field { label: "Monthly payment", required: true,
                                Input {
                                    value: monthly(),
                                    r#type: "text",
                                    placeholder: "250".to_string(),
                                    on_input: move |value: String| monthly.set(value),
                                }
                            }
                            Field { label: "First payment",
                                DatePicker {
                                    value: date(),
                                    on_input: move |value: String| date.set(value),
                                }
                            }
                        }
                        BillingSchedule { recurrence: recurrence, first_payment: date }
                        p { class: "text-xs text-muted-foreground",
                            "This also creates a monthly subscription for the payment."
                        }
                    } else {
                        Field { label: "First payment",
                            DatePicker {
                                value: date(),
                                on_input: move |value: String| date.set(value),
                            }
                        }
                    }
                } else if kind == EditKind::OneOff {
                    Field { label: "Date", required: true,
                        DatePicker {
                            value: date(),
                            on_input: move |value: String| date.set(value),
                        }
                    }
                } else {
                    div { class: "grid gap-3 sm:grid-cols-2",
                        div { class: "space-y-2",
                            if date().trim().is_empty() {
                                Button {
                                    variant: ButtonVariant::Outline,
                                    size: ButtonSize::Sm,
                                    class: "w-full border-primary/30 bg-primary/5 text-primary".to_string(),
                                    onclick: move |_| date.set(chrono::Utc::now().date_naive().to_string()),
                                    "Add first payment"
                                }
                            } else {
                                Field { label: "First payment",
                                    DatePicker {
                                        value: date(),
                                        on_input: move |value: String| date.set(value),
                                    }
                                }
                            }
                        }
                        div { class: "space-y-2",
                            if end_date().trim().is_empty() {
                                Button {
                                    variant: ButtonVariant::Outline,
                                    size: ButtonSize::Sm,
                                    class: "w-full border-primary/30 bg-primary/5 text-primary".to_string(),
                                    onclick: move |_| end_date.set(chrono::Utc::now().date_naive().to_string()),
                                    "Add end date"
                                }
                            } else {
                                Field { label: "End date",
                                    DatePicker {
                                        value: end_date(),
                                        on_input: move |value: String| end_date.set(value),
                                    }
                                }
                            }
                        }
                    }
                    BillingSchedule { recurrence: recurrence, first_payment: date }
                }

                div { class: "grid gap-3 sm:grid-cols-2",
                    Field { label: "Account", required: true,
                        AccountCombobox {
                            selected_id: account(),
                            on_change: move |value: String| account.set(value),
                            error: None,
                        }
                    }
                    Field { label: "Category",
                        CategoryCombobox {
                            selected_id: category(),
                            on_change: move |value: String| category.set(value),
                            error: None,
                        }
                    }
                }

                if kind == EditKind::Subscription || kind == EditKind::Budget {
                    Field { label: "Logo",
                        LogoSearch {
                            selected_url: logo(),
                            default_query: name(),
                            on_select: move |url: String| logo.set(url),
                        }
                    }
                    Field { label: "Notes",
                        Textarea {
                            value: notes(),
                            placeholder: "Additional notes…".to_string(),
                            on_input: move |value: String| notes.set(value),
                        }
                    }
                } else {
                    Field { label: "Notes",
                        Textarea {
                            value: notes(),
                            placeholder: "Additional notes…".to_string(),
                            on_input: move |value: String| notes.set(value),
                        }
                    }
                    Field { label: "Logo",
                        LogoSearch {
                            selected_url: logo(),
                            default_query: name(),
                            on_select: move |url: String| logo.set(url),
                        }
                    }
                }

                }
                if !error().is_empty() {
                    p { class: "text-sm text-red-500", {error()} }
                }
            }
        }
    }
}
