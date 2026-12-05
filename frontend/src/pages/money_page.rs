use chrono::NaiveDate;
use dioxus::prelude::*;
use dioxus_icons::lucide::{
    ArrowDownUp, Check, ChevronDown, Eye, EyeOff, LayoutGrid, List, Pause, Play, Plus, SquareCheck,
    SquareCheckBig, Tag, Trash, Wallet, X,
};
use rust_decimal::Decimal;
use std::collections::HashSet;
use uuid::Uuid;

use crate::components::ScrollFade;
use crate::components::button::{Button, ButtonRadius, ButtonSize, ButtonVariant, IconButton};
use crate::components::date_picker::DatePicker;
use crate::components::dialog::Dialog;
use crate::components::empty_state::EmptyState;
use crate::components::entity_dialog::{EditKind, EditTarget, EntityDialog};
use crate::components::field::Field;
use crate::components::input::Input;
use crate::components::money_card::MoneyCard;
use crate::components::page_layout::PageLayout;
use crate::state::accounts::ACCOUNTS;
use crate::state::categories::CATEGORIES;
use crate::state::debts::DEBTS;
use crate::state::money_search::MONEY_SEARCH;
use crate::state::subscriptions::SUBSCRIPTIONS;
use crate::state::transactions::TRANSACTIONS;
use crate::storage::provider::Storage;
use crate::utils::dates::format_display_date;
use crate::utils::format::format_currency;
use crate::utils::icons::icon_display;

/// Everything the user pays for is money: a subscription, a debt or a one-off
/// payment. One screen, one list, and a chip to narrow it down.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MoneyKind {
    #[default]
    All,
    Subscription,
    Budget,
    Debt,
    OneOff,
    /// The expense a recorded debt payment produced; shown under its debt.
    DebtPayment,
}

impl MoneyKind {
    const ALL: [Self; 5] = [
        Self::All,
        Self::Subscription,
        Self::Budget,
        Self::OneOff,
        Self::Debt,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Subscription => "Subscriptions",
            Self::Budget => "Budgets",
            Self::Debt => "Debts",
            Self::OneOff => "One-off payments",
            Self::DebtPayment => "Debt payments",
        }
    }

    fn matches(self, kind: Self) -> bool {
        match self {
            Self::All => kind != Self::DebtPayment,
            other => other == kind,
        }
    }
}

/// One row of the money list, whatever it came from.
#[derive(Clone)]
struct MoneyItem {
    id: Uuid,
    kind: MoneyKind,
    name: String,
    amount: Decimal,
    /// A recurring charge that differs from the base amount.
    next_amount: Option<Decimal>,
    currency: String,
    /// The date the card shows: what comes next, or when the item began.
    date: NaiveDate,
    /// When the next charge is due, which is what the date sort uses. Nothing
    /// more to charge sorts last.
    next_date: Option<NaiveDate>,
    /// The next recurring charge's position in its calendar year.
    schedule_progress: Option<(usize, usize)>,
    /// When the record last changed, which is what the last-modified sort uses.
    updated: i64,
    active: bool,
    /// User-controlled state, which can differ from this month's visibility.
    enabled: bool,
    logo_url: Option<String>,
    account_id: Uuid,
    category_id: Uuid,
    notes: String,
    finished: bool,
    /// The monthly instalment of an automatic debt, which is what it costs now.
    monthly: Option<Decimal>,
    /// The debt a manual payment produced this one-off row for.
    debt_id: Option<Uuid>,
}

impl MoneyItem {
    fn paid_before(&self, today: NaiveDate) -> bool {
        self.kind == MoneyKind::OneOff && self.date < today
    }

    fn surface_class(&self, today: NaiveDate) -> &'static str {
        if self.active && self.paid_before(today) {
            "bg-card/40 opacity-70"
        } else {
            "bg-card/80"
        }
    }

    fn payment_detail(&self) -> String {
        if self.kind == MoneyKind::OneOff {
            return format_display_date(&self.date);
        }
        self.next_date.map_or_else(
            || "No next payment".to_string(),
            |date| format!("Next: {}", format_display_date(&date)),
        )
    }

    fn status_label(&self) -> &'static str {
        if self.kind == MoneyKind::DebtPayment {
            return if self.active { "Paid" } else { "Inactive" };
        }
        if self.active && self.paid_before(chrono::Local::now().date_naive()) {
            "Paid"
        } else if self.active {
            "Active"
        } else if !self.enabled && (self.kind == MoneyKind::OneOff || !self.finished) {
            "Paused"
        } else {
            "Inactive"
        }
    }

    /// Lead with the next charge or automatic debt instalment when available.
    fn primary_amount(&self) -> Decimal {
        self.next_amount.or(self.monthly).unwrap_or(self.amount)
    }

    fn amount_note(&self) -> Option<String> {
        let prefix = if self.next_amount.is_some() {
            "Usual amount:"
        } else if self.monthly.is_some() {
            "Pending"
        } else {
            return None;
        };
        Some(format!(
            "{prefix} {}",
            format_currency(self.amount, &self.currency)
        ))
    }

    fn kind_label(&self) -> String {
        self.kind.label().trim_end_matches('s').to_string()
    }

    fn can_history(&self) -> bool {
        self.kind == MoneyKind::Debt
    }

    /// The debt whose history this row opens.
    fn history_debt(&self) -> Option<Uuid> {
        (self.kind == MoneyKind::Debt).then_some(self.id)
    }

    fn can_toggle(&self) -> bool {
        match self.kind {
            MoneyKind::Subscription | MoneyKind::Budget | MoneyKind::OneOff => true,
            MoneyKind::Debt => !self.finished,
            MoneyKind::DebtPayment | MoneyKind::All => false,
        }
    }
}

fn items(today: NaiveDate) -> Vec<MoneyItem> {
    let subs = SUBSCRIPTIONS();
    let txns = TRANSACTIONS();
    let debts = DEBTS();

    subs.subscriptions
        .iter()
        .filter(|sub| {
            !debts
                .debts
                .iter()
                .any(|debt| debt.subscription_id == Some(sub.id))
        })
        .map(|sub| {
            let active = still_running(sub.is_active, sub.end_date, today);
            MoneyItem {
                id: sub.id,
                kind: if sub.kind == "budget" {
                    MoneyKind::Budget
                } else {
                    MoneyKind::Subscription
                },
                name: sub.name.clone(),
                amount: sub.amount,
                next_amount: sub
                    .next_billing_date
                    .map(|date| {
                        crate::utils::recurrence::amount_for(date, &sub.recurrence, sub.amount)
                    })
                    .filter(|&amount| amount != sub.amount),
                currency: sub.currency.clone(),
                date: sub.next_billing_date.unwrap_or(sub.payment_anchor),
                next_date: sub.next_billing_date,
                schedule_progress: sub.next_billing_date.and_then(|next| {
                    crate::utils::recurrence::payment_progress_for_year(
                        sub.payment_anchor,
                        &sub.recurrence,
                        sub.end_date,
                        next,
                    )
                }),
                updated: sub.updated_at.timestamp_millis(),
                active,
                enabled: sub.is_active,
                logo_url: sub.logo_url.clone(),
                account_id: sub.account_id,
                category_id: sub.category_id,
                notes: sub.notes.clone().unwrap_or_default(),
                finished: !active,
                monthly: None,
                debt_id: None,
            }
        })
        .chain(debts.debts.iter().map(|debt| {
            MoneyItem {
                id: debt.id,
                kind: MoneyKind::Debt,
                name: debt.name.clone(),
                amount: debt.remaining_amount,
                next_amount: None,
                currency: debt.currency.clone(),
                date: debt.next_payment_date.unwrap_or(debt.first_payment),
                next_date: debt.next_payment_date,
                schedule_progress: None,
                updated: debt.updated_at.timestamp_millis(),
                active: debt.is_active,
                enabled: debt.is_active,
                logo_url: debt.logo_url.clone(),
                account_id: debt.account_id,
                category_id: debt.category_id,
                notes: debt.notes.clone().unwrap_or_default(),
                finished: debt.remaining_amount <= Decimal::ZERO,
                monthly: debt
                    .is_automatic()
                    .then_some(debt.monthly_payment)
                    .flatten(),
                debt_id: None,
            }
        }))
        .chain(txns.transactions.iter().map(|txn| {
            let this_month = in_current_month(txn.date, today);
            MoneyItem {
                id: txn.id,
                kind: if txn.debt_id.is_some() {
                    MoneyKind::DebtPayment
                } else {
                    MoneyKind::OneOff
                },
                name: txn.name.clone(),
                amount: txn.amount,
                next_amount: None,
                currency: txn.currency.clone(),
                date: txn.date,
                next_date: Some(txn.date),
                schedule_progress: None,
                updated: txn.updated_at.timestamp_millis(),
                active: this_month && !txn.is_paused,
                enabled: !txn.is_paused,
                logo_url: txn.logo_url.clone(),
                account_id: txn.account_id,
                category_id: txn.category_id,
                notes: txn.notes.clone().unwrap_or_default(),
                finished: !this_month,
                monthly: None,
                debt_id: txn.debt_id,
            }
        }))
        .collect()
}

