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
use crate::components::select_menu::{SelectMenu, SelectOption};
use crate::components::textarea::Textarea;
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
}

impl EditKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Subscription => "Subscription",
            Self::Budget => "Budget",
            Self::OneOff => "One-off payment",
            Self::Debt => "Debt",
        }
    }
}

/// Everything the editor needs to open on an existing record.
#[derive(Debug, Clone, PartialEq)]
pub struct EditTarget {
    pub kind: EditKind,
    /// No id: the dialog is creating rather than editing.
    pub id: Option<Uuid>,
    pub name: String,
    pub amount: String,
    pub currency: String,
    pub date: NaiveDate,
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
    let mut show_end = use_signal(|| false);
    let mut show_first = use_signal(|| false);
    let mut recurrence = use_signal(crate::models::subscription::Recurrence::default);
    let mut saving = use_signal(|| false);
    let mut error = use_signal(String::new);

    // Opening on a record fills the form once.
    use_effect(move || {
        let Some(record) = target() else {
            return;
        };
        if CATEGORIES().categories.is_empty() {
            spawn(async move {
                if let Ok(data) = Storage::list_categories().await {
                    CATEGORIES.write().set_data(data);
                }
            });
        }
        if ACCOUNTS().accounts.is_empty() {
            spawn(async move {
                if let Ok(data) = Storage::list_accounts().await {
                    ACCOUNTS.write().set_data(data);
                }
            });
        }
        name.set(record.name.clone());
        amount.set(record.amount.clone());
        date.set(record.date.to_string());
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
        recurrence.set(record.recurrence.clone());
        show_end.set(record.end_date.is_some());
        show_first.set(record.kind != EditKind::OneOff);
        error.set(String::new());
    });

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
    let account_options = ACCOUNTS()
        .accounts
        .iter()
        .map(|account| SelectOption::new(account.id.to_string(), account.name.clone()))
        .collect::<Vec<_>>();
    let category_options = CATEGORIES()
        .categories
        .iter()
        .map(|category| SelectOption::new(category.id.to_string(), category.name.clone()))
        .collect::<Vec<_>>();

