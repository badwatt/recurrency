//! Unified money page: subscriptions, budgets, one-off payments and debts.

use crate::components::icons::Lucide;
use nsh_base::{button, theme};
use nsh_core::prelude::*;
use rust_decimal::Decimal;
use uuid::Uuid;

use crate::api;
use crate::auth::AuthSession;
use crate::components::card::card;
use crate::components::confirm::{ConfirmProps, confirm_row};
use crate::components::converted_amount::converted_amount;
use crate::components::empty_state::empty_state;
use crate::components::entity_icon::entity_icon_colored;
use crate::components::logo_wash::logo_wash;
use crate::components::page_header::page_header;
use crate::components::sort_menu::{SortOption, sort_menu};
use crate::format::{format_currency, format_date};
use crate::ui;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Subscription,
    Budget,
    Transaction,
    Debt,
}

impl Kind {
    fn label(self) -> &'static str {
        match self {
            Self::Subscription => "Subscription",
            Self::Budget => "Budget",
            Self::Transaction => "One-off payment",
            Self::Debt => "Debt",
        }
    }
}

thread_local! {
    static MONEY_EDIT: std::cell::RefCell<Option<std::rc::Rc<dyn Fn(Kind, Uuid)>>> =
        const { std::cell::RefCell::new(None) };
    static MONEY_DELETE: std::cell::RefCell<Option<std::rc::Rc<dyn Fn(Kind, Uuid)>>> =
        const { std::cell::RefCell::new(None) };
    static MONEY_DUPLICATE: std::cell::RefCell<Option<std::rc::Rc<dyn Fn(Kind, Uuid)>>> =
        const { std::cell::RefCell::new(None) };
    static MONEY_NOTES: std::cell::RefCell<Option<std::rc::Rc<dyn Fn(Kind, Uuid)>>> =
        const { std::cell::RefCell::new(None) };
    static MONEY_PAY: std::cell::RefCell<Option<std::rc::Rc<dyn Fn(Kind, Uuid)>>> =
        const { std::cell::RefCell::new(None) };
    static MONEY_HISTORY: std::cell::RefCell<Option<std::rc::Rc<dyn Fn(Kind, Uuid)>>> =
        const { std::cell::RefCell::new(None) };
    static MONEY_SELECTED: std::cell::RefCell<Option<Signal<Vec<(Kind, Uuid)>>>> =
        const { std::cell::RefCell::new(None) };
    static MONEY_BULK: std::cell::RefCell<Option<Signal<bool>>> = const { std::cell::RefCell::new(None) };
}

fn set_money_actions(
    edit: std::rc::Rc<dyn Fn(Kind, Uuid)>,
    delete: std::rc::Rc<dyn Fn(Kind, Uuid)>,
    duplicate: std::rc::Rc<dyn Fn(Kind, Uuid)>,
    notes: std::rc::Rc<dyn Fn(Kind, Uuid)>,
    pay: std::rc::Rc<dyn Fn(Kind, Uuid)>,
    history: std::rc::Rc<dyn Fn(Kind, Uuid)>,
    selected: Signal<Vec<(Kind, Uuid)>>,
    bulk: Signal<bool>,
) {
    MONEY_EDIT.with(|slot| *slot.borrow_mut() = Some(edit));
    MONEY_DELETE.with(|slot| *slot.borrow_mut() = Some(delete));
    MONEY_DUPLICATE.with(|slot| *slot.borrow_mut() = Some(duplicate));
    MONEY_NOTES.with(|slot| *slot.borrow_mut() = Some(notes));
    MONEY_PAY.with(|slot| *slot.borrow_mut() = Some(pay));
    MONEY_HISTORY.with(|slot| *slot.borrow_mut() = Some(history));
    MONEY_SELECTED.with(|slot| *slot.borrow_mut() = Some(selected));
    MONEY_BULK.with(|slot| *slot.borrow_mut() = Some(bulk));
}

/// The button beside Pay: what a debt has already paid.
fn money_history(kind: Kind, id: Uuid) {
    if money_bulk_active() {
        money_toggle(kind, id);
        return;
    }
    MONEY_HISTORY.with(|slot| {
        if let Some(action) = slot.borrow().as_ref() {
            action(kind, id);
        }
    });
}

fn money_notes(kind: Kind, id: Uuid) {
    if money_bulk_active() {
        money_toggle(kind, id);
        return;
    }
    MONEY_NOTES.with(|slot| {
        if let Some(action) = slot.borrow().as_ref() {
            action(kind, id);
        }
    });
}

fn money_pay(kind: Kind, id: Uuid) {
    if money_bulk_active() {
        money_toggle(kind, id);
        return;
    }
    MONEY_PAY.with(|slot| {
        if let Some(action) = slot.borrow().as_ref() {
            action(kind, id);
        }
    });
}

fn money_bulk_active() -> bool {
    MONEY_BULK.with(|slot| slot.borrow().as_ref().is_some_and(|bulk| bulk.get()))
}

fn money_is_selected(kind: Kind, id: Uuid) -> bool {
    MONEY_SELECTED.with(|slot| {
        slot.borrow()
            .as_ref()
            .is_some_and(|selected| selected.get().contains(&(kind, id)))
    })
}

fn money_toggle(kind: Kind, id: Uuid) {
    MONEY_SELECTED.with(|slot| {
        if let Some(selected) = *slot.borrow() {
            let mut values = selected.get();
            if let Some(position) = values.iter().position(|value| *value == (kind, id)) {
                values.remove(position);
            } else {
                values.push((kind, id));
            }
            selected.set(values);
        }
    });
}

fn money_edit(kind: Kind, id: Uuid) {
    if money_bulk_active() {
        money_toggle(kind, id);
        return;
    }
    MONEY_EDIT.with(|slot| {
        if let Some(action) = slot.borrow().as_ref() {
            action(kind, id);
        }
    });
}

fn money_duplicate(kind: Kind, id: Uuid) {
    if money_bulk_active() {
        money_toggle(kind, id);
        return;
    }
    MONEY_DUPLICATE.with(|slot| {
        if let Some(action) = slot.borrow().as_ref() {
            action(kind, id);
        }
    });
}