/// A subscription still counts while it is active and has not reached its end.
fn still_running(active: bool, end_date: Option<NaiveDate>, today: NaiveDate) -> bool {
    active && end_date.is_none_or(|end| end >= today)
}

/// A one-off payment belongs to the month it is paid in. Once that month is
/// over it is history, and it reads as inactive without anyone pausing it.
fn in_current_month(date: NaiveDate, today: NaiveDate) -> bool {
    use chrono::Datelike;
    date.year() == today.year() && date.month() == today.month()
}

/// Which picker the bulk bar has open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BulkField {
    Account,
    Category,
}

/// How the list is ordered, the way the shell orders it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum MoneySort {
    #[default]
    Date,
    Name,
    Amount,
    Updated,
}

/// The keys the shell keeps the sort under, so both apps read one device alike.
const SORT_FIELD_KEY: &str = "recurrency.money-sort-field";
const SORT_DESCENDING_KEY: &str = "recurrency.money-sort-desc";

impl MoneySort {
    const ALL: [Self; 4] = [Self::Date, Self::Name, Self::Amount, Self::Updated];

    fn label(self) -> &'static str {
        match self {
            Self::Date => "Upcoming payments",
            Self::Name => "Name",
            Self::Amount => "Amount",
            Self::Updated => "Last modified",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Date => "date",
            Self::Name => "name",
            Self::Amount => "amount",
            Self::Updated => "updated",
        }
    }

    /// What the device remembers; anything it does not know is the default.
    fn from_stored(field: Option<&str>, direction: Option<&str>) -> (Self, bool) {
        let sort = field
            .and_then(|field| Self::ALL.iter().copied().find(|sort| sort.key() == field))
            .unwrap_or_default();
        (sort, direction == Some("desc"))
    }

    fn save(self, descending: bool) {
        crate::state::device_preferences::save_device(SORT_FIELD_KEY, self.key());
        crate::state::device_preferences::save_device(
            SORT_DESCENDING_KEY,
            if descending { "desc" } else { "asc" },
        );
    }
}

/// By the chosen field. The active, ascending date view puts already-paid
/// one-offs after upcoming charges without removing them from this month.
fn compare(
    a: &MoneyItem,
    b: &MoneyItem,
    sort: MoneySort,
    upcoming_from: Option<NaiveDate>,
) -> std::cmp::Ordering {
    match sort {
        MoneySort::Date => {
            let key = |item: &MoneyItem| {
                let paid = upcoming_from.is_some_and(|today| item.paid_before(today));
                (item.next_date.is_none(), paid, item.next_date)
            };
            key(a).cmp(&key(b))
        }
        MoneySort::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        MoneySort::Amount => a.amount.cmp(&b.amount),
        MoneySort::Updated => a.updated.cmp(&b.updated),
    }
}

/// What a bulk press asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BulkAction {
    Account,
    Category,
    Inactive,
    Active,
    Delete,
}

/// A record that is not there yet: the dialog creates it.
pub(crate) fn blank_target(kind: EditKind) -> EditTarget {
    let today = chrono::Utc::now().date_naive();
    EditTarget {
        kind,
        id: None,
        name: String::new(),
        amount: String::new(),
        currency: crate::state::auth::AUTH().currency().to_string(),
        date: today,
        // A first payment is optional; one-off payments need their date.
        has_date: kind == EditKind::OneOff,
        end_date: None,
        account_id: ACCOUNTS()
            .accounts
            .first()
            .map(|account| account.id)
            .unwrap_or(uuid::Uuid::nil()),
        category_id: uuid::Uuid::nil(),
        notes: String::new(),
        frequency: "monthly".to_string(),
        monthly_payment: String::new(),
        debt_type: "manual".to_string(),
        logo_url: String::new(),
        schedule_day: String::new(),
        recurrence: crate::models::subscription::Recurrence::default(),
    }
}

/// The record the editor opens on.
pub(crate) fn edit_target_for(kind: MoneyKind, id: Uuid) -> Option<EditTarget> {
    match kind {
        MoneyKind::Subscription | MoneyKind::Budget => {
            let subscriptions = SUBSCRIPTIONS();
            let sub = subscriptions
                .subscriptions
                .iter()
                .find(|sub| sub.id == id)?;
            Some(EditTarget {
                has_date: true,
                recurrence: sub.recurrence.clone(),
                kind: if kind == MoneyKind::Budget {
                    EditKind::Budget
                } else {
                    EditKind::Subscription
                },
                id: Some(sub.id),
                name: sub.name.clone(),
                amount: sub.amount.to_string(),
                currency: sub.currency.clone(),
                date: sub.payment_anchor,
                end_date: sub.end_date,
                account_id: sub.account_id,
                category_id: sub.category_id,
                notes: sub.notes.clone().unwrap_or_default(),
                frequency: sub.frequency.clone(),
                monthly_payment: String::new(),
                debt_type: String::new(),
                logo_url: sub.logo_url.clone().unwrap_or_default(),
                schedule_day: sub
                    .schedule_day
                    .map(|day| day.to_string())
                    .unwrap_or_default(),
            })
        }
        MoneyKind::OneOff | MoneyKind::DebtPayment => {
            let transactions = TRANSACTIONS();
            let txn = transactions.transactions.iter().find(|txn| txn.id == id)?;
            Some(EditTarget {
                has_date: true,
                kind: EditKind::OneOff,
                id: Some(txn.id),
                name: txn.name.clone(),
                amount: txn.amount.to_string(),
                currency: txn.currency.clone(),
                date: txn.date,
                end_date: None,
                account_id: txn.account_id,
                category_id: txn.category_id,
                notes: txn.notes.clone().unwrap_or_default(),
                frequency: String::new(),
                monthly_payment: String::new(),
                debt_type: String::new(),
                logo_url: txn.logo_url.clone().unwrap_or_default(),
                schedule_day: String::new(),
                recurrence: crate::models::subscription::Recurrence::default(),
            })
        }
        MoneyKind::Debt | MoneyKind::All => {
            let debts = DEBTS();
            let debt = debts.debts.iter().find(|debt| debt.id == id)?;
            Some(EditTarget {
                has_date: true,
                kind: EditKind::Debt,
                id: Some(debt.id),
                name: debt.name.clone(),
                amount: debt.total_amount.to_string(),
                currency: debt.currency.clone(),
                date: debt.first_payment,
                end_date: None,
                account_id: debt.account_id,
                category_id: debt.category_id,
                notes: debt.notes.clone().unwrap_or_default(),
                frequency: String::new(),
                monthly_payment: debt
                    .monthly_payment
                    .map(|value| value.to_string())
                    .unwrap_or_default(),
                debt_type: debt.debt_type.clone(),
                logo_url: debt.logo_url.clone().unwrap_or_default(),
                schedule_day: String::new(),
                recurrence: crate::models::subscription::Recurrence::default(),
            })
        }
    }
}