    let save = move |_| {
        let Ok(value) = amount().trim().parse::<Decimal>() else {
            error.set("Write an amount".to_string());
            return;
        };
        let Ok(day) = date().parse::<NaiveDate>() else {
            error.set("Write a date".to_string());
            return;
        };
        let account_id = Uuid::parse_str(&account()).ok();
        let category_id = Uuid::parse_str(&category()).ok();
        let end = end_date().parse::<NaiveDate>().ok();
        let kind = kind;
        let id = id;
        let name = name();
        let currency = currency();
        let notes = notes();
        let frequency = frequency();
        let monthly_value = monthly().trim().parse::<Decimal>().ok();
        let logo_value = logo();
        let day_of_month = schedule_day().trim().parse::<i16>().ok();
        saving.set(true);

        spawn(async move {
            let saved = match (kind, id) {
                (EditKind::Subscription | EditKind::Budget, None) => {
                    let request = crate::models::subscription::CreateSubscriptionRequest {
                        kind: if kind == EditKind::Budget {
                            "budget".to_string()
                        } else {
                            "subscription".to_string()
                        },
                        name: name.clone(),
                        amount: value,
                        currency: currency.clone(),
                        frequency: if frequency.is_empty() {
                            "monthly".to_string()
                        } else {
                            frequency.clone()
                        },
                        schedule_day: day_of_month,
                        schedule_month: None,
                        is_active: Some(true),
                        recurrence: Some(recurrence()),
                        start_date: day,
                        first_payment: None,
                        end_date: end,
                        account_id: account_id.unwrap_or(Uuid::nil()),
                        category_id,
                        notes: Some(notes.clone()),
                        logo_url: Some(logo_value.clone()),
                    };
                    Storage::create_subscription(&request).await.map(|_| ())
                }
                (EditKind::OneOff, None) => {
                    let request = crate::models::transaction::CreateTransactionRequest {
                        name: name.clone(),
                        amount: value,
                        currency: currency.clone(),
                        date: day,
                        account_id: account_id.unwrap_or(Uuid::nil()),
                        category_id,
                        notes: Some(notes.clone()),
                        logo_url: Some(logo_value.clone()),
                    };
                    Storage::create_transaction(&request).await.map(|_| ())
                }
                (EditKind::Debt, None) => {
                    let request = crate::models::debt::CreateDebtRequest {
                        name: name.clone(),
                        total_amount: value,
                        currency: currency.clone(),
                        account_id: account_id.unwrap_or(Uuid::nil()),
                        category_id,
                        debt_type: "manual".to_string(),
                        monthly_payment: monthly_value,
                        payment_days: Vec::new(),
                        first_payment: None,
                        clear_first_payment: true,
                        start_date: Some(day),
                        notes: Some(notes.clone()),
                        logo_url: Some(logo_value.clone()),
                    };
                    Storage::create_debt(&request).await.map(|_| ())
                }
                (EditKind::Subscription | EditKind::Budget, _) => {
                    let request = crate::models::subscription::UpdateSubscriptionRequest {
                        account_id,
                        category_id,
                        name: Some(name),
                        amount: Some(value),
                        currency: Some(currency),
                        frequency: Some(if frequency.is_empty() {
                            "monthly".to_string()
                        } else {
                            frequency
                        }),
                        start_date: Some(day),
                        recurrence: Some(recurrence()),
                        schedule_day: day_of_month,
                        end_date: end,
                        clear_end_date: end.is_none(),
                        notes: Some(notes),
                        logo_url: Some(logo_value.clone()),
                        ..Default::default()
                    };
                    Storage::update_subscription(&id.unwrap_or_default(), &request)
                        .await
                        .map(|_| ())
                }
                (EditKind::OneOff, id) => {
                    let request = crate::models::transaction::UpdateTransactionRequest {
                        name: Some(name),
                        amount: Some(value),
                        currency: Some(currency),
                        date: Some(day),
                        account_id,
                        category_id,
                        notes: Some(notes),
                        ..Default::default()
                    };
                    Storage::update_transaction(&id.unwrap_or_default(), &request)
                        .await
                        .map(|_| ())
                }
                (EditKind::Debt, id) => {
                    let request = crate::models::debt::UpdateDebtRequest {
                        name: Some(name),
                        total_amount: Some(value),
                        currency: Some(currency),
                        account_id,
                        category_id,
                        monthly_payment: monthly_value,
                        notes: Some(notes),
                        logo_url: Some(logo_value.clone()),
                        ..Default::default()
                    };
                    Storage::update_debt(&id.unwrap_or_default(), &request)
                        .await
                        .map(|_| ())
                }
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
        div { class: "flex justify-end gap-2",
            Button {
                variant: ButtonVariant::Outline,
                size: ButtonSize::Sm,
                onclick: move |_| target.set(None),
                "Cancel"
            }
            Button {
                variant: ButtonVariant::Primary,
                size: ButtonSize::Sm,
                disabled: saving_value,
                onclick: save,
                if saving_value { "Saving…" } else { "Save" }
            }
        }
    });

    let title = rsx! {
        div { class: "flex flex-wrap items-center gap-2",
            span { class: "text-lg font-semibold text-foreground",
                {if id.is_some() { "Edit" } else { "Add" }}
            }
            SelectMenu {
                value: kind.label().to_string(),
                options: [
                    EditKind::Subscription,
                    EditKind::Budget,
                    EditKind::OneOff,
                    EditKind::Debt,
                ]
                .iter()
                .map(|option| SelectOption::new(option.label(), option.label()))
                .collect::<Vec<_>>(),
                on_change: move |label: String| {
                    let next = match label.as_str() {
                        "Budget" => EditKind::Budget,
                        "One-off payment" => EditKind::OneOff,
                        "Debt" => EditKind::Debt,
                        _ => EditKind::Subscription,
                    };
                    let mut record = record.clone();
                    record.kind = next;
                    target.set(Some(record));
                },
                searchable: false,
                class: "w-44",
            }
        }
    };

    rsx! {
        Dialog {
            open: true,
            on_close: move |_| target.set(None),
            title: if id.is_some() {
                format!("Edit {}", kind.label())
            } else {
                format!("Add {}", kind.label())
            },
            title_element: title,
            footer: footer,
            div { class: "space-y-4",
                Field { label: "Name", required: true,
                    Input {
                        value: name(),
                        on_input: move |value: String| name.set(value),
                    }
                }
                div { class: "grid gap-3 sm:grid-cols-2",
                    Field { label: "Amount", required: true,
                        Input {
                            value: amount(),
                            r#type: "text",
                            on_input: move |value: String| amount.set(value),
                        }
                    }
                    Field { label: "Currency",
                        SelectMenu {
                            value: currency(),
                            options: currency_options.clone(),
                            on_change: move |value: String| currency.set(value),
                            searchable: true,
                            class: "w-full",
                        }
                    }
                }
                if kind == EditKind::Subscription || kind == EditKind::Budget {
                }
                if kind == EditKind::OneOff || kind == EditKind::Debt {
                    Field { label: if kind == EditKind::OneOff { "Date" } else { "Start date" },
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
                }
                if kind == EditKind::Subscription || kind == EditKind::Budget {
                    Field { label: "Billing schedule",
                        BillingSchedule { recurrence: recurrence }
                    }
                }
                if kind == EditKind::Debt {
                    Field { label: "Monthly payment",
                        Input {
                            value: monthly(),
                            r#type: "text",
                            on_input: move |value: String| monthly.set(value),
                        }
                    }
                }
                div { class: "grid gap-3 sm:grid-cols-2",
                    Field { label: "Account",
                        SelectMenu {
                            value: account(),
                            options: account_options.clone(),
                            on_change: move |value: String| account.set(value),
                            searchable: true,
                            class: "w-full",
                            create_label: Some("Create account".to_string()),
                            on_create: Some(EventHandler::new(move |name: String| {
                                spawn(async move {
                                    let request = crate::models::account::CreateAccountRequest {
                                        name,
                                        icon: Some("Wallet".to_string()),
                                        color: Some("#6b7280".to_string()),
                                    };
                                    if let Ok(created) = Storage::create_account(&request).await {
                                        if let Ok(data) = Storage::list_accounts().await {
                                            ACCOUNTS.write().set_data(data);
                                        }
                                        account.set(created.id.to_string());
                                    }
                                });
                            })),
                        }
                    }
                    Field { label: "Category",
                        SelectMenu {
                            value: category(),
                            options: category_options.clone(),
                            on_change: move |value: String| category.set(value),
                            searchable: true,
                            class: "w-full",
                            create_label: Some("Create category".to_string()),
                            on_create: Some(EventHandler::new(move |name: String| {
                                spawn(async move {
                                    let request = crate::models::category::CreateCategoryRequest {
                                        name,
                                        icon: Some("Tag".to_string()),
                                        color: Some("#6b7280".to_string()),
                                    };
                                    if let Ok(created) = Storage::create_category(&request).await {
                                        if let Ok(data) = Storage::list_categories().await {
                                            CATEGORIES.write().set_data(data);
                                        }
                                        category.set(created.id.to_string());
                                    }
                                });
                            })),
                        }
                    }
                }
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
                        on_input: move |value: String| notes.set(value),
                    }
                }
                if !error().is_empty() {
                    p { class: "text-sm text-red-500", {error()} }
                }
            }
        }
    }
}