fn money_delete(kind: Kind, id: Uuid) {
    if money_bulk_active() {
        money_toggle(kind, id);
        return;
    }
    MONEY_DELETE.with(|slot| {
        if let Some(action) = slot.borrow().as_ref() {
            action(kind, id);
        }
    });
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Filter {
    All,
    Subscription,
    Budget,
    Transaction,
    Debt,
}

impl Filter {
    fn accepts(self, kind: Kind) -> bool {
        match self {
            Self::All => true,
            Self::Subscription => kind == Kind::Subscription,
            Self::Budget => kind == Kind::Budget,
            Self::Transaction => kind == Kind::Transaction,
            Self::Debt => kind == Kind::Debt,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Subscription => "Subscriptions",
            Self::Budget => "Budgets",
            Self::Transaction => "One-off",
            Self::Debt => "Debts",
        }
    }
}

/// How the money list is ordered: a field id from the sort menu and whether
/// it goes from high to low.
#[derive(Clone, PartialEq)]
struct Sort {
    field: String,
    descending: bool,
}

/// An account or a category as a card shows it: its name, the colour and the
/// icon it was given in Settings.
#[derive(Clone, PartialEq, Default)]
struct Tagged {
    name: String,
    color: Option<String>,
    icon: Option<String>,
}

#[derive(Clone, PartialEq)]
struct Item {
    id: Uuid,
    kind: Kind,
    name: String,
    amount: Decimal,
    currency: String,
    logo: Option<String>,
    account: Tagged,
    category: Tagged,
    detail: String,
    progress: Option<f32>,
    /// The item's note, shown on hover over its notes button.
    notes: Option<String>,
    /// The date the row shows: next billing, the payment's own date or the
    /// next debt instalment. Sorting by date uses it.
    date: Option<chrono::NaiveDate>,
    /// Whether it still counts: cancelled, finished by its end date or a
    /// one-off payment from another month go to the inactive list.
    active: bool,
    updated: i64,
}

pub fn money(auth: AuthSession, modal: ui::ModalHost, compact: Signal<bool>) -> AnyElement {
    let server = crate::auth::stored_server();
    let token = auth.token.clone();
    let currency = if auth.user.currency.is_empty() {
        "EUR".to_string()
    } else {
        auth.user.currency.clone()
    };
    let server_signal = signal(server.clone());
    let token_signal = signal(token.clone());
    let subscriptions =
        api::subscriptions_resource(server.clone(), token.clone(), currency.clone());
    let transactions = api::transactions_resource(server.clone(), token.clone(), currency.clone());
    let debts = api::debts_resource(server.clone(), token.clone(), currency.clone());
    let filter = signal(Filter::All);
    // The top bar's field owns it, so `/` and Ctrl+K work from any screen.
    let search = crate::ui::money_search();
    let list_view = signal(crate::view_state::money_list());
    effect(move || crate::view_state::save_money_list(list_view.get()));
    let sort_field = signal(crate::view_state::money_sort_field());
    let sort_desc = signal(crate::view_state::money_sort_descending());
    // What is still running, or what has stopped — never both.
    let inactive_only = signal(false);
    effect(move || {
        crate::view_state::save_money_sort(sort_field.get(), sort_desc.get());
    });
    // Shell-owned: a rebuild of the page cannot leave the bar stuck.
    let bulk = crate::ui::bulk_signal();
    let selected = signal(Vec::<(Kind, Uuid)>::new());
    let loading = move || {
        (subscriptions.loading() && subscriptions.get().is_none())
            || (transactions.loading() && transactions.get().is_none())
            || (debts.loading() && debts.get().is_none())
    };
    let error = move || {
        subscriptions
            .error()
            .or_else(|| transactions.error())
            .or_else(|| debts.error())
    };
    let order = move || Sort {
        field: sort_field.get(),
        descending: sort_desc.get(),
    };
    let items = move || {
        build_items(
            subscriptions,
            transactions,
            debts,
            search.get(),
            filter.get(),
            order(),
            inactive_only.get(),
        )
    };
    let open_add = {
        let auth = auth.clone();
        move || open_money_add(auth.clone(), modal)
    };
    // Created by the shell's effect: a form made straight from here would
    // build its state in a scope that closes with the button.
    let open_filtered = move || match filter.get() {
        Filter::Budget => crate::ui::request_create(crate::ui::Create::Budget),
        Filter::Transaction => crate::ui::request_create(crate::ui::Create::Transaction),
        Filter::Debt => crate::ui::request_create(crate::ui::Create::Debt),
        Filter::All | Filter::Subscription => {
            crate::ui::request_create(crate::ui::Create::Subscription)
        }
    };
    let edit_action = {
        let edit_currency = currency.clone();
        move |kind: Kind, id: Uuid| match kind {
            Kind::Subscription | Kind::Budget => {
                if let Some(subscription) = subscriptions
                    .get()
                    .unwrap_or_default()
                    .subscriptions
                    .into_iter()
                    .find(|item| item.id == id)
                {
                    crate::subscriptions::open_edit_dialog(
                        subscriptions,
                        subscription,
                        server_signal,
                        token_signal,
                        modal,
                    );
                }
            }
            Kind::Transaction => {
                if let Some(transaction) = transactions
                    .get()
                    .unwrap_or_default()
                    .transactions
                    .into_iter()
                    .find(|item| item.id == id)
                {
                    crate::transactions::open_edit_dialog(
                        transactions,
                        transaction,
                        server_signal,
                        token_signal,
                        edit_currency.clone(),
                        modal,
                    );
                }
            }
            Kind::Debt => {
                if let Some(debt) = debts
                    .get()
                    .unwrap_or_default()
                    .debts
                    .into_iter()
                    .find(|item| item.id == id)
                {
                    crate::debts::open_edit_dialog(
                        debts,
                        debt,
                        server_signal,
                        token_signal,
                        edit_currency.clone(),
                        modal,
                    );
                }
            }
        }
    };
    let edit_action: std::rc::Rc<dyn Fn(Kind, Uuid)> = std::rc::Rc::new(edit_action);
    let duplicate_item = {
        let server = server.clone();
        let token = token.clone();
        let duplicate_currency = currency.clone();
        move |kind: Kind, id: Uuid| {
            let server = server.clone();
            let token = token.clone();
            let currency = duplicate_currency.clone();
            let subscriptions = subscriptions;
            let transactions = transactions;
            let debts = debts;
            spawn(async move {
                let result = match kind {
                    Kind::Subscription | Kind::Budget => {
                        let Some(item) = subscriptions
                            .get()
                            .unwrap_or_default()
                            .subscriptions
                            .into_iter()
                            .find(|item| item.id == id)
                        else {
                            return;
                        };
                        let frequency = match item.recurrence.unit.as_str() {
                            "day" => "daily",
                            "week" => "weekly",
                            "year" => "yearly",
                            _ => "monthly",
                        };
                        api::create_subscription(
                            server,
                            token,
                            &crate::subscriptions::CreateSubscriptionRequest {
                                name: format!("{} (copy)", item.name),
                                amount: item.amount,
                                currency: item.currency,
                                frequency: frequency.to_string(),
                                start_date: item.start_date,
                                kind: item.kind,
                                first_payment: item.next_billing_date,
                                end_date: item.end_date,
                                clear_first_payment: false,
                                clear_end_date: false,
                                account_id: item.account_id,
                                category_id: Some(item.category_id),
                                recurrence: item.recurrence,
                                is_active: item.is_active,
                                notes: item.notes,
                                logo_url: item.logo_url,
                                clear_logo: false,
                            },
                        )
                        .await
                        .map(|_| ())
                    }
                    Kind::Transaction => {
                        let Some(item) = transactions
                            .get()
                            .unwrap_or_default()
                            .transactions
                            .into_iter()
                            .find(|item| item.id == id)
                        else {
                            return;
                        };
                        api::create_transaction(
                            server,
                            token,
                            &crate::transactions::CreateTransactionRequest {
                                name: format!("{} (copy)", item.name),
                                amount: item.amount,
                                currency: item.currency,
                                date: item.date,
                                account_id: item.account_id,
                                category_id: Some(item.category_id),
                                notes: item.notes,
                                logo_url: item.logo_url,
                            },
                        )
                        .await
                        .map(|_| ())
                    }
                    Kind::Debt => {
                        let Some(item) = debts
                            .get()
                            .unwrap_or_default()
                            .debts
                            .into_iter()
                            .find(|item| item.id == id)
                        else {
                            return;
                        };
                        api::create_debt(
                            server,
                            token,
                            &crate::debts::CreateDebtRequest {
                                name: format!("{} (copy)", item.name),
                                total_amount: item.total_amount,
                                currency: item.currency,
                                account_id: item.account_id,
                                category_id: Some(item.category_id),
                                debt_type: item.debt_type,
                                monthly_payment: item.monthly_payment,
                                payment_days: item.payment_days,
                                recurrence: Some(item.recurrence),
                                first_payment: item.next_payment_date,
                                clear_first_payment: false,
                                start_date: Some(item.start_date),
                                notes: item.notes,
                                logo_url: item.logo_url,
                                clear_logo: false,
                            },
                        )
                        .await
                        .map(|_| ())
                    }
                };
                match result {
                    Ok(()) => {
                        crate::components::toast::success("Duplicated.");
                        subscriptions.refetch();
                        transactions.refetch();
                        debts.refetch();
                        ui::bump_data();
                    }
                    Err(message) => crate::components::toast::error(message),
                }
                let _ = currency;
            });
        }
    };
    let duplicate_item: std::rc::Rc<dyn Fn(Kind, Uuid)> = std::rc::Rc::new(duplicate_item);

    let delete_item = {
        let server = server.clone();
        let token = token.clone();
        let delete_currency = currency.clone();
        move |kind: Kind, id: Uuid| {
            let server = server.clone();
            let token = token.clone();
            // What is about to go, shown in the dialog so it can be checked.
            let doomed = items()
                .into_iter()
                .find(|entry| entry.kind == kind && entry.id == id);
            let base_rates = subscriptions
                .get()
                .map(|data| data.rates)
                .or_else(|| transactions.get().map(|data| data.rates))
                .or_else(|| debts.get().map(|data| data.rates))
                .unwrap_or_default();
            let rates = stored(base_rates);
            let shown_currency = stored(delete_currency.clone());
            modal.open(move || {
                let close = move || modal.close();
                let server = server.clone();
                let token = token.clone();
                let doomed = doomed.clone();
                let rates = rates;
                let shown_currency = shown_currency;
                crate::components::dialog::dialog(
                    crate::components::dialog::DialogProps::new(
                        "Delete this item?",
                        "This cannot be undone.",
                        close,
                    )
                    .width(420.0)
                    .body(
                        view()
                            .w_full()
                            .p(px(20.0))
                            .child(doomed.as_ref().map_or_else(
                                || view().h(px(0.0)).into_element(),
                                |entry| {
                                    delete_summary(
                                        entry,
                                        &shown_currency.with(|value| value.clone()),
                                        &rates.with(|value| value.clone()),
                                    )
                                },
                            ))
                            .into_element(),
                    )
                    .footer(crate::ui::dialog_actions(
                        crate::ui::DialogAction::destructive("Delete", move || {
                            let server = server.clone();
                            let token = token.clone();
                            spawn(async move {
                                let result = match kind {
                                    Kind::Subscription | Kind::Budget => {
                                        api::delete_subscription(server, token, id).await
                                    }
                                    Kind::Transaction => {
                                        api::delete_transaction(server, token, id).await
                                    }
                                    Kind::Debt => api::delete_debt(server, token, id).await,
                                };
                                match result {
                                    Ok(()) => {
                                        crate::components::toast::success("Deleted.");
                                        subscriptions.refetch();
                                        transactions.refetch();
                                        debts.refetch();
                                        ui::bump_data();
                                    }
                                    Err(message) => crate::components::toast::error(message),
                                }
                                modal.close();
                            });
                        }),
                        crate::ui::DialogAction::new("Cancel", false, move || modal.close()),
                    )),
                )
                .into_element()
            });
        }
    };
    let delete_item: std::rc::Rc<dyn Fn(Kind, Uuid)> = std::rc::Rc::new(delete_item);
    let notes_item = {
        let server = server.clone();
        let token = token.clone();
        move |kind: Kind, id: Uuid| {
            let current = match kind {
                Kind::Subscription | Kind::Budget => subscriptions
                    .get()
                    .unwrap_or_default()
                    .subscriptions
                    .into_iter()
                    .find(|item| item.id == id)
                    .and_then(|item| item.notes)
                    .unwrap_or_default(),
                Kind::Transaction => transactions
                    .get()
                    .unwrap_or_default()
                    .transactions
                    .into_iter()
                    .find(|item| item.id == id)
                    .and_then(|item| item.notes)
                    .unwrap_or_default(),
                Kind::Debt => debts
                    .get()
                    .unwrap_or_default()
                    .debts
                    .into_iter()
                    .find(|item| item.id == id)
                    .and_then(|item| item.notes)
                    .unwrap_or_default(),
            };
            let value = signal(current);
            let server = server.clone();
            let token = token.clone();
            modal.open(move || {
                let save_value = value;
                let save_kind = kind;
                let save_id = id;
                let save_server = server.clone();
                let save_token = token.clone();
                crate::components::dialog::dialog(
                    crate::components::dialog::DialogProps::new(
                        "Notes",
                        "Keep context for this item.",
                        move || modal.close(),
                    )
                    .width(460.0)
                    .body(
                        view()
                            .w_full()
                            .p(px(20.0))
                            .child(crate::components::textarea::text_area(value, "Add notes…"))
                            .into_element(),
                    )
                    .footer(crate::ui::dialog_actions(
                        crate::ui::DialogAction::new("Save", true, move || {
                            let notes = save_value.get();
                            let server = save_server.clone();
                            let token = save_token.clone();
                            spawn(async move {
                                let body = if notes.trim().is_empty() {
                                    serde_json::json!({ "notes": null })
                                } else {
                                    serde_json::json!({ "notes": notes })
                                };
                                let result = match save_kind {
                                    Kind::Subscription | Kind::Budget => {
                                        api::update_subscription(server, token, save_id, &body)
                                            .await
                                            .map(|_| ())
                                    }
                                    Kind::Transaction => {
                                        api::update_transaction(server, token, save_id, &body)
                                            .await
                                            .map(|_| ())
                                    }
                                    Kind::Debt => api::update_debt(server, token, save_id, &body)
                                        .await
                                        .map(|_| ()),
                                };
                                match result {
                                    Ok(()) => {
                                        crate::components::toast::success("Notes saved.");
                                        subscriptions.refetch();
                                        transactions.refetch();
                                        debts.refetch();
                                        ui::bump_data();
                                    }
                                    Err(message) => crate::components::toast::error(message),
                                }
                                modal.close();
                            });
                        }),
                        crate::ui::DialogAction::new("Cancel", false, move || modal.close()),
                    )),
                )
                .into_element()
            });
        }
    };
    let notes_item: std::rc::Rc<dyn Fn(Kind, Uuid)> = std::rc::Rc::new(notes_item);
    let pay_item = {
        let server = server.clone();
        let token = token.clone();
        move |kind: Kind, id: Uuid| {
            if kind != Kind::Debt {
                return;
            }
            let Some(debt) = debts
                .get()
                .unwrap_or_default()
                .debts
                .into_iter()
                .find(|item| item.id == id)
            else {
                return;
            };
            let amount = signal(
                debt.monthly_payment
                    .unwrap_or(debt.remaining_amount)
                    .to_string(),
            );
            let paid_on = signal(chrono::Local::now().date_naive().to_string());
            let note = signal(String::new());
            let error = signal(String::new());
            let server = server.clone();
            let token = token.clone();
            modal.open(move || {
                let save_server = server.clone();
                let save_token = token.clone();
                crate::components::dialog::dialog(
                    crate::components::dialog::DialogProps::new(
                        "Record payment",
                        "Reduce the remaining balance of this debt.",
                        move || modal.close(),
                    )
                    .width(460.0)
                    .body(
                        view()
                            .w_full()
                            .p(px(20.0))
                            .gap(px(12.0))
                            .child(ui::numeric_field("Amount", amount, "250"))
                            .child(ui::date_field("Paid on", paid_on))
                            .child(ui::field("Note", note, "Optional"))
                            .child(
                                text(move || error.get())
                                    .text_size(px(11.0))
                                    .text_color(move || theme().destructive),
                            )
                            .into_element(),
                    )
                    .footer(crate::ui::dialog_actions(
                        crate::ui::DialogAction::new("Pay", true, move || {
                            let Ok(value) = amount.get().trim().parse::<Decimal>() else {
                                error.set("Enter a valid amount.".to_string());
                                return;
                            };
                            let Ok(date) =
                                chrono::NaiveDate::parse_from_str(paid_on.get().trim(), "%Y-%m-%d")
                            else {
                                error.set("Enter a valid date.".to_string());
                                return;
                            };
                            let note_value = (!note.get().trim().is_empty()).then(|| note.get());
                            let server = save_server.clone();
                            let token = save_token.clone();
                            spawn(async move {
                                match api::record_debt_payment(
                                    server,
                                    token,
                                    id,
                                    &crate::debts::RecordDebtPaymentRequest {
                                        amount: value,
                                        paid_on: date,
                                        note: note_value,
                                    },
                                )
                                .await
                                {
                                    Ok(_) => {
                                        crate::components::toast::success("Payment recorded.");
                                        debts.refetch();
                                        ui::bump_data();
                                    }
                                    Err(message) => crate::components::toast::error(message),
                                }
                                modal.close();
                            });
                        }),
                        crate::ui::DialogAction::new("Cancel", false, move || modal.close()),
                    )),
                )
                .into_element()
            });
        }
    };
    let pay_item: std::rc::Rc<dyn Fn(Kind, Uuid)> = std::rc::Rc::new(pay_item);
    // The history of a debt, in a card: what it has already paid.
    let currency_for_history = currency.clone();
    let history_item = {
        let server = server.clone();
        let token = token.clone();
        move |kind: Kind, id: Uuid| {
            if kind != Kind::Debt {
                return;
            }
            let server = server.clone();
            let token = token.clone();
            let currency = currency_for_history.clone();
            let rows = signal(Vec::<crate::models::DebtPayment>::new());
            let loading = signal(true);
            let pending = signal(None::<Uuid>);
            let loader_server = server.clone();
            let loader_token = token.clone();
            let fetch_server = loader_server.clone();
            let fetch_token = loader_token.clone();
            modal.open(move || {
                let close = move || modal.close();
                // The panel is drawn many times; each row takes its own copy.
                let panel_server = loader_server.clone();
                let panel_token = loader_token.clone();
                let body = view()
                    .w_full()
                    .flex_col()
                    .gap(px(4.0))
                    .p(px(16.0))
                    .child(
                        when(
                            move || loading.get(),
                            || {
                                text("Loading payments…")
                                    .text_size(px(13.0))
                                    .text_color(move || theme().muted_foreground)
                                    .into_element()
                            },
                        )
                        .otherwise(|| view().h(px(0.0)).into_element()),
                    )
                    .child(
                        when(
                            move || !loading.get() && rows.get().is_empty(),
                            || {
                                text("No payments recorded.")
                                    .text_size(px(13.0))
                                    .text_color(move || theme().muted_foreground)
                                    .into_element()
                            },
                        )
                        .otherwise(|| view().h(px(0.0)).into_element()),
                    )
                    .child(each(
                        move || rows.get(),
                        |payment: &crate::models::DebtPayment| payment.id,
                        {
                            let currency = currency.clone();
                            move |payment: ReadSignal<crate::models::DebtPayment>, _| {
                                let payment = payment.get();
                                let payment_id = payment.id;
                                let amount = format_currency(payment.amount, &currency);
                                let row_server = panel_server.clone();
                                let row_token = panel_token.clone();
                                when(
                                    move || pending.get() == Some(payment_id),
                                    move || {
                                        let debt_id = id;
                                        let loader_server = row_server.clone();
                                        let loader_token = row_token.clone();
                                        confirm_row(ConfirmProps::new(
                                            "Delete this payment? The debt will owe it again.",
                                            "Delete",
                                            move || {
                                                let server = loader_server.clone();
                                                let token = loader_token.clone();
                                                pending.set(None);
                                                loading.set(true);
                                                // Outlives this row: the list is
                                                // rebuilt when it answers.
                                                crate::ui::run_in_shell(move || {
                                                    spawn(async move {
                                                        match api::delete_debt_payment(
                                                            server.clone(),
                                                            token.clone(),
                                                            debt_id,
                                                            payment_id,
                                                        )
                                                        .await
                                                        {
                                                            Ok(()) => {
                                                                crate::ui::bump_data();
                                                                match api::load_debt_payments(
                                                                    server, token, debt_id,
                                                                )
                                                                .await
                                                                {
                                                                    Ok(list) => rows.set(list),
                                                                    Err(message) => {
                                                                        crate::components::toast::error(
                                                                            message,
                                                                        )
                                                                    }
                                                                }
                                                            }
                                                            Err(message) => {
                                                                crate::components::toast::error(
                                                                    message,
                                                                )
                                                            }
                                                        }
                                                        loading.set(false);
                                                    });
                                                });
                                            },
                                            move || pending.set(None),
                                        ))
                                        .into_element()
                                    },
                                )
                                .otherwise(move || {
                                    view()
                                        .w_full()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .gap(px(8.0))
                                        .py(px(8.0))
                                        .border_b(px(1.0))
                                        .border_color(move || theme().border)
                                        .child(
                                            view()
                                                .flex_col()
                                                .child(
                                                    text(format_date(payment.paid_on))
                                                        .text_size(px(13.0))
                                                        .text_color(move || theme().foreground),
                                                )
                                                .child(
                                                    text(payment.note.clone().unwrap_or_default())
                                                        .text_size(px(11.0))
                                                        .text_color(move || theme().muted_foreground),
                                                ),
                                        )
                                        .child(
                                            view()
                                                .flex_row()
                                                .items_center()
                                                .gap(px(10.0))
                                                .child(
                                                    text(amount.clone())
                                                        .text_size(px(13.0))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(move || theme().foreground),
                                                )
                                                .child(crate::ui::mini_icon_button(
                                                    crate::components::icons::Lucide::Trash,
                                                    true,
                                                    move || pending.set(Some(payment_id)),
                                                )),
                                        )
                                        .into_element()
                                })
                            }
                        },
                    ))
                    .into_element();
                crate::components::dialog::dialog(
                    crate::components::dialog::DialogProps::new(
                        "history",
                        "Payments recorded for this debt.",
                        close,
                    )
                    .width(460.0)
                    .body(body)
                    .footer(crate::ui::dialog_footer(
                        crate::components::button::button(
                            crate::components::button::ButtonProps::new("Close")
                                .variant(crate::components::button::ButtonVariant::Outline)
                                .size(crate::components::button::ButtonSize::Sm)
                                .full_width()
                                .on_press(close),
                        )
                        .into_element(),
                        view().h(px(0.0)).into_element(),
                    )),
                )
                .into_element()
            });
            spawn(async move {
                match api::load_debt_payments(fetch_server, fetch_token, id).await {
                    Ok(list) => rows.set(list),
                    Err(message) => crate::components::toast::error(message),
                }
                loading.set(false);
            });
        }
    };
    let history_item: std::rc::Rc<dyn Fn(Kind, Uuid)> = std::rc::Rc::new(history_item);
    set_money_actions(
        edit_action.clone(),
        delete_item.clone(),
        duplicate_item,
        notes_item,
        pay_item,
        history_item,
        selected,
        bulk,
    );
    view()
        .w_full()
        .flex_col()
        .gap(px(22.0))
        .child(page_header(
            "Money",
            "Subscriptions, budgets, one-off payments and debts in one place.",
            when(
                move || !compact.get(),
                move || {
                    crate::components::button::button(
                        crate::components::button::ButtonProps::new("Add")
                            .icon(crate::components::icons::Lucide::Plus)
                            .on_press(open_add.clone()),
                    )
                    .into_element()
                },
            )
            .otherwise(|| view().h(px(0.0)).into_element())
            .into_element(),
            compact,
            false,
            HEADER_ACTION_WIDTH,
        ))
        .child(
            // One control row on every width: the types scroll sideways on
            // the left, what acts on the list keeps its place on the right.
            view()
                .w_full()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .child(
                    view()
                        .flex_grow(1.0)
                        .basis(px(0.0))
                        .min_w(px(0.0))
                        .child(chips(filter, move || {
                            build_items(
                                subscriptions,
                                transactions,
                                debts,
                                search.get(),
                                Filter::All,
                                order(),
                                inactive_only.get(),
                            )
                        })),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .justify_end()
                        .gap(px(4.0))
                        .flex_shrink_0()
                        .child(crate::components::button::icon_button_when(
                            crate::components::icons::Lucide::Eye,
                            "Show inactive",
                            move || inactive_only.get(),
                            move || {
                                if let Some(inactive) = inactive_only.try_get() {
                                    let _ = inactive_only.try_set(!inactive);
                                }
                            },
                        ))
                        .child(crate::components::button::icon_button_when(
                            crate::components::icons::Lucide::SquareDashed,
                            "Select items",
                            move || bulk.get(),
                            move || {
                                if let Some(open) = bulk.try_get() {
                                    let _ = bulk.try_set(!open);
                                    if open {
                                        selected.set(Vec::new());
                                    }
                                }
                            },
                        ))
                        .child(sort_menu(
                            sort_field,
                            sort_desc,
                            vec![
                                SortOption::new("date", "Date"),
                                SortOption::new("name", "Name"),
                                SortOption::new("amount", "Amount"),
                                SortOption::new("updated", "Last modified"),
                            ],
                        ))
                        .child(
                            when(
                                move || !compact.get(),
                                move || {
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .gap(px(4.0))
                                        .child(crate::components::list_toolbar::view_toggle(
                                            crate::components::icons::Lucide::LayoutGrid,
                                            "Grid view",
                                            move || !list_view.get(),
                                            move || list_view.set(false),
                                        ))
                                        .child(crate::components::list_toolbar::view_toggle(
                                            crate::components::icons::Lucide::List,
                                            "List view",
                                            move || list_view.get(),
                                            move || list_view.set(true),
                                        ))
                                        .into_element()
                                },
                            )
                            .otherwise(|| view().h(px(0.0)).into_element()),
                        ),
                ),
        )
        .child(
            when(
                move || bulk.get(),
                move || {
                    bulk_bar(
                        items(),
                        selected,
                        bulk,
                        modal,
                        subscriptions,
                        server_signal.get(),
                        token_signal.get(),
                    )
                },
            )
            .otherwise(|| view().h(px(0.0)).into_element()),
        )
        .child(
            when(loading, || {
                card()
                    .p(px(24.0))
                    .child(text("Loading money…"))
                    .into_element()
            })
            .otherwise(move || {
                let rest_currency = currency.clone();
                when(
                    move || error().is_some(),
                    move || {
                        card()
                            .p(px(24.0))
                            .child(text(error().unwrap_or_default()))
                            .into_element()
                    },
                )
                .otherwise(move || {
                    let branch_currency = rest_currency.clone();
                    when(
                        move || items().is_empty(),
                        move || {
                            empty_state(
                                crate::components::icons::Lucide::Wallet,
                                "No money items yet",
                                "Add a subscription, budget, one-off payment or debt.",
                                crate::components::button::button(
                                    crate::components::button::ButtonProps::new("Add")
                                        .icon(crate::components::icons::Lucide::Plus)
                                        .on_press(open_filtered),
                                )
                                .into_element(),
                            )
                            .into_element()
                        },
                    )
                    .otherwise(move || {
                        let base_rates = subscriptions
                            .get()
                            .map(|data| data.rates)
                            .or_else(|| transactions.get().map(|data| data.rates))
                            .or_else(|| debts.get().map(|data| data.rates))
                            .unwrap_or_default();
                        let base_currency = branch_currency.clone();
                        let item_currency = stored(base_currency.clone());
                        let item_rates = stored(base_rates.clone());
                        let hanging = items;
                        let running_currency = item_currency;
                        let running_rates = item_rates;
                        view()
                            .w_full()
                            .flex_col()
                            .gap(px(16.0))
                            .child(entries(
                                list_view,
                                move || hanging().into_iter().filter(|item| item.active).collect(),
                                running_currency,
                                running_rates,
                            ))
                            .child(when(
                                move || hanging().iter().any(|item| !item.active),
                                move || {
                                    view()
                                        .w_full()
                                        .flex_col()
                                        .gap(px(10.0))
                                        .child(
                                            view()
                                                .w_full()
                                                .flex_row()
                                                .items_center()
                                                .justify_between()
                                                .pt(px(4.0))
                                                .child(
                                                    text("Inactive")
                                                        .text_size(px(10.0))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(move || {
                                                            theme().muted_foreground
                                                        }),
                                                )
                                                .child(
                                                    text(move || {
                                                        format!(
                                                            "{}",
                                                            hanging()
                                                                .iter()
                                                                .filter(|item| !item.active)
                                                                .count()
                                                        )
                                                    })
                                                    .text_size(px(10.0))
                                                    .text_color(move || theme().muted_foreground),
                                                ),
                                        )
                                        .child(entries(
                                            list_view,
                                            move || {
                                                hanging()
                                                    .into_iter()
                                                    .filter(|item| !item.active)
                                                    .collect()
                                            },
                                            running_currency,
                                            running_rates,
                                        ))
                                        .into_element()
                                },
                            ))
                            .into_element()
                    })
                    .into_element()
                })
            }),
        )
        .into_element()
}

/// The rows or cards of `items`, in the layout the toolbar chose.
fn entries(
    list_view: Signal<bool>,
    items: impl Fn() -> Vec<Item> + Copy + 'static,
    currency: Stored<String>,
    rates: Stored<crate::models::Rates>,
) -> AnyElement {
    when(
        move || list_view.get(),
        move || {
            view()
                .w_full()
                .flex_col()
                .gap(px(8.0))
                .child(each(
                    move || items(),
                    |item| format!("{}-{}-{}", item.kind.label(), item.id, item.updated),
                    move |item, _| {
                        let currency = currency.with(|value| value.clone());
                        let rates = rates.with(|value| value.clone());
                        list_row(item.get(), &currency, &rates)
                    },
                ))
                .into_element()
        },
    )
    .otherwise(move || {
        // The tracks follow the surface's width, as the frontend's media
        // queries do.
        view()
            .w_full()
            .grid()
            .grid_template_columns(move || {
                // A resize must re-lay the tracks: the width itself is read
                // from the page, which is not a signal.
                let _ = crate::ui::viewport_epoch().get();
                SharedString::from(grid_columns(crate::ui::viewport_width()))
            })
            .gap(px(16.0))
            .child(each(
                move || items(),
                |item| format!("{}-{}-{}", item.kind.label(), item.id, item.updated),
                move |item, _| {
                    let currency = currency.with(|value| value.clone());
                    let rates = rates.with(|value| value.clone());
                    grid_card(item.get(), &currency, &rates)
                },
            ))
            .into_element()
    })
    .into_element()
}

fn chips(filter: Signal<Filter>, items: impl Fn() -> Vec<Item> + Copy + 'static) -> AnyElement {
    let counts = move || {
        let all = items();
        [
            (Filter::All, all.len()),
            (
                Filter::Subscription,
                all.iter().filter(|i| i.kind == Kind::Subscription).count(),
            ),
            (
                Filter::Budget,
                all.iter().filter(|i| i.kind == Kind::Budget).count(),
            ),
            (
                Filter::Transaction,
                all.iter().filter(|i| i.kind == Kind::Transaction).count(),
            ),
            (
                Filter::Debt,
                all.iter().filter(|i| i.kind == Kind::Debt).count(),
            ),
        ]
    };
    let row = view().flex_row().flex_shrink_0().gap(px(6.0)).child(each(
        move || counts().into_iter().enumerate().collect::<Vec<_>>(),
        |(index, (value, count))| format!("{}-{}-{index}", value.label(), count),
        move |item, _| {
            let (_index, (value, count)) = item.get();
            let active = move || filter.get() == value;
            pill(value, count, filter, active)
        },
    ));

    crate::components::molecules::scroll_row::scroll_row(row.into_element())
}

/// One type filter, as a pill: the only place the row's look is written.
fn pill(
    value: Filter,
    count: usize,
    filter: Signal<Filter>,
    active: impl Fn() -> bool + Copy + 'static,
) -> AnyElement {
    button()
        .cursor_pointer()
        .h(px(32.0))
        .px(px(12.0))
        .items_center()
        .justify_center()
        .rounded(px(999.0))
        .border(px(1.0))
        .border_color(move || {
            if active() {
                theme().primary
            } else {
                theme().border
            }
        })
        .bg(move || {
            if active() {
                theme().primary.opacity(0.12)
            } else {
                theme().card
            }
        })
        .on_press(move || filter.set(value))
        .child(
            text(format!("{} · {}", value.label(), count))
                .text_size(px(12.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || {
                    if active() {
                        theme().primary
                    } else {
                        theme().muted_foreground
                    }
                }),
        )
        .into_element()
}
#[cfg(test)]
mod tests {
    use super::{Filter, Kind};

    #[test]
    fn the_type_filters_match_their_own_kind_only() {
        assert!(Filter::All.accepts(Kind::Budget));
        assert!(Filter::Subscription.accepts(Kind::Subscription));
        assert!(!Filter::Subscription.accepts(Kind::Budget));
        assert!(Filter::Budget.accepts(Kind::Budget));
        assert!(Filter::Transaction.accepts(Kind::Transaction));
        assert!(Filter::Debt.accepts(Kind::Debt));
    }

    #[test]
    fn money_kinds_have_user_facing_labels() {
        assert_eq!(Kind::Subscription.label(), "Subscription");
        assert_eq!(Kind::Budget.label(), "Budget");
        assert_eq!(Kind::Transaction.label(), "One-off payment");
        assert_eq!(Kind::Debt.label(), "Debt");
    }
}

/// Size of the icon inside an account or category chip.
const ICON_SIZE: f32 = 11.0;

fn tagged_account(accounts: &[crate::models::Account], id: Uuid) -> Tagged {
    accounts
        .iter()
        .find(|a| a.id == id)
        .map_or_else(Tagged::default, |a| Tagged {
            name: a.name.clone(),
            color: a.color.clone(),
            icon: a.icon.clone(),
        })
}

/// The category `id` names, as a card shows it.
fn tagged_category(categories: &[crate::models::Category], id: Uuid) -> Tagged {
    categories
        .iter()
        .find(|c| c.id == id)
        .map_or_else(Tagged::default, |c| Tagged {
            name: c.name.clone(),
            color: c.color.clone(),
            icon: c.icon.clone(),
        })
}

/// One account or category on a card: its icon and name in its own colour.
fn tagged_chip(tagged: &Tagged) -> AnyElement {
    if tagged.name.trim().is_empty() {
        return view().h(px(0.0)).into_element();
    }
    let color = tagged
        .color
        .clone()
        .unwrap_or_else(|| crate::components::color_picker::DEFAULT_COLOR.to_string());
    let fill = color.clone();
    let border = color.clone();
    let mut chip = view()
        .h(px(22.0))
        .px(px(7.0))
        .flex_row()
        .items_center()
        .gap(px(5.0))
        .rounded(px(6.0))
        .border(px(1.0))
        .border_color(move || {
            AdaptiveColor::from(rgba((crate::theme::parse_hex(&border) << 8) | 0x26))
        })
        .bg(move || rgba((crate::theme::parse_hex(&fill) << 8) | 0x15));
    if let Some(icon) = tagged.icon.clone().filter(|icon| !icon.trim().is_empty()) {
        chip = chip.child(entity_icon_colored(&icon, signal(color.clone()), ICON_SIZE));
    }
    chip.child(
        text(tagged.name.clone())
            .text_size(px(11.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(move || rgba((crate::theme::parse_hex(&color) << 8) | 0xff)),
    )
    .into_element()
}

/// A subscription still counts while it is active and has not reached its end.
fn still_running(
    active: bool,
    end_date: Option<chrono::NaiveDate>,
    today: chrono::NaiveDate,
) -> bool {
    active && end_date.is_none_or(|end| end >= today)
}

/// A one-off payment counts for the month it is paid in.
fn in_current_month(date: chrono::NaiveDate, today: chrono::NaiveDate) -> bool {
    use chrono::Datelike;
    date.year() == today.year() && date.month() == today.month()
}

/// The item a destructive dialog is about: its logo, its name, what it costs
/// and when it would charge next.
fn delete_summary(item: &Item, currency: &str, rates: &crate::models::Rates) -> AnyElement {
    card()
        .w_full()
        .p(px(14.0))
        .gap(px(10.0))
        .child(
            view()
                .w_full()
                .flex_row()
                .items_center()
                .gap(px(12.0))
                .child(crate::components::logo_avatar::logo_avatar(
                    item.logo.clone(),
                    kind_icon(item.kind),
                    40.0,
                    false,
                ))
                .child(
                    view()
                        .flex_col()
                        .min_w(px(0.0))
                        .flex_grow(1.0)
                        .child(
                            text(item.name.clone())
                                .number_of_lines(1)
                                .text_size(px(15.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(move || theme().foreground),
                        )
                        .child(
                            text(item.detail.clone())
                                .number_of_lines(1)
                                .text_size(px(11.0))
                                .text_color(move || theme().muted_foreground),
                        ),
                )
                .child(converted_amount(
                    item.amount,
                    &item.currency,
                    currency,
                    rates,
                    15.0,
                    FontWeight::BOLD,
                    true,
                )),
        )
        .child(
            view()
                .w_full()
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .child(type_badge(item.kind))
                .child(tagged_chip(&item.account))
                .child(tagged_chip(&item.category)),
        )
        .into_element()
}

fn build_items(
    subscriptions: Resource<api::SubscriptionsData, String>,
    transactions: Resource<api::TransactionsData, String>,
    debts: Resource<api::DebtsData, String>,
    search: String,
    filter: Filter,
    order: Sort,
    inactive_only: bool,
) -> Vec<Item> {
    let needle = search.trim().to_lowercase();
    let today = chrono::Local::now().date_naive();
    let mut items = Vec::new();
    // An automatic debt bills through a subscription of its own: the debt card
    // already shows it, so the subscription is not listed twice.
    let linked: Vec<Uuid> = debts.get().map_or_else(Vec::new, |data| {
        data.debts
            .iter()
            .filter_map(|debt| debt.subscription_id)
            .collect()
    });
    if let Some(data) = subscriptions.get() {
        for sub in data.subscriptions {
            if linked.contains(&sub.id) {
                continue;
            }
            let kind = if sub.kind == "budget" {
                Kind::Budget
            } else {
                Kind::Subscription
            };
            let account = tagged_account(&data.accounts, sub.account_id);
            let category = tagged_category(&data.categories, sub.category_id);
            let detail = sub.next_billing_date.map_or_else(
                || "No next date".to_string(),
                |date| format!("Next: {}", format_date(date)),
            );
            items.push(Item {
                id: sub.id,
                kind,
                name: sub.name,
                amount: sub.amount,
                currency: sub.currency,
                logo: sub.logo_url,
                account,
                category,
                detail,
                progress: None,
                notes: sub.notes.clone(),
                date: sub.next_billing_date,
                active: still_running(sub.is_active, sub.end_date, today),
                updated: sub.updated_at.map_or(0, |d| d.timestamp_millis()),
            });
        }
    }
    if let Some(data) = transactions.get() {
        for tx in data.transactions {
            let account = tagged_account(&data.accounts, tx.account_id);
            let category = tagged_category(&data.categories, tx.category_id);
            items.push(Item {
                id: tx.id,
                kind: Kind::Transaction,
                name: tx.name,
                amount: tx.amount,
                currency: tx.currency,
                logo: tx.logo_url,
                account,
                category,
                detail: format_date(tx.date),
                progress: None,
                notes: tx.notes.clone(),
                date: Some(tx.date),
                active: in_current_month(tx.date, today),
                updated: tx.updated_at.map_or(0, |d| d.timestamp_millis()),
            });
        }
    }
    if let Some(data) = debts.get() {
        for debt in data.debts {
            let account = tagged_account(&data.accounts, debt.account_id);
            let category = tagged_category(&data.categories, debt.category_id);
            let paid = debt.total_amount - debt.remaining_amount;
            let ratio = if debt.total_amount > Decimal::ZERO {
                (paid / debt.total_amount)
                    .to_string()
                    .parse::<f32>()
                    .unwrap_or(0.0)
            } else {
                0.0
            };
            items.push(Item {
                id: debt.id,
                kind: Kind::Debt,
                name: debt.name,
                amount: debt.remaining_amount,
                currency: debt.currency,
                logo: debt.logo_url,
                account,
                category,
                detail: debt.next_payment_date.map_or_else(
                    || "No next payment".to_string(),
                    |date| format!("Next: {}", format_date(date)),
                ),
                progress: Some(ratio.clamp(0.0, 1.0)),
                notes: debt.notes.clone(),
                date: debt.next_payment_date,
                active: debt.is_active,
                updated: debt.updated_at.map_or(0, |d| d.timestamp_millis()),
            });
        }
    }
    // A one-off payment belongs to its month: once that month is gone it is
    // history, and it reads as inactive without asking the server to change.
    let current_month = |item: &Item| item.date.map_or(true, |date| in_current_month(date, today));
    items.retain(|item| {
        let active = item.active && (item.kind != Kind::Transaction || current_month(item));
        active != inactive_only
            && filter.accepts(item.kind)
            && (needle.is_empty()
                || item.name.to_lowercase().contains(&needle)
                || item.account.name.to_lowercase().contains(&needle)
                || item.category.name.to_lowercase().contains(&needle))
    });
    items.sort_by(|a, b| match order.field.as_str() {
        "name" => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        "amount" => a.amount.cmp(&b.amount),
        "date" => a
            .date
            .is_none()
            .cmp(&b.date.is_none())
            .then(a.date.cmp(&b.date)),
        _ => a.updated.cmp(&b.updated),
    });
    if order.descending {
        items.reverse();
    }
    items
}

fn kind_icon(kind: Kind) -> crate::components::icons::Icon {
    match kind {
        Kind::Subscription | Kind::Budget => Lucide::Repeat.into(),
        Kind::Transaction => Lucide::ArrowLeftRight.into(),
        Kind::Debt => Lucide::HandCoins.into(),
    }
}

/// The small tag a card wears for what it is, by the name its screen uses.
pub fn type_badge_label(label: &str) -> AnyElement {
    type_badge(match label {
        "Budget" => Kind::Budget,
        "One-off payment" => Kind::Transaction,
        "Debt" => Kind::Debt,
        _ => Kind::Subscription,
    })
}

fn type_badge(kind: Kind) -> AnyElement {
    let color = match kind {
        Kind::Subscription => theme().primary,
        Kind::Budget => theme().accent_foreground,
        Kind::Transaction => theme().muted_foreground,
        Kind::Debt => theme().destructive,
    };
    view()
        .px(px(8.0))
        .py(px(2.0))
        .rounded(px(999.0))
        .bg(move || theme().muted.opacity(0.6))
        .child(
            text(kind.label())
                .text_size(px(10.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || color),
        )
        .into_element()
}

/// Cards share the row instead of stacking when a fixed width would not fit
/// next to its neighbour.
/// The header's action slot clips its children: the Add button needs room.
const HEADER_ACTION_WIDTH: f32 = 120.0;

/// The grid's tracks for a container `width`, matching the frontend's
/// breakpoints (640, 1024, 1280 points): one column on a phone, two on a
/// tablet, then three and four.
fn grid_columns(width: f32) -> &'static str {
    if width >= 1280.0 {
        "repeat(4, minmax(0, 1fr))"
    } else if width >= 1024.0 {
        "repeat(3, minmax(0, 1fr))"
    } else if width >= 640.0 {
        "repeat(2, minmax(0, 1fr))"
    } else {
        "minmax(0, 1fr)"
    }
}

/// What a bulk action changes for every selected item.
#[derive(Clone, Copy, PartialEq, Eq)]
enum BulkField {
    Account,
    Category,
}

/// The bar over the grid while items are selected: counts, selection, and the
/// actions that make sense for a set of them.
fn bulk_bar(
    all: Vec<Item>,
    selected: Signal<Vec<(Kind, Uuid)>>,
    bulk: Signal<bool>,
    modal: ui::ModalHost,
    data: Resource<api::SubscriptionsData, String>,
    server: String,
    token: String,
) -> AnyElement {
    let count = move || selected.get().len();
    let all_ids = std::rc::Rc::new(
        all.iter()
            .map(|item| (item.kind, item.id))
            .collect::<Vec<_>>(),
    );
    let set_active = {
        let server = server.clone();
        let token = token.clone();
        move |active: bool| {
            let values = selected.get();
            let server = server.clone();
            let token = token.clone();
            spawn(async move {
                for (kind, id) in values {
                    if matches!(kind, Kind::Subscription | Kind::Budget) {
                        let _ = api::update_subscription(
                            server.clone(),
                            token.clone(),
                            id,
                            &serde_json::json!({ "is_active": active }),
                        )
                        .await;
                    }
                }
                selected.set(Vec::new());
                crate::ui::bump_data();
            });
        }
    };
    // Account or category for the whole selection, picked from the same
    // entities the rest of the app uses.
    let change = {
        let server = server.clone();
        let token = token.clone();
        move |field: BulkField| {
            let values = selected.get();
            if values.is_empty() {
                return;
            }
            let snapshot = data.get().unwrap_or_default();
            let rows: Vec<(Uuid, String)> = match field {
                BulkField::Account => snapshot
                    .accounts
                    .iter()
                    .map(|account| (account.id, account.name.clone()))
                    .collect(),
                BulkField::Category => snapshot
                    .categories
                    .iter()
                    .map(|category| (category.id, category.name.clone()))
                    .collect(),
            };
            let server = server.clone();
            let token = token.clone();
            let title = match field {
                BulkField::Account => "Move to account",
                BulkField::Category => "Change category",
            };
            // Applying the choice is the same work whoever asked for it.
            let apply: std::rc::Rc<dyn Fn(Uuid)> = {
                let server = server.clone();
                let token = token.clone();
                let values = values.clone();
                std::rc::Rc::new(move |id: Uuid| {
                    let values = values.clone();
                    let server = server.clone();
                    let token = token.clone();
                    // The request outlives the sheet it started from, or
                    // closing it would cancel the work.
                    crate::ui::run_in_shell(move || {
                        spawn(async move {
                            for (kind, item_id) in values {
                                let patch = match field {
                                    BulkField::Account => {
                                        serde_json::json!({ "account_id": id })
                                    }
                                    BulkField::Category => {
                                        serde_json::json!({ "category_id": id })
                                    }
                                };
                                let result = match kind {
                                    Kind::Subscription | Kind::Budget => api::update_subscription(
                                        server.clone(),
                                        token.clone(),
                                        item_id,
                                        &patch,
                                    )
                                    .await
                                    .map(|_| ()),
                                    Kind::Transaction => api::update_transaction(
                                        server.clone(),
                                        token.clone(),
                                        item_id,
                                        &patch,
                                    )
                                    .await
                                    .map(|_| ()),
                                    Kind::Debt => api::update_debt(
                                        server.clone(),
                                        token.clone(),
                                        item_id,
                                        &patch,
                                    )
                                    .await
                                    .map(|_| ()),
                                };
                                if let Err(message) = result {
                                    crate::components::toast::error(message);
                                }
                            }
                            crate::ui::bump_data();
                        });
                    });
                    selected.set(Vec::new());
                })
            };
            if crate::ui::compact_active() {
                // A phone: the same bottom sheet the sort menu uses.
                let close: std::rc::Rc<dyn Fn()> = std::rc::Rc::new(crate::ui::close_menu);
                let choices = std::rc::Rc::new(
                    rows.into_iter()
                        .map(|(id, name)| {
                            crate::components::molecules::option_sheet::SheetChoice::new(id, name)
                        })
                        .collect::<Vec<_>>(),
                );
                let pick: std::rc::Rc<dyn Fn(Uuid)> = std::rc::Rc::new(move |id: Uuid| {
                    apply(id);
                    crate::ui::close_menu();
                });
                crate::ui::open_menu(crate::ui::MenuPlacement::FullScreen, move || {
                    crate::components::molecules::option_sheet::option_sheet(
                        title,
                        (*choices).clone(),
                        pick.clone(),
                        close.clone(),
                    )
                });
                return;
            }
            modal.open(move || {
                let close = move || modal.close();
                let rows = rows.clone();
                let apply = apply.clone();
                let body = view()
                    .w_full()
                    .flex_col()
                    .gap(px(4.0))
                    .p(px(16.0))
                    .children(rows.iter().map(|(id, name)| {
                        let id = *id;
                        let name = name.clone();
                        let apply = apply.clone();
                        let close = close.clone();
                        view()
                            .w_full()
                            .h(px(48.0))
                            .px(px(14.0))
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .rounded(px(10.0))
                            .cursor_pointer()
                            .bg(move || theme().muted.opacity(0.25))
                            .on_press(move || {
                                apply(id);
                                close();
                            })
                            .child(
                                text(name)
                                    .text_size(px(15.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(move || theme().foreground),
                            )
                            .child(
                                nsh_icon::icon(crate::components::icons::Lucide::ChevronRight)
                                    .size(px(16.0))
                                    .text_color(move || theme().muted_foreground),
                            )
                            .into_element()
                    }))
                    .into_element();
                crate::components::dialog::dialog(
                    crate::components::dialog::DialogProps::new(title, "", close)
                        .width(420.0)
                        .body(body)
                        // Close under the list, where the thumb is.
                        .footer(crate::ui::dialog_footer(
                            crate::components::button::button(
                                crate::components::button::ButtonProps::new("Close")
                                    .variant(crate::components::button::ButtonVariant::Outline)
                                    .size(crate::components::button::ButtonSize::Sm)
                                    .full_width()
                                    .on_press(close),
                            )
                            .into_element(),
                            view().h(px(0.0)).into_element(),
                        )),
                )
                .into_element()
            });
        }
    };
    let delete = {
        let server = server.clone();
        let token = token.clone();
        move || {
            let values = selected.get();
            let server = server.clone();
            let token = token.clone();
            spawn(async move {
                for (kind, id) in values {
                    let _ = match kind {
                        Kind::Subscription | Kind::Budget => {
                            api::delete_subscription(server.clone(), token.clone(), id).await
                        }
                        Kind::Transaction => {
                            api::delete_transaction(server.clone(), token.clone(), id).await
                        }
                        Kind::Debt => api::delete_debt(server.clone(), token.clone(), id).await,
                    };
                }
                selected.set(Vec::new());
                bulk.set(false);
                crate::ui::bump_data();
            });
        }
    };
    let to_account = change.clone();
    let to_category = change.clone();
    let leave = move || {
        selected.set(Vec::new());
        // The flag belongs to the shell: leaving works even if this page was
        // rebuilt under the bar.
        crate::ui::leave_bulk();
        bulk.set(false);
    };
    let tile = |icon: crate::components::icons::Icon,
                label: &'static str,
                danger: bool,
                act: Box<dyn Fn()>| {
        view()
            .flex_grow(1.0)
            .basis(px(0.0))
            .h(px(48.0))
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(3.0))
            .rounded(px(9.0))
            .bg(move || {
                if danger {
                    theme().destructive.opacity(0.1)
                } else {
                    theme().muted.opacity(0.3)
                }
            })
            .cursor_pointer()
            .accessible(true)
            .on_press(move || act())
            .child(nsh_icon::icon(icon).size(px(15.0)).text_color(move || {
                if danger {
                    theme().destructive
                } else {
                    theme().foreground.opacity(0.75)
                }
            }))
            .child(
                text(label)
                    .text_size(px(10.0))
                    .line_height(px(12.0))
                    .text_color(move || {
                        if danger {
                            theme().destructive
                        } else {
                            theme().muted_foreground
                        }
                    }),
            )
    };
    view()
        .w_full()
        .flex_col()
        .gap(px(10.0))
        .py(px(10.0))
        // Opaque and pinned: the bar stays while the grid scrolls under it.
        .sticky()
        .top(px(0.0))
        .z_index(30)
        // A floating card: the primary tint makes it read as a mode, the
        // border and the shadowless edge keep it calm.
        .mt(px(2.0))
        .p(px(12.0))
        .rounded(px(14.0))
        .border(px(1.0))
        .border_color(move || theme().primary.opacity(0.28))
        .bg(move || theme().card)
        // The count, the two quick choices and the way out: one quiet line.
        .child(
            view()
                .w_full()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .child(
                    view()
                        .h(px(22.0))
                        .min_w(px(22.0))
                        .px(px(7.0))
                        .items_center()
                        .justify_center()
                        .rounded(px(999.0))
                        .bg(move || theme().primary.opacity(0.16))
                        .child(
                            text(move || count().to_string())
                                .text_size(px(11.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(move || theme().primary),
                        ),
                )
                .child(
                    text("selected")
                        .text_size(px(12.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().foreground),
                )
                .child(view().flex_grow(1.0).basis(px(0.0)))
                .child(crate::ui::action_button("Select all", false, {
                    let all_ids = all_ids.clone();
                    move || selected.set((*all_ids).clone())
                }))
                .child(crate::ui::action_button("Clear", false, move || {
                    selected.set(Vec::new())
                }))
                .child(crate::ui::mini_icon_button(
                    crate::components::icons::Lucide::X,
                    false,
                    leave.clone(),
                )),
        )
        // What can be done with them, as tiles the thumb reaches.
        .child(
            view()
                .w_full()
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .child(tile(
                    crate::components::icons::Lucide::Wallet.into(),
                    "Account",
                    false,
                    Box::new(move || to_account(BulkField::Account)),
                ))
                .child(tile(
                    crate::components::icons::Lucide::Tag.into(),
                    "Category",
                    false,
                    Box::new(move || to_category(BulkField::Category)),
                ))
                .child(tile(
                    crate::components::icons::Lucide::Pause.into(),
                    "Inactive",
                    false,
                    Box::new({
                        let apply = set_active.clone();
                        move || apply(false)
                    }),
                ))
                .child(tile(
                    crate::components::icons::Lucide::Play.into(),
                    "Active",
                    false,
                    Box::new({
                        let apply = set_active.clone();
                        move || apply(true)
                    }),
                ))
                .child(tile(
                    crate::components::icons::Lucide::Trash.into(),
                    "Delete",
                    true,
                    Box::new(delete),
                )),
        )
        .into_element()
}

/// A card's notes button: the note itself shows while the pointer rests on it.
fn notes_button(kind: Kind, item_id: Uuid, notes: Option<String>) -> AnyElement {
    let note = notes.unwrap_or_default().trim().to_string();
    if note.is_empty() {
        return crate::ui::mini_icon_button(
            crate::components::icons::Lucide::NotebookPen,
            false,
            move || money_notes(kind, item_id),
        )
        .into_element();
    }
    let hovered = signal(false);
    let bubble_text = note.clone();
    view()
        .relative()
        .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| hovered.set(false))
        .child(crate::ui::mini_icon_button(
            crate::components::icons::Lucide::NotebookPen,
            false,
            move || money_notes(kind, item_id),
        ))
        .child(
            when(
                move || hovered.get(),
                move || {
                    view()
                        .absolute()
                        .bottom(px(34.0))
                        .right(px(0.0))
                        .z_index(60)
                        .max_w(px(240.0))
                        .p(px(8.0))
                        .rounded(px(7.0))
                        .border(px(1.0))
                        .border_color(move || theme().border)
                        .bg(move || theme().popover)
                        .child(
                            text(bubble_text.clone())
                                .text_size(px(11.0))
                                .line_height(px(15.0))
                                .text_color(move || theme().foreground),
                        )
                        .into_element()
                },
            )
            .otherwise(|| view().h(px(0.0)).into_element()),
        )
        .into_element()
}

fn grid_card(item: Item, currency: &str, rates: &crate::models::Rates) -> AnyElement {
    let item_id = item.id;
    let logo = item.logo.clone();
    let name = item.name.clone();
    let detail = item.detail.clone();
    let account = item.account.clone();
    let category = item.category.clone();
    let kind = item.kind;
    let is_active = item.active;
    let progress = item.progress;
    let item_notes = item.notes.clone();
    // The strip along the top edge is the account's colour, as in the
    // frontend's cards.
    let accent = account
        .color
        .clone()
        .unwrap_or_else(|| crate::components::color_picker::DEFAULT_COLOR.to_string());
    let paused = !is_active;
    view()
        .relative()
        .overflow_hidden()
        .w_full()
        .rounded(px(12.0))
        .border(px(1.0))
        .border_color(move || {
            if money_is_selected(kind, item_id) {
                theme().primary
            } else if paused {
                theme().border.opacity(0.25)
            } else {
                theme().border.opacity(0.4)
            }
        })
        .bg(move || theme().card.opacity(if paused { 0.5 } else { 0.8 }))
        .cursor_pointer()
        // While choosing, the cards wait dimmed; the chosen ones keep their
        // colour and take the accent border.
        .opacity(move || {
            if money_bulk_active() && !money_is_selected(kind, item_id) {
                0.55_f32
            } else {
                1.0_f32
            }
        })
        .on_press(move || {
            if money_bulk_active() {
                money_toggle(kind, item_id);
            }
        })
        .child(logo_wash(logo.clone()))
        .child(
            view()
                .absolute()
                .top(px(0.0))
                .left(px(0.0))
                .right(px(0.0))
                .h(px(3.0))
                .bg(move || {
                    AdaptiveColor::from(rgba((crate::theme::parse_hex(&accent) << 8) | 0xff))
                }),
        )
        .child(
            view()
                .relative()
                .w_full()
                .flex_col()
                .gap(px(12.0))
                .p(px(20.0))
                .pb(px(16.0))
                // Logo and the two badges.
                .child(
                    view()
                        .w_full()
                        .flex_row()
                        .items_start()
                        .justify_between()
                        .gap(px(8.0))
                        .child(
                            view()
                                .h(px(48.0))
                                .w(px(48.0))
                                .flex_shrink_0()
                                .rounded(px(12.0))
                                .overflow_hidden()
                                .child(crate::components::logo_avatar::logo_avatar(
                                    logo,
                                    kind_icon(kind),
                                    48.0,
                                    false,
                                )),
                        )
                        .child(
                            view()
                                .flex_row()
                                .flex_wrap()
                                .items_center()
                                .justify_end()
                                .gap(px(4.0))
                                .child(type_badge(kind))
                                .child(status_badge(is_active)),
                        ),
                )
                // Name, its date and the type's own line.
                .child(
                    view()
                        .w_full()
                        .min_w(px(0.0))
                        .flex_col()
                        .child(
                            text(name)
                                .number_of_lines(1)
                                .text_size(px(14.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(move || theme().foreground),
                        )
                        .child(
                            text(detail)
                                .mt(px(4.0))
                                .text_size(px(12.0))
                                .text_color(move || theme().muted_foreground),
                        ),
                )
                .child(converted_amount(
                    item.amount,
                    &item.currency,
                    currency,
                    rates,
                    24.0,
                    FontWeight::BOLD,
                    true,
                ))
                .child(
                    view()
                        .w_full()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap(px(6.0))
                        .child(tagged_chip(&account))
                        .child(tagged_chip(&category))
                        .when(kind == Kind::Debt, |row| {
                            // The instalment and what has been paid, a press
                            // away.
                            row.child(view().flex_grow(1.0).basis(px(0.0)))
                                .child(crate::components::button::button(
                                    crate::components::button::ButtonProps::new("pay")
                                        .icon(crate::components::icons::Lucide::CreditCard)
                                        .variant(crate::components::button::ButtonVariant::Outline)
                                        .size(crate::components::button::ButtonSize::Xs)
                                        .on_press(move || money_pay(kind, item_id)),
                                ))
                                .child(crate::components::button::button(
                                    crate::components::button::ButtonProps::new("history")
                                        .icon(crate::components::icons::Lucide::RotateCcwClock)
                                        .variant(crate::components::button::ButtonVariant::Outline)
                                        .size(crate::components::button::ButtonSize::Xs)
                                        .on_press(move || money_history(kind, item_id)),
                                ))
                        }),
                )
                .child(
                    view()
                        .w_full()
                        .flex_row()
                        .items_center()
                        .gap(px(2.0))
                        .child(crate::ui::mini_icon_button(
                            crate::components::icons::Lucide::Copy,
                            false,
                            move || money_duplicate(kind, item_id),
                        ))
                        .child(notes_button(kind, item_id, item_notes.clone()))
                        .when(
                            matches!(kind, Kind::Subscription | Kind::Budget | Kind::Debt),
                            |row| {
                                row.child(crate::ui::mini_icon_button(
                                    if is_active {
                                        crate::components::icons::Lucide::Pause
                                    } else {
                                        crate::components::icons::Lucide::Play
                                    },
                                    false,
                                    move || {
                                        money_set_active(kind, item_id, !is_active);
                                    },
                                ))
                            },
                        )
                        .child(crate::ui::mini_icon_button(
                            crate::components::icons::Lucide::Pencil,
                            false,
                            move || money_edit(kind, item_id),
                        ))
                        .child(crate::ui::mini_icon_button(
                            crate::components::icons::Lucide::Trash,
                            true,
                            move || money_delete(kind, item_id),
                        )),
                )
                // A debt's instalments: how much of it is paid, in the grid
                // as well as the list.
                .when_some(progress, |column, value| {
                    column.child(
                        view()
                            .w_full()
                            .h(px(6.0))
                            .rounded(px(999.0))
                            .bg(move || theme().muted)
                            .overflow_hidden()
                            .child(
                                view()
                                    .h_full()
                                    .w(nsh_core::geometry::Length::from(
                                        nsh_core::geometry::Percentage(value),
                                    ))
                                    .rounded(px(999.0))
                                    .bg(move || theme().primary),
                            ),
                    )
                }),
        )
        .into_element()
}

/// The small state tag a card wears: active, paused, or done.
fn status_badge(active: bool) -> AnyElement {
    let (label, color) = if active {
        ("Active", crate::theme::success())
    } else {
        ("Inactive", theme().muted_foreground)
    };
    view()
        .px(px(8.0))
        .py(px(2.0))
        .rounded(px(6.0))
        .border(px(1.0))
        .border_color(move || color.opacity(0.25))
        .bg(move || color.opacity(0.10))
        .child(
            text(label)
                .text_size(px(11.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || color),
        )
        .into_element()
}

/// Pauses or resumes an item that can be paused.
fn money_set_active(kind: Kind, id: Uuid, active: bool) {
    if !matches!(kind, Kind::Subscription | Kind::Budget) {
        return;
    }
    let server = crate::auth::stored_server();
    let token = crate::auth::stored_token();
    spawn(async move {
        match api::update_subscription(
            server,
            token,
            id,
            &serde_json::json!({ "is_active": active }),
        )
        .await
        {
            Ok(_) => {
                crate::components::toast::success(if active { "Resumed." } else { "Paused." });
                crate::ui::bump_data();
            }
            Err(message) => crate::components::toast::error(message),
        }
    });
}

fn list_row(item: Item, currency: &str, rates: &crate::models::Rates) -> AnyElement {
    let item_id = item.id;
    let logo = item.logo.clone();
    let name = item.name.clone();
    let detail = item.detail.clone();
    let kind = item.kind;
    let progress = item.progress;
    let item_notes = item.notes.clone();
    view()
        .relative()
        .overflow_hidden()
        .w_full()
        .rounded(px(12.0))
        .cursor_pointer()
        .border(px(1.0))
        .child(logo_wash(logo.clone()))
        .border_color(move || {
            if money_is_selected(kind, item_id) {
                theme().primary
            } else {
                theme().border
            }
        })
        .p(px(14.0))
        .on_press(move || {
            if money_bulk_active() {
                money_toggle(kind, item_id);
            }
        })
        .child(
            view()
                .w_full()
                .flex_row()
                .items_center()
                .gap(px(10.0))
                .child(crate::components::logo_avatar::logo_avatar(
                    logo,
                    kind_icon(kind),
                    36.0,
                    false,
                ))
                .child(
                    view()
                        .flex_col()
                        .min_w(px(0.0))
                        .flex_grow(1.0)
                        .child(
                            text(name)
                                .number_of_lines(1)
                                .text_size(px(14.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(move || theme().foreground),
                        )
                        .child(
                            text(detail)
                                .number_of_lines(1)
                                .text_size(px(11.0))
                                .text_color(move || theme().muted_foreground),
                        ),
                )
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .justify_end()
                        .gap(px(6.0))
                        // The instalment, up here beside the chips.
                        .when(kind == Kind::Debt, |row| {
                            row.child(crate::components::button::button(
                                crate::components::button::ButtonProps::new("pay")
                                    .icon(crate::components::icons::Lucide::CreditCard)
                                    .variant(crate::components::button::ButtonVariant::Outline)
                                    .size(crate::components::button::ButtonSize::Xs)
                                    .on_press(move || money_pay(kind, item_id)),
                            ))
                            .child(crate::components::button::button(
                                crate::components::button::ButtonProps::new("history")
                                    .icon(crate::components::icons::Lucide::RotateCcwClock)
                                    .variant(crate::components::button::ButtonVariant::Outline)
                                    .size(crate::components::button::ButtonSize::Xs)
                                    .on_press(move || money_history(kind, item_id)),
                            ))
                        })
                        .child(tagged_chip(&item.account))
                        .child(tagged_chip(&item.category))
                        .child(type_badge(kind)),
                ),
        )
        .child(
            view()
                .w_full()
                .flex_row()
                .items_center()
                .justify_between()
                .mt(px(10.0))
                .pt(px(8.0))
                .border_t(px(1.0))
                .border_color(move || theme().border.opacity(0.4))
                .child(converted_amount(
                    item.amount,
                    &item.currency,
                    currency,
                    rates,
                    14.0,
                    FontWeight::SEMIBOLD,
                    true,
                ))
                .when_some(progress, |row, value| {
                    row.child(
                        view()
                            .flex_grow(1.0)
                            .min_w(px(120.0))
                            .mx(px(24.0))
                            .h(px(6.0))
                            .rounded(px(999.0))
                            .bg(move || theme().muted)
                            .child(
                                view()
                                    .h_full()
                                    .w(nsh_core::geometry::Length::from(
                                        nsh_core::geometry::Percentage(value),
                                    ))
                                    .rounded(px(999.0))
                                    .bg(move || theme().primary),
                            ),
                    )
                })
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap(px(4.0))
                        .pointer_events(move || {
                            if money_bulk_active() {
                                PointerEvents::None
                            } else {
                                PointerEvents::Auto
                            }
                        })
                        .child(notes_button(kind, item_id, item_notes.clone()))
                        .child(crate::ui::mini_icon_button(
                            crate::components::icons::Lucide::Pencil,
                            false,
                            move || money_edit(kind, item_id),
                        ))
                        .child(crate::ui::mini_icon_button(
                            crate::components::icons::Lucide::Copy,
                            false,
                            move || money_duplicate(kind, item_id),
                        ))
                        .child(crate::ui::mini_icon_button(
                            crate::components::icons::Lucide::Trash,
                            true,
                            move || money_delete(kind, item_id),
                        )),
                ),
        )
        .into_element()
}

pub fn open_money_add(auth: AuthSession, modal: ui::ModalHost) {
    let auth = std::rc::Rc::new(auth);
    modal.open(move || add_menu(auth.clone(), modal));
}

fn add_menu(auth: std::rc::Rc<AuthSession>, modal: ui::ModalHost) -> AnyElement {
    let close = move || modal.close();
    let _ = &auth;
    let open = move |kind: Filter| match kind {
        Filter::Budget => {
            modal.close();
            crate::ui::request_create(crate::ui::Create::Budget);
        }
        Filter::Subscription => {
            modal.close();
            crate::ui::request_create(crate::ui::Create::Subscription);
        }
        Filter::Transaction => {
            modal.close();
            crate::ui::request_create(crate::ui::Create::Transaction);
        }
        Filter::Debt => {
            modal.close();
            crate::ui::request_create(crate::ui::Create::Debt);
        }
        Filter::All => {}
    };
    let row = |kind: Filter,
               icon: crate::components::icons::Icon,
               description: &'static str,
               open: &std::rc::Rc<dyn Fn(Filter)>| {
        let open = open.clone();
        view()
            .w_full()
            .flex_row()
            .items_center()
            .gap(px(12.0))
            .p(px(12.0))
            .rounded(px(8.0))
            .cursor_pointer()
            .border(px(1.0))
            .border_color(move || theme().border)
            .bg(move || theme().card)
            .on_press(move || open(kind))
            .child(
                nsh_icon::icon(icon)
                    .size(px(20.0))
                    .text_color(move || theme().primary),
            )
            .child(
                view()
                    .flex_col()
                    .child(
                        text(kind.label())
                            .text_size(px(14.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(move || theme().foreground),
                    )
                    .child(
                        text(description)
                            .text_size(px(11.0))
                            .text_color(move || theme().muted_foreground),
                    ),
            )
            .into_element()
    };
    let open: std::rc::Rc<dyn Fn(Filter)> = std::rc::Rc::new(open);
    crate::components::dialog::dialog(
        crate::components::dialog::DialogProps::new(
            "Add to Money",
            "Choose what you want to add.",
            close,
        )
        .width(420.0)
        .footer_visible(false)
        .body(
            view()
                .w_full()
                .flex_col()
                .gap(px(8.0))
                .p(px(20.0))
                .child(row(
                    Filter::Subscription,
                    crate::components::icons::Lucide::Repeat,
                    "A recurring service like Netflix.",
                    &open,
                ))
                .child(row(
                    Filter::Budget,
                    crate::components::icons::Lucide::Wallet,
                    "A recurring budget you plan for.",
                    &open,
                ))
                .child(row(
                    Filter::Transaction,
                    crate::components::icons::Lucide::ArrowLeftRight,
                    "A one-off payment.",
                    &open,
                ))
                .child(row(
                    Filter::Debt,
                    crate::components::icons::Lucide::HandCoins,
                    "Money you owe and pay down.",
                    &open,
                ))
                .into_element(),
        ),
    )
    .into_element()
}