/// How far a debt is: instalments when the plan has them, the paid share of the
/// amount otherwise. A debt always shows its bar.
fn debt_progress(kind: MoneyKind, item: &MoneyItem) -> Option<(i64, String, bool)> {
    if kind != MoneyKind::Debt {
        return None;
    }
    let debts = DEBTS();
    let plan = debts.debts.iter().find(|debt| debt.id == item.id)?;
    let can_pay = plan.remaining_amount > Decimal::ZERO;

    if let Some((paid, total)) = plan.installment() {
        let percent = if total == 0 {
            0
        } else {
            i64::from(paid.saturating_sub(1)) * 100 / i64::from(total)
        };
        return Some((percent, format!("Payment {paid} of {total}"), can_pay));
    }

    let total: f64 = plan.total_amount.try_into().ok()?;
    let remaining: f64 = plan.remaining_amount.try_into().ok()?;
    if total <= 0.0 {
        return None;
    }
    let paid = plan.paid_amount;
    let paid_value: f64 = paid.try_into().unwrap_or(total - remaining);
    let percent = ((paid_value / total) * 100.0).round().clamp(0.0, 100.0) as i64;
    Some((percent, format!("Paid {percent}%"), can_pay))
}

/// What the current filters show, as (id, kind).
fn visible_kinds_for(kind: MoneyKind, needle: &str, inactive_only: bool) -> Vec<(Uuid, MoneyKind)> {
    items(chrono::Local::now().date_naive())
        .into_iter()
        .filter(|item| kind.matches(item.kind))
        .filter(|item| item.active != inactive_only)
        .filter(|item| needle.is_empty() || item.name.to_lowercase().contains(needle))
        .map(|item| (item.id, item.kind))
        .collect()
}

/// The selection as (id, kind), so each change knows which endpoint to call.
fn chosen_items(selected: &HashSet<Uuid>, kinds: &[(Uuid, MoneyKind)]) -> Vec<(Uuid, MoneyKind)> {
    kinds
        .iter()
        .filter(|(id, _)| selected.contains(id))
        .copied()
        .collect()
}

/// Runs one change over every selected item and reloads the three lists.
async fn apply_to_selection(chosen: Vec<(Uuid, MoneyKind)>, field: BulkField, value: Uuid) {
    for (id, kind) in chosen {
        match kind {
            MoneyKind::Subscription | MoneyKind::Budget => {
                let req = crate::models::subscription::UpdateSubscriptionRequest {
                    account_id: (field == BulkField::Account).then_some(value),
                    category_id: (field == BulkField::Category).then_some(value),
                    ..Default::default()
                };
                let _ = Storage::update_subscription(&id, &req).await;
            }
            MoneyKind::OneOff => {
                let req = crate::models::transaction::UpdateTransactionRequest {
                    account_id: (field == BulkField::Account).then_some(value),
                    category_id: (field == BulkField::Category).then_some(value),
                    ..Default::default()
                };
                let _ = Storage::update_transaction(&id, &req).await;
            }
            MoneyKind::DebtPayment | MoneyKind::All => continue,
            MoneyKind::Debt => {
                let req = crate::models::debt::UpdateDebtRequest {
                    account_id: (field == BulkField::Account).then_some(value),
                    category_id: (field == BulkField::Category).then_some(value),
                    ..Default::default()
                };
                let _ = Storage::update_debt(&id, &req).await;
            }
        }
    }
    reload_money().await;
}

/// Returns the items that changed so unsuccessful updates can be retried.
async fn set_active_for_selection(chosen: Vec<(Uuid, MoneyKind)>, active: bool) -> HashSet<Uuid> {
    let mut changed = HashSet::new();
    let mut failed = false;
    let mut unconfirmed = false;
    let mut one_off_changed = false;
    for (id, kind) in chosen {
        let result = match kind {
            MoneyKind::Subscription | MoneyKind::Budget => Storage::update_subscription(
                &id,
                &crate::models::subscription::UpdateSubscriptionRequest {
                    is_active: Some(active),
                    ..Default::default()
                },
            )
            .await
            .map(|_| ()),
            MoneyKind::Debt => Storage::update_debt(
                &id,
                &crate::models::debt::UpdateDebtRequest {
                    is_active: Some(active),
                    ..Default::default()
                },
            )
            .await
            .map(|_| ()),
            MoneyKind::OneOff => {
                match Storage::update_transaction(
                    &id,
                    &crate::models::transaction::UpdateTransactionRequest {
                        is_paused: Some(!active),
                        ..Default::default()
                    },
                )
                .await
                {
                    Ok(payment) if payment.is_paused == active => {
                        // Older servers accept the update but ignore the pause field.
                        unconfirmed = true;
                        continue;
                    }
                    Ok(payment) => {
                        if let Some(item) = TRANSACTIONS
                            .write()
                            .transactions
                            .iter_mut()
                            .find(|item| item.id == id)
                        {
                            *item = payment;
                        }
                        one_off_changed = true;
                        Ok(())
                    }
                    Err(error) => Err(error),
                }
            }
            MoneyKind::DebtPayment | MoneyKind::All => continue,
        };
        if result.is_ok() {
            changed.insert(id);
        } else {
            failed = true;
        }
    }
    reload_money().await;
    if unconfirmed {
        crate::components::toast::TOAST.write().error("The server did not save the one-off payment status. Check that the server is up to date.");
    } else if failed {
        crate::components::toast::TOAST
            .write()
            .error("Could not change the status of some items.");
    } else if one_off_changed {
        crate::components::toast::TOAST.write().success(if active {
            "One-off payments resumed."
        } else {
            "One-off payments paused."
        });
    }
    changed
}

async fn delete_selection(chosen: Vec<(Uuid, MoneyKind)>) {
    for (id, kind) in chosen {
        match kind {
            MoneyKind::Subscription | MoneyKind::Budget => {
                let _ = Storage::delete_subscription(&id).await;
            }
            MoneyKind::OneOff => {
                let _ = Storage::delete_transaction(&id).await;
            }
            MoneyKind::Debt => {
                let _ = Storage::delete_debt(&id).await;
            }
            MoneyKind::DebtPayment | MoneyKind::All => {}
        }
    }
    reload_money().await;
}

pub(crate) async fn reload_money() {
    let (subscriptions, payments, debts) = futures_util::join!(
        Storage::list_subscriptions(),
        Storage::list_transactions(),
        Storage::list_debts(),
    );
    match subscriptions {
        Ok(data) => SUBSCRIPTIONS.write().set_data(data),
        Err(error) => SUBSCRIPTIONS.write().set_error(error.to_string()),
    }
    match payments {
        Ok(data) => TRANSACTIONS.write().set_data(data),
        Err(error) => TRANSACTIONS.write().set_error(error.to_string()),
    }
    match debts {
        Ok(data) => DEBTS.write().set_data(data),
        Err(error) => DEBTS.write().set_error(error.to_string()),
    }
}

/// Desktop entry point for the payment creation menu, shared with Dashboard.
#[component]
pub(crate) fn AddPaymentButton(mut open: Signal<bool>) -> Element {
    rsx! {
        Button {
            variant: ButtonVariant::Primary,
            size: ButtonSize::Lg,
            radius: ButtonRadius::Xl,
            class: "hidden min-[900px]:inline-flex".to_string(),
            aria_label: Some("Add payment".to_string()),
            aria_expanded: Some(open().to_string()),
            onclick: move |_| open.toggle(),
            Plus { size: 20 }
            "Add payment"
            ChevronDown { size: 14 }
        }
    }
}

#[component]
pub fn MoneyPage() -> Element {
    let mut filter = use_signal(|| MoneyKind::All);

    let mut inactive_only = use_signal(|| false);
    let mut selecting = use_signal(|| false);
    let mut selected = use_signal(HashSet::<Uuid>::new);
    let mut bulk_field = use_signal(|| None::<BulkField>);
    let mut bulk_value = use_signal(String::new);
    let mut confirm_delete = use_signal(|| false);
    let mut delete_one = use_signal(|| None::<(Uuid, MoneyKind)>);
    let mut busy = use_signal(|| false);
    let mut add_open = use_signal(|| false);
    crate::state::back::use_closes_on_back("add payment", add_open(), move || add_open.set(false));
    let (stored_sort, stored_descending) = use_hook(|| {
        MoneySort::from_stored(
            crate::state::device_preferences::device(SORT_FIELD_KEY).as_deref(),
            crate::state::device_preferences::device(SORT_DESCENDING_KEY).as_deref(),
        )
    });
    let mut sort = use_signal(move || stored_sort);
    let mut sort_descending = use_signal(move || stored_descending);
    let mut sort_open = use_signal(|| false);
    crate::state::back::use_closes_on_back("sort", sort_open(), move || sort_open.set(false));
    let mut as_list = use_signal(|| false);
    let mut pay_for = use_signal(|| None::<Uuid>);
    let mut edit_target = use_signal(|| None::<crate::components::entity_dialog::EditTarget>);
    let mut history_for = use_signal(|| None::<Uuid>);
    let mut history_rows = use_signal(Vec::<crate::models::debt::DebtPayment>::new);
    let mut pay_amount = use_signal(String::new);
    let mut pay_date = use_signal(|| chrono::Local::now().date_naive().to_string());
    let mut pay_error = use_signal(String::new);

    // The create button in the bar asks for a kind and comes here.
    use_effect(move || {
        let Some(intent) = crate::state::create_intent::CREATE_INTENT() else {
            return;
        };
        let kind = match intent {
            crate::state::create_intent::CreateIntent::Subscription => EditKind::Subscription,
            crate::state::create_intent::CreateIntent::Budget => EditKind::Budget,
            crate::state::create_intent::CreateIntent::Transaction => EditKind::OneOff,
            crate::state::create_intent::CreateIntent::Debt => EditKind::Debt,
        };
        *crate::state::create_intent::CREATE_INTENT.write() = None;
        edit_target.set(Some(blank_target(kind)));
    });

    // Opened straight from a URL, show placeholders rather than a false empty state.
    let mut first_load = use_signal(|| true);
    use_future(move || async move {
        let lists = [
            (
                SUBSCRIPTIONS().subscriptions.is_empty(),
                SUBSCRIPTIONS().is_loading,
            ),
            (
                TRANSACTIONS().transactions.is_empty(),
                TRANSACTIONS().is_loading,
            ),
            (DEBTS().debts.is_empty(), DEBTS().is_loading),
        ];
        if lists.iter().any(|(empty, loading)| *empty && !loading) {
            reload_money().await;
        }
        first_load.set(false);
        // The editor names accounts and categories, so they have to be here.
        if ACCOUNTS().accounts.is_empty()
            && let Ok(data) = Storage::list_accounts().await
        {
            ACCOUNTS.write().set_data(data);
        }
        if CATEGORIES().categories.is_empty()
            && let Ok(data) = Storage::list_categories().await
        {
            CATEGORIES.write().set_data(data);
        }
    });
    let needle = MONEY_SEARCH().trim().to_lowercase();
    let kind = filter();
    let today = chrono::Local::now().date_naive();
    let all = items(today);
    // The pills count what the current view shows, not both views at once.
    let counts = MoneyKind::ALL.map(|wanted| {
        all.iter()
            .filter(|item| item.active != inactive_only())
            .filter(|item| wanted.matches(item.kind))
            .count()
    });
    let debt_payment_count = all
        .iter()
        .filter(|item| item.active != inactive_only())
        .filter(|item| item.kind == MoneyKind::DebtPayment)
        .count();
    // The payments of each debt, newest last, for the deck under its card.
    let mut payments_by_debt: std::collections::HashMap<Uuid, Vec<MoneyItem>> =
        std::collections::HashMap::new();
    for item in all
        .iter()
        .filter(|item| item.kind == MoneyKind::DebtPayment && item.active && item.debt_id.is_some())
    {
        payments_by_debt
            .entry(item.debt_id.unwrap_or_default())
            .or_default()
            .push(item.clone());
    }
    for rows in payments_by_debt.values_mut() {
        rows.sort_by_key(|row| row.date);
    }
    let mut expanded_debts = use_signal(std::collections::HashSet::<Uuid>::new);
    let mut visible: Vec<MoneyItem> = all
        .into_iter()
        .filter(|item| kind.matches(item.kind))
        .filter(|item| !needle.is_empty() || item.active != inactive_only())
        .filter(|item| needle.is_empty() || item.name.to_lowercase().contains(&needle))
        .collect();
    let descending = sort_descending();
    let upcoming_from = (!inactive_only() && !descending).then_some(today);
    let order = sort();
    visible.sort_by(|a, b| compare(a, b, order, upcoming_from));
    if descending {
        visible.reverse();
    }

    // One copy of the needle per handler that needs it.
    let pausable_selection: Vec<_> = visible
        .iter()
        .filter(|item| item.can_toggle() && selected.read().contains(&item.id))
        .map(|item| (item.id, item.kind))
        .collect();
    let has_pausable_selection = !pausable_selection.is_empty();
    let change_selection_status = Callback::new(move |active: bool| {
        let chosen = pausable_selection.clone();
        busy.set(true);
        spawn(async move {
            let changed = set_active_for_selection(chosen, active).await;
            selected.write().retain(|id| !changed.contains(id));
            busy.set(false);
        });
    });
    let needle_all = needle.clone();
    let needle_all_for_all = needle.clone();
    let needle_dialog = needle.clone();
    let needle_sheet_account = needle.clone();
    let needle_sheet_category = needle.clone();
    let debt_view = matches!(filter(), MoneyKind::Debt | MoneyKind::DebtPayment);
    let payments_pill_class = if debt_view {
        "max-w-[220px] overflow-hidden opacity-100 transition-all duration-200 ease-out"
    } else {
        "max-w-0 overflow-hidden opacity-0 transition-all duration-200 ease-in"
    };
    let desktop_list = if as_list() {
        "min-[900px]:!grid-cols-1 min-[900px]:gap-2"
    } else {
        ""
    };

    rsx! {
        PageLayout {
            title: "Money".to_string(),
            subtitle: "Subscriptions, one-off payments and debts in one place.".to_string(),
            actions: rsx! {
                div { class: "relative shrink-0",
                    AddPaymentButton { open: add_open }
                    if add_open() {
                        div { class: "fixed inset-0 z-20", onclick: move |_| add_open.set(false) }
                        div { class: "absolute right-0 top-full z-30 mt-2 w-44 overflow-hidden rounded-xl border border-border/60 bg-card shadow-xl",
                            for kind in [EditKind::Subscription, EditKind::Budget, EditKind::OneOff, EditKind::Debt] {
                                button {
                                    key: "{kind.label()}",
                                    r#type: "button",
                                    aria_label: kind.label().to_string(),
                                    class: "block w-full px-3 py-2 text-left text-sm transition-colors hover:bg-muted",
                                    onclick: move |_| {
                                        edit_target.set(Some(blank_target(kind)));
                                        add_open.set(false);
                                    },
                                    {kind.label()}
                                }
                            }
                        }
                    }
                }
            },

            div { class: "flex flex-nowrap items-center gap-2",
                div { class: "min-w-0 flex-1",
                    ScrollFade {
                        // Any active filter can be cleared back to All.
                        if filter() != MoneyKind::All {
                            button {
                                r#type: "button",
                                aria_label: "Clear the filter".to_string(),
                                class: "inline-flex h-9 w-9 shrink-0 items-center justify-center rounded-full border border-border/60 text-muted-foreground transition-colors hover:text-foreground",
                                onclick: move |_| filter.set(MoneyKind::All),
                                X { size: 16 }
                            }
                        }
                        for (option, count) in MoneyKind::ALL.into_iter().zip(counts) {
                            if !matches!(filter(), MoneyKind::Debt | MoneyKind::DebtPayment)
                                || option == MoneyKind::Debt
                            {
                            button {
                                key: "{option:?}",
                                r#type: "button",
                                class: format!(
                                    "{} {} {}",
                                    if filter() == option || (option == MoneyKind::Debt && filter() == MoneyKind::DebtPayment) {
                                        "inline-flex h-9 shrink-0 items-center gap-2 whitespace-nowrap rounded-full border border-primary/40 bg-primary/10 px-4 text-sm font-medium text-foreground"
                                    } else {
                                        "inline-flex h-9 shrink-0 items-center gap-2 whitespace-nowrap rounded-full border border-border/60 px-4 text-sm text-muted-foreground transition-colors hover:text-foreground"
                                    },
                                    if option == MoneyKind::Debt {
                                        "relative z-10"
                                    } else {
                                        ""
                                    },
                                    if option == MoneyKind::Debt && debt_view {
                                        "px-3 text-xs"
                                    } else {
                                        ""
                                    }
                                ),
                                aria_label: format!("{} {count}", option.label()),
                                onclick: move |_| {
                                    filter.set(option);
                                },
                                {option.label()}
                                span { class: "text-xs tabular-nums text-muted-foreground", "{count}" }
                            }
                            }
                        }
                        // A second pill slides out of Debts, the way a nested
                        // menu unfolds: only while a debt view is open.
                        div {
                            class: payments_pill_class,
                            button {
                                r#type: "button",
                                aria_label: format!("Payments {debt_payment_count}"),
                                class: if filter() == MoneyKind::DebtPayment {
                                    "-ml-3 inline-flex h-9 shrink-0 items-center gap-2 whitespace-nowrap rounded-full border border-l-0 border-primary/40 bg-primary/10 px-3 text-xs font-medium text-foreground"
                                } else {
                                    "-ml-3 inline-flex h-9 shrink-0 items-center gap-2 whitespace-nowrap rounded-full border border-l-0 border-border/60 px-3 text-xs text-muted-foreground transition-colors hover:text-foreground"
                                },
                                onclick: move |_| filter.set(MoneyKind::DebtPayment),
                                "Payments"
                                span { class: "text-xs tabular-nums text-muted-foreground", "{debt_payment_count}" }
                            }
                        }
                    }
                }
                button {
                    r#type: "button",
                    aria_label: if inactive_only() { "Show everything" } else { "Show only what has stopped" },
                    class: if inactive_only() {
                        "ml-auto inline-flex h-9 w-9 items-center justify-center rounded-full border border-primary/40 bg-primary/10 text-foreground"
                    } else {
                        "ml-auto inline-flex h-9 w-9 items-center justify-center rounded-full border border-border/60 text-muted-foreground transition-colors hover:text-foreground"
                    },
                    onclick: move |_| inactive_only.toggle(),
                    if inactive_only() {
                        EyeOff { size: 16 }
                    } else {
                        Eye { size: 16 }
                    }
                }
                IconButton {
                    label: (if selecting() { "Done selecting" } else { "Select" }).to_string(),
                    variant: if selecting() { ButtonVariant::Primary } else { ButtonVariant::Outline },
                    size: ButtonSize::Icon,
                    onclick: move |_| {
                        selecting.toggle();
                        if !selecting() {
                            selected.write().clear();
                        }
                    },
                    if selecting() { SquareCheckBig { size: 16 } } else { SquareCheck { size: 16 } }
                }
                div {
                    class: "relative",
                    onkeydown: move |event| {
                        if event.key() == Key::Escape {
                            sort_open.set(false);
                        }
                    },
                    IconButton {
                        label: "Sort".to_string(),
                        variant: ButtonVariant::Outline,
                        size: ButtonSize::Icon,
                        onclick: move |_| sort_open.toggle(),
                        ArrowDownUp { size: 16 }
                    }
                    if sort_open() {
                        div { class: "fixed inset-0 z-40 bg-background/60 min-[900px]:bg-transparent",
                            onclick: move |_| sort_open.set(false),
                        }
                        div {
                            role: "dialog",
                            aria_label: "Sort by",
                            class: "fixed inset-x-0 bottom-0 z-50 flex max-h-dvh flex-col gap-1.5 overflow-y-auto rounded-t-2xl border border-border bg-card px-4 pt-4 pb-[calc(24px+env(safe-area-inset-bottom))] shadow-xl min-[900px]:absolute min-[900px]:inset-x-auto min-[900px]:bottom-auto min-[900px]:right-0 min-[900px]:top-[calc(100%+4px)] min-[900px]:w-[210px] min-[900px]:gap-0.5 min-[900px]:rounded-lg min-[900px]:p-2",
                            div { class: "flex items-center justify-between pb-1.5 min-[900px]:pb-0",
                                h2 { class: "text-lg font-bold min-[900px]:text-xs min-[900px]:font-medium min-[900px]:text-muted-foreground", "Sort by" }
                                button {
                                    r#type: "button",
                                    aria_label: "Close sort".to_string(),
                                    class: "inline-flex h-9 w-9 items-center justify-center rounded-lg bg-muted/40 text-muted-foreground min-[900px]:hidden",
                                    onclick: move |_| sort_open.set(false),
                                    X { size: 16 }
                                }
                            }
                            for option in MoneySort::ALL {
                                button {
                                    key: "{option.key()}",
                                    r#type: "button",
                                    aria_label: option.label().to_string(),
                                    aria_pressed: sort() == option,
                                    class: if sort() == option {
                                        "flex h-12 shrink-0 items-center justify-between rounded-[10px] bg-primary/10 px-3.5 text-[15px] font-medium text-primary min-[900px]:h-[34px] min-[900px]:rounded-md min-[900px]:px-2.5 min-[900px]:text-[13px]"
                                    } else {
                                        "flex h-12 shrink-0 items-center justify-between rounded-[10px] bg-muted/25 px-3.5 text-[15px] font-medium text-foreground hover:bg-muted min-[900px]:h-[34px] min-[900px]:rounded-md min-[900px]:bg-transparent min-[900px]:px-2.5 min-[900px]:text-[13px]"
                                    },
                                    onclick: move |_| {
                                        sort.set(option);
                                        option.save(sort_descending());
                                    },
                                    {option.label()}
                                    if sort() == option { Check { size: 16 } }
                                }
                            }
                            button {
                                r#type: "button",
                                aria_label: "Direction".to_string(),
                                class: "flex h-12 shrink-0 items-center justify-between rounded-[10px] border border-border px-3.5 text-[15px] font-medium min-[900px]:h-8 min-[900px]:rounded-lg min-[900px]:px-3 min-[900px]:text-sm",
                                onclick: move |_| {
                                    sort_descending.toggle();
                                    sort().save(sort_descending());
                                },
                                if sort_descending() { "Descending" } else { "Ascending" }
                                ChevronDown { size: 16, class: if sort_descending() { "" } else { "rotate-180" } }
                            }
                            button {
                                r#type: "button",
                                class: "mt-1 flex h-12 shrink-0 items-center justify-center rounded-[10px] border border-border text-[15px] font-medium min-[900px]:hidden",
                                onclick: move |_| sort_open.set(false),
                                "Close"
                            }
                        }
                    }
                }
                // A phone only has the grid, so it never offers the list.
                div { class: "hidden items-center gap-1 min-[900px]:flex", role: "group", aria_label: "Money layout",
                    for (list_view, label) in [(false, "Grid view"), (true, "List view")] {
                        Button {
                            key: "{label}",
                            variant: if as_list() == list_view { ButtonVariant::Primary } else { ButtonVariant::Outline },
                            size: ButtonSize::Icon,
                            radius: ButtonRadius::Lg,
                            aria_label: Some(label.to_string()),
                            aria_pressed: Some((as_list() == list_view).to_string()),
                            title: Some(label.to_string()),
                            onclick: move |_| as_list.set(list_view),
                            if list_view { List { size: 16 } } else { LayoutGrid { size: 16 } }
                        }
                    }
                }

            }

            if selecting() {
                div {
                    class: "sticky top-[4.25rem] z-30 flex flex-wrap items-center gap-2 rounded-[14px] border border-primary/40 bg-card/95 px-3 py-2 shadow-lg backdrop-blur",
                    role: "status",
                    aria_live: "polite",
                    span { class: "inline-flex h-6 min-w-6 items-center justify-center rounded-full bg-primary px-2 text-xs font-semibold text-primary-foreground tabular-nums",
                        {selected().len().to_string()}
                    }
                    button {
                        r#type: "button",
                        disabled: busy(),
                        class: "inline-flex items-center gap-1.5 rounded-lg border border-border/60 px-3 py-1.5 text-xs font-medium transition-colors hover:bg-muted disabled:opacity-50",
                        aria_label: "Account".to_string(),
                        onclick: move |_| bulk_field.set(Some(BulkField::Account)),
                        Wallet { size: 15 }
                    }
                    button {
                        r#type: "button",
                        disabled: busy(),
                        class: "inline-flex items-center gap-1.5 rounded-lg border border-border/60 px-3 py-1.5 text-xs font-medium transition-colors hover:bg-muted disabled:opacity-50",
                        aria_label: "Category".to_string(),
                        onclick: move |_| bulk_field.set(Some(BulkField::Category)),
                        Tag { size: 15 }
                    }
                    button {
                        r#type: "button",
                        disabled: busy() || !has_pausable_selection,
                        aria_label: "Pause selected items".to_string(),
                        class: "inline-flex items-center gap-1.5 rounded-lg border border-border/60 px-3 py-1.5 text-xs font-medium transition-colors hover:bg-muted disabled:opacity-50",
                        onclick: move |_| {
                            change_selection_status.call(false);
                        },
                        Pause { size: 15 }
                    }
                    button {
                        r#type: "button",
                        disabled: busy() || !has_pausable_selection,
                        aria_label: "Reactivate selected items".to_string(),
                        class: "inline-flex items-center gap-1.5 rounded-lg border border-border/60 px-3 py-1.5 text-xs font-medium transition-colors hover:bg-muted disabled:opacity-50",
                        onclick: move |_| {
                            change_selection_status.call(true);
                        },
                        Play { size: 15 }
                    }
                    button {
                        r#type: "button",
                        disabled: busy(),
                        aria_label: "Delete selected items".to_string(),
                        class: "inline-flex items-center gap-1.5 rounded-lg border border-destructive/40 bg-destructive/10 px-3 py-1.5 text-xs font-medium text-destructive transition-colors hover:bg-destructive/15 disabled:opacity-50",
                        onclick: move |_| confirm_delete.set(true),
                        Trash { size: 15 }
                    }
                    button {
                        r#type: "button",
                        class: "rounded-lg px-2 py-1.5 text-xs font-medium text-muted-foreground transition-colors hover:text-foreground",
                        onclick: move |_| {
                            let ids: Vec<Uuid> = visible_kinds_for(filter(), &needle_dialog, inactive_only())
                                .into_iter()
                                .map(|(id, _)| id)
                                .collect();
                            let mut chosen = selected.write();
                            if chosen.len() == ids.len() {
                                chosen.clear();
                            } else {
                                chosen.clear();
                                chosen.extend(ids);
                            }
                        },
                        "Select all"
                    }
                    button {
                        r#type: "button",
                        class: "rounded-lg px-2 py-1.5 text-xs font-medium text-muted-foreground transition-colors hover:text-foreground",
                        onclick: move |_| {
                            let ids: Vec<Uuid> = visible_kinds_for(filter(), &needle_all_for_all.clone(), inactive_only())
                                .into_iter()
                                .map(|(id, _)| id)
                                .collect();
                            let mut chosen = selected.write();
                            if chosen.len() == ids.len() {
                                chosen.clear();
                            } else {
                                chosen.clear();
                                chosen.extend(ids);
                            }
                        },
                        "Select all"
                    }
                    IconButton {
                        label: "Clear selection".to_string(),
                        variant: ButtonVariant::Ghost,
                        size: ButtonSize::Icon,
                        class: "ml-auto text-muted-foreground".to_string(),
                        onclick: move |_| {
                            selected.write().clear();
                            selecting.set(false);
                        },
                        X { size: 14 }
                    }
                }
            }

            if first_load() && visible.is_empty() {
                div { class: "grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 {desktop_list}", aria_busy: "true",
                    for _ in 0..4 {
                        if as_list() {
                            div { class: "hidden min-[900px]:block",
                                crate::components::skeleton::SubscriptionListSkeleton {}
                            }
                        }
                        div { class: if as_list() { "min-[900px]:hidden" } else { "" },
                            crate::components::skeleton::SubscriptionCardSkeleton {}
                        }
                    }
                }
            } else if visible.is_empty() {
                EmptyState {
                    title: "Nothing here yet".to_string(),
                    description: "Add a subscription, a debt or a one-off payment to see it here.".to_string(),
                }
            } else {
                div {
                    class: "grid gap-4 grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 {desktop_list}",
                    for item in visible {
                        {
                            let accounts = ACCOUNTS();
                            let account = accounts.get_by_id(&item.account_id);
                            let (account_color, account_icon, account_name) = account
                                .map(|account| {
                                    (
                                        account.color.clone().unwrap_or_else(|| "#6b7280".to_string()),
                                        account.icon.clone().unwrap_or_else(|| "Tag".to_string()),
                                        account.name.clone(),
                                    )
                                })
                                .unwrap_or_else(|| {
                                    ("#6b7280".to_string(), "Tag".to_string(), "No account".to_string())
                                });
                            let category = CATEGORIES()
                                .get_by_id(&item.category_id)
                                .filter(|category| !category.is_system)
                                .map(|category| {
                                    (
                                        category.color.clone().unwrap_or_else(|| "#6b7280".to_string()),
                                        category.icon.clone().unwrap_or_else(|| "Tag".to_string()),
                                        category.name.clone(),
                                    )
                                });
                            let id = item.id;
                            let kind = item.kind;
                            let name = item.name.clone();
                            let toggle_active = item.enabled;
                            let deck: Vec<MoneyItem> = if kind == MoneyKind::Debt {
                                payments_by_debt.get(&id).cloned().unwrap_or_default()
                            } else {
                                Vec::new()
                            };
                            let open = expanded_debts().contains(&id);
                            let deck_count = deck.len();
                            rsx! {
                                div { class: "flex flex-col gap-2",
                                MoneyCard {
                                    key: "{item.id}",
                                    id: item.id.to_string(),
                                    name: name.clone(),
                                    surface_class: item.surface_class(today),
                                    list_view: as_list(),
                                    logo_url: item.logo_url.clone(),
                                    kind_label: Some(item.kind_label()),
                                    status_label: item.status_label().to_string(),
                                    paid: item.status_label() == "Paid",
                                    is_active: item.active,
                                    finalized: item.finished,
                                    next_text: item.payment_detail(),
                                    schedule_progress: item.schedule_progress,
                                    amount: item.primary_amount(),
                                    amount_note: item.amount_note(),
                                    currency: item.currency.clone(),
                                    account_color: account_color,
                                    account_icon: account_icon,
                                    account_name: account_name,
                                    category: category,
                                    notes: item.notes.clone(),
                                    selection_mode: selecting(),
                                    selected: selected().contains(&item.id),
                                    can_toggle: item.can_toggle(),
                                    toggle_active,
                                    progress: debt_progress(kind, &item).map(|(percent, _, _)| percent),
                                    can_pay: debt_progress(kind, &item)
                                        .map(|(_, _, can_pay)| can_pay)
                                        .unwrap_or(false),
                                    can_history: item.can_history(),
                                    expanded: open,
                                    payment_count: deck_count,
                                    on_expand: move |_| {
                                        let mut open = expanded_debts.write();
                                        if !open.remove(&id) {
                                            open.insert(id);
                                        }
                                    },
                                    on_duplicate: move |_| {
                                        if let Some(record) = edit_target_for(kind, id) {
                                            let mut copy = record;
                                            copy.id = None;
                                            copy.name = format!("{} (copia)", copy.name);
                                            edit_target.set(Some(copy));
                                        }
                                    },
                                    on_history: {
                                        let debt = item.history_debt();
                                        move |_| {
                                            let mut rows = history_rows;
                                            let Some(debt) = debt else { return };
                                            history_for.set(Some(debt));
                                            rows.set(Vec::new());
                                            spawn(async move {
                                                if let Ok(payments) =
                                                    Storage::list_debt_payments(&debt).await
                                                {
                                                    rows.set(payments);
                                                }
                                            });
                                        }
                                    },
                                    on_pay: {
                                        let id = item.id;
                                        move |_| {
                                            pay_amount.set(String::new());
                                            pay_date.set(chrono::Local::now().date_naive().to_string());
                                            pay_error.set(String::new());
                                            pay_for.set(Some(id));
                                        }
                                    },
                                    on_select: move |_| {
                                        let mut chosen = selected.write();
                                        if !chosen.remove(&id) {
                                            chosen.insert(id);
                                        }
                                    },
                                    on_notes: move |_| {
                                        if let Some(record) = edit_target_for(kind, id) {
                                            edit_target.set(Some(record));
                                        }
                                    },
                                    on_toggle: move |_| {
                                        spawn(async move {
                                            set_active_for_selection(vec![(id, kind)], !toggle_active).await;
                                        });
                                    },
                                    on_edit: move |_| {
                                        let record = edit_target_for(kind, id);
                                        edit_target.set(record);
                                    },
                                    on_delete: move |_| {
                                        delete_one.set(Some((id, kind)));
                                        confirm_delete.set(true);
                                    },
                                }
                                // The debt's payments sit in a deck under its card.
                                if kind == MoneyKind::Debt && open && !deck.is_empty() {
                                    div { class: "rounded-xl border border-border/40 bg-muted/20 p-2",
                                        div { class: "flex flex-col gap-1",
                                            for payment in deck.iter() {
                                                div {
                                                    key: "{payment.id}",
                                                    class: "flex items-center justify-between gap-2 rounded-lg bg-card/60 px-2.5 py-1.5",
                                                    div { class: "flex min-w-0 items-center gap-2",
                                                        span { class: "shrink-0 text-[11px] text-muted-foreground",
                                                            {format_display_date(&payment.date)}
                                                        }
                                                        span { class: "truncate text-xs", {payment.name.clone()} }
                                                    }
                                                    span { class: "shrink-0 text-xs font-semibold tabular-nums",
                                                        {format_currency(payment.amount, &payment.currency)}
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                                }
                            }
                        }
                    }
                }
            }

            Dialog {
                open: bulk_field().is_some(),
                on_close: move |_| {
                    bulk_field.set(None);
                    bulk_value.set(String::new());
                },
                title: match bulk_field() {
                    Some(BulkField::Account) => "Set account",
                    Some(BulkField::Category) => "Set category",
                    None => "Choose",
                }
                .to_string(),
                sheet: true,
                // The sheet lists the choices as rows, the way the design's
                // pickers do, instead of asking twice through a select.
                div { class: "max-h-[55vh] space-y-1 overflow-y-auto",
                    match bulk_field() {
                        Some(BulkField::Account) => rsx! {
                            for account in ACCOUNTS().accounts {
                                button {
                                    key: "{account.id}",
                                    r#type: "button",
                                    aria_label: account.name.clone(),
                                    class: "flex w-full items-center gap-3 rounded-lg px-3 py-2.5 text-left text-sm transition-colors hover:bg-muted",
                                    onclick: {
                                        let id = account.id;
                                        let needle = needle_sheet_account.clone();
                                        move |_| {
                                            let Some(field) = bulk_field() else { return; };
                                            let chosen = chosen_items(
                                                &selected(),
                                                &visible_kinds_for(filter(), &needle, inactive_only()),
                                            );
                                            if chosen.is_empty() { return; }
                                            busy.set(true);
                                            spawn(async move {
                                                apply_to_selection(chosen, field, id).await;
                                                busy.set(false);
                                                bulk_field.set(None);
                                                selected.write().clear();
                                            });
                                        }
                                    },
                                    span { class: "flex h-8 w-8 items-center justify-center rounded-lg bg-muted text-muted-foreground",
                                                                                {icon_display(&account.icon.clone().unwrap_or_else(|| "Wallet".to_string()))}
                                    }
                                    {account.name.clone()}
                                }
                            }
                        },
                        _ => rsx! {
                            for category in CATEGORIES().categories.iter().filter(|category| !category.is_system) {
                                button {
                                    key: "{category.id}",
                                    r#type: "button",
                                    aria_label: category.name.clone(),
                                    class: "flex w-full items-center gap-3 rounded-lg px-3 py-2.5 text-left text-sm transition-colors hover:bg-muted",
                                    onclick: {
                                        let id = category.id;
                                        let needle = needle_sheet_category.clone();
                                        move |_| {
                                            let Some(field) = bulk_field() else { return; };
                                            let chosen = chosen_items(
                                                &selected(),
                                                &visible_kinds_for(filter(), &needle, inactive_only()),
                                            );
                                            if chosen.is_empty() { return; }
                                            busy.set(true);
                                            spawn(async move {
                                                apply_to_selection(chosen, field, id).await;
                                                busy.set(false);
                                                bulk_field.set(None);
                                                selected.write().clear();
                                            });
                                        }
                                    },
                                    span { class: "flex h-8 w-8 items-center justify-center rounded-lg bg-muted text-muted-foreground",
                                                                                {icon_display(&category.icon.clone().unwrap_or_else(|| "Tag".to_string()))}
                                    }
                                    {category.name.clone()}
                                }
                            }
                        },
                    }
                }
            }

            Dialog {
                open: history_for().is_some(),
                on_close: move |_| history_for.set(None),
                title: "Payments".to_string(),
                footer: Some(rsx! {
                    Button {
                        variant: ButtonVariant::Primary,
                        size: ButtonSize::Sm,
                        onclick: move |_| {
                            let Some(debt) = history_for() else { return };
                            history_for.set(None);
                            pay_amount.set(String::new());
                            pay_date.set(chrono::Local::now().date_naive().to_string());
                            pay_error.set(String::new());
                            pay_for.set(Some(debt));
                        },
                        "Add payment"
                    }
                }),
                div { class: "space-y-2",
                    if history_rows().is_empty() {
                        p { class: "text-sm text-muted-foreground", "No payments yet." }
                    } else {
                        for payment in history_rows() {
                            {
                                let currency = DEBTS()
                                    .debts
                                    .iter()
                                    .find(|debt| debt.id == payment.debt_id)
                                    .map(|debt| debt.currency.clone())
                                    .unwrap_or_else(|| "EUR".to_string());
                                let payment_id = payment.id;
                                let amount = format_currency(payment.amount, &currency);
                                let day = format_display_date(&payment.paid_on);
                                rsx! {
                                    div {
                                        key: "{payment_id}",
                                        class: "flex items-center justify-between gap-2 rounded-lg border border-border/40 px-3 py-2",
                                        div { class: "min-w-0",
                                            p { class: "text-sm font-semibold", {amount} }
                                            p { class: "text-xs text-muted-foreground", {day} }
                                        }
                                        IconButton {
                                            label: "Delete payment".to_string(),
                                            variant: ButtonVariant::Ghost,
                                            size: ButtonSize::Icon,
                                            class: "text-red-500 hover:bg-red-500/10".to_string(),
                                            onclick: move |_| {
                                                let Some(debt_id) = history_for() else { return; };
                                                spawn(async move {
                                                    if Storage::delete_debt_payment(&debt_id, &payment_id)
                                                        .await
                                                        .is_ok()
                                                        && let Ok(payments) =
                                                            Storage::list_debt_payments(&debt_id).await
                                                    {
                                                        history_rows.set(payments);
                                                    }
                                                    reload_money().await;
                                                });
                                            },
                                            Trash { size: 14 }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            EntityDialog {
                target: edit_target,
                on_saved: move |_| {
                    spawn(async move {
                        reload_money().await;
                    });
                }
            }

            Dialog {
                open: pay_for().is_some(),
                on_close: move |_| pay_for.set(None),
                title: "Record a payment".to_string(),
                footer: Some(rsx! {
                    div { class: "flex justify-end gap-2",
                        Button {
                            variant: ButtonVariant::Outline,
                            size: ButtonSize::Sm,
                            onclick: move |_| pay_for.set(None),
                            "Cancel"
                        }
                        Button {
                            variant: ButtonVariant::Primary,
                            size: ButtonSize::Sm,
                            disabled: busy(),
                            aria_label: Some("Confirm payment".to_string()),
                            onclick: move |_| {
                                let Some(id) = pay_for() else { return; };
                                let Ok(amount) = pay_amount().trim().parse::<Decimal>() else {
                                    pay_error.set("Write an amount".to_string());
                                    return;
                                };
                                if amount <= Decimal::ZERO {
                                    pay_error.set("The amount has to be positive".to_string());
                                    return;
                                }
                                let Ok(paid_on) = pay_date().parse::<NaiveDate>() else {
                                    pay_error.set("Choose the date of the payment".to_string());
                                    return;
                                };
                                busy.set(true);
                                spawn(async move {
                                    let request = crate::models::debt::RecordDebtPaymentRequest {
                                        amount,
                                        paid_on,
                                        note: None,
                                    };
                                    match Storage::record_debt_payment(&id, &request).await {
                                        Ok(_) => {
                                            reload_money().await;
                                            pay_for.set(None);
                                            crate::components::toast::TOAST.write().success(
                                                "Payment recorded. It is now a one-off payment in this month."
                                            );
                                        }
                                        Err(error) => pay_error.set(error.to_string()),
                                    }
                                    busy.set(false);
                                });
                            },
                            "Pay"
                        }
                    }
                }),
                div { class: "space-y-3",
                    p { class: "text-sm text-muted-foreground", "How much of this debt was paid?" }
                    Input {
                        r#type: "text",
                        inputmode: "decimal",
                        placeholder: "0.00",
                        value: pay_amount(),
                        on_input: move |value: String| pay_amount.set(value),
                    }
                    Field { label: "Paid on",
                        DatePicker {
                            value: pay_date(),
                            on_input: move |value: String| pay_date.set(value),
                        }
                    }
                    if !pay_error().is_empty() {
                        p { class: "text-sm text-red-500", {pay_error()} }
                    }
                }
            }

            Dialog {
                open: confirm_delete(),
                on_close: move |_| confirm_delete.set(false),
                title: "Delete the selection",
                footer: Some(rsx! {
                    div { class: "flex justify-end gap-2",
                        Button {
                            variant: ButtonVariant::Outline,
                            size: ButtonSize::Sm,
                            onclick: move |_| confirm_delete.set(false),
                            "Cancel"
                        }
                        Button {
                            variant: ButtonVariant::Destructive,
                            size: ButtonSize::Sm,
                            disabled: busy(),
                            aria_label: Some("Delete the selection".to_string()),
                            onclick: move |_| {
                                let chosen = chosen_items(
                                    &selected(),
                                    &visible_kinds_for(filter(), &needle_all, inactive_only()),
                                );
                                let single = delete_one();
                                busy.set(true);
                                confirm_delete.set(false);
                                spawn(async move {
                                    delete_selection(single.map(|one| vec![one]).unwrap_or(chosen))
                                        .await;
                                    delete_one.set(None);
                                    busy.set(false);
                                    selected.write().clear();
                                });
                            },
                            Trash { size: 15 }
                        }
                    }
                }),
                p { class: "text-sm text-muted-foreground",
                    "This removes the selected items and cannot be undone."
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kind_matches_itself_and_all_matches_everything() {
        assert!(MoneyKind::All.matches(MoneyKind::Debt));
        assert!(MoneyKind::Debt.matches(MoneyKind::Debt));
        assert!(!MoneyKind::Debt.matches(MoneyKind::OneOff));
    }

    fn item(kind: MoneyKind, date: NaiveDate) -> MoneyItem {
        MoneyItem {
            id: Uuid::nil(),
            kind,
            name: String::new(),
            amount: Decimal::ONE,
            next_amount: None,
            currency: "EUR".to_string(),
            date,
            next_date: Some(date),
            schedule_progress: None,
            updated: 0,
            active: true,
            enabled: true,
            logo_url: None,
            account_id: Uuid::nil(),
            category_id: Uuid::nil(),
            notes: String::new(),
            finished: false,
            monthly: None,
            debt_id: None,
        }
    }

    #[test]
    fn an_automatic_debt_leads_with_its_instalment_and_keeps_the_total() {
        let mut automatic = item(
            MoneyKind::Debt,
            NaiveDate::from_ymd_opt(2026, 12, 3).unwrap(),
        );
        automatic.amount = Decimal::from(1000);
        automatic.monthly = Some(Decimal::from(100));

        assert_eq!(automatic.primary_amount(), Decimal::from(100));
        assert_eq!(
            automatic.amount_note().as_deref(),
            Some("Pending €1,000.00")
        );
    }

    #[test]
    fn a_debt_payment_is_its_own_kind_without_a_history_button() {
        let mut payment = item(
            MoneyKind::DebtPayment,
            NaiveDate::from_ymd_opt(2026, 12, 3).unwrap(),
        );
        payment.debt_id = Some(Uuid::new_v4());

        assert_eq!(payment.kind_label(), "Debt payment");
        assert!(!payment.can_history());
        assert!(!payment.can_toggle());
    }

    #[test]
    fn money_surface_only_fades_past_one_offs_that_still_count() {
        let earlier = NaiveDate::from_ymd_opt(2026, 12, 1).expect("December 1");
        let today = NaiveDate::from_ymd_opt(2026, 12, 3).expect("December 3");
        let mut inactive = item(MoneyKind::OneOff, earlier);
        inactive.active = false;
        let items = [
            item(MoneyKind::OneOff, earlier),
            item(MoneyKind::OneOff, today),
            item(MoneyKind::Subscription, earlier),
            inactive,
        ];

        let surfaces = items.map(|item| item.surface_class(today));

        assert_eq!(
            surfaces,
            [
                "bg-card/40 opacity-70",
                "bg-card/80",
                "bg-card/80",
                "bg-card/80"
            ]
        );
    }

    #[test]
    fn ascending_date_sort_puts_current_and_upcoming_charges_before_paid_one_offs() {
        let day = |day| NaiveDate::from_ymd_opt(2026, 12, day).expect("fixed December date");
        let mut items = [
            item(MoneyKind::OneOff, day(1)),
            item(MoneyKind::Subscription, day(5)),
            item(MoneyKind::OneOff, day(3)),
            item(MoneyKind::OneOff, day(2)),
        ];

        let (sort, descending) = MoneySort::from_stored(None, None);
        assert!(!descending, "the default shows the nearest payment first");
        items.sort_by(|a, b| compare(a, b, sort, Some(day(3))));

        assert_eq!(
            items.map(|item| item.date),
            [day(3), day(5), day(1), day(2)]
        );
    }

    #[test]
    fn one_off_payments_are_never_labelled_transactions() {
        assert_eq!(MoneyKind::OneOff.label(), "One-off payments");
    }
}
