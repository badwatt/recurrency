use crate::components::button::{Button, ButtonSize, ButtonVariant};
use crate::components::card::Card;
use crate::components::entity_dialog::EntityDialog;
use crate::components::label_dialog::LabelDialog;
use crate::components::page_layout::PageLayout;
use crate::components::segmented::{SegmentOption, SegmentedControl};
use chrono::{Datelike, Local, NaiveDate};
use dioxus::prelude::*;
use dioxus_icons::lucide::{ChevronDown, ChevronUp};
use rust_decimal::Decimal;
use std::collections::HashMap;
use uuid::Uuid;

use crate::components::ConvertedAmount;
use crate::components::logo_image_with_fallback;
use crate::components::skeleton::DashboardRowSkeleton;
use crate::models::account::Account;
use crate::models::category::Category;
use crate::models::debt::Debt;
use crate::models::subscription::Subscription;
use crate::models::transaction::Transaction;
use crate::pages::money_page::{AddPaymentButton, MoneyKind};
use crate::state::accounts::ACCOUNTS;
use crate::state::auth::AUTH;
use crate::state::categories::CATEGORIES;
use crate::state::debts::DEBTS;
use crate::state::rates::RatesState;
use crate::state::subscriptions::SUBSCRIPTIONS;
use crate::state::transactions::TRANSACTIONS;
use crate::storage::Storage;
use crate::utils::format::format_currency;
use crate::utils::icons::icon_display;
use crate::utils::recurrence::occurrences_between;

// ── Pure helpers (testable without Dioxus) ───────────────────────────────────

/// Convert a subscription amount to its monthly equivalent.
/// Weekly uses 52/12 weeks, matching the reports backend.
pub fn monthly_equivalent(amount: Decimal, frequency: &str) -> Decimal {
    match frequency {
        "daily" => amount * Decimal::from(30),
        "weekly" => amount * Decimal::from_str_exact("4.33").unwrap_or(Decimal::ZERO),
        "monthly" => amount,
        "quarterly" => amount / Decimal::from(3),
        "yearly" => amount / Decimal::from(12),
        _ => amount,
    }
}

/// Days in a month, clamped for leap years.
pub fn days_in_month(year: i32, month: u32) -> u32 {
    let first_next = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    }
    .unwrap_or_else(|| NaiveDate::from_ymd_opt(year, month, 1).unwrap_or_default());
    first_next
        .pred_opt()
        .unwrap_or_else(|| NaiveDate::from_ymd_opt(year, month, 1).unwrap_or_default())
        .day()
}

/// Add months to a date, clamping the day (e.g. Jan 31 + 1 month = Feb 28/29).
pub fn add_months(date: NaiveDate, months: i32) -> NaiveDate {
    let total = date.year() * 12 + date.month() as i32 - 1 + months;
    let year = total.div_euclid(12);
    let month = (total.rem_euclid(12) + 1) as u32;
    let day = date.day().min(days_in_month(year, month));
    NaiveDate::from_ymd_opt(year, month, day).unwrap_or(date)
}

fn advance_date(date: NaiveDate, frequency: &str) -> NaiveDate {
    match frequency {
        "weekly" => date + chrono::Duration::weeks(1),
        "monthly" => add_months(date, 1),
        "quarterly" => add_months(date, 3),
        "yearly" => add_months(date, 12),
        _ => date + chrono::Duration::days(30),
    }
}

/// Actual subscription charge dates that fall inside the given month.
pub fn billing_dates_in_month(
    next_billing_date: Option<NaiveDate>,
    payment_anchor: NaiveDate,
    frequency: &str,
    year: i32,
    month: u32,
) -> Vec<NaiveDate> {
    let month_start = NaiveDate::from_ymd_opt(year, month, 1).unwrap_or_default();
    let month_end =
        NaiveDate::from_ymd_opt(year, month, days_in_month(year, month)).unwrap_or_default();

    let mut date = next_billing_date.unwrap_or(payment_anchor);
    let mut guard = 0;
    while date < month_start && guard < 1000 {
        date = advance_date(date, frequency);
        guard += 1;
    }

    let mut dates = Vec::new();
    while date <= month_end && guard < 2000 {
        dates.push(date);
        date = advance_date(date, frequency);
        guard += 1;
    }
    dates
}

fn add_months_with_day(date: NaiveDate, months: i32, day: i16) -> NaiveDate {
    let total = date.year() * 12 + date.month() as i32 - 1 + months;
    let year = total.div_euclid(12);
    let month = (total.rem_euclid(12) + 1) as u32;
    let day = (day.max(1) as u32).min(days_in_month(year, month));
    NaiveDate::from_ymd_opt(year, month, day).unwrap_or(date)
}

fn advance_scheduled(
    date: NaiveDate,
    frequency: &str,
    schedule_day: Option<i16>,
    schedule_month: Option<i16>,
) -> NaiveDate {
    match frequency {
        "daily" => date + chrono::Duration::days(1),
        "weekly" => date + chrono::Duration::weeks(1),
        "monthly" => add_months_with_day(date, 1, schedule_day.unwrap_or(date.day() as i16)),
        "quarterly" => add_months_with_day(date, 3, schedule_day.unwrap_or(date.day() as i16)),
        "yearly" => {
            let year = date.year() + 1;
            let month = schedule_month.unwrap_or(date.month() as i16) as u32;
            let day = (schedule_day.unwrap_or(date.day() as i16).max(1) as u32)
                .min(days_in_month(year, month));
            NaiveDate::from_ymd_opt(year, month, day).unwrap_or(date)
        }
        _ => date + chrono::Duration::days(30),
    }
}

fn first_scheduled_on_or_after(
    payment_anchor: NaiveDate,
    frequency: &str,
    schedule_day: Option<i16>,
    schedule_month: Option<i16>,
) -> NaiveDate {
    match frequency {
        "weekly" => {
            let target =
                schedule_day.unwrap_or(payment_anchor.weekday().number_from_monday() as i16);
            let current = payment_anchor.weekday().number_from_monday() as i16;
            payment_anchor + chrono::Duration::days((target - current).rem_euclid(7) as i64)
        }
        "monthly" | "quarterly" => {
            let day = schedule_day.unwrap_or(payment_anchor.day() as i16);
            let candidate = NaiveDate::from_ymd_opt(
                payment_anchor.year(),
                payment_anchor.month(),
                (day.max(1) as u32)
                    .min(days_in_month(payment_anchor.year(), payment_anchor.month())),
            )
            .unwrap_or(payment_anchor);
            if candidate < payment_anchor {
                add_months_with_day(candidate, 1, day)
            } else {
                candidate
            }
        }
        "yearly" => {
            let day = schedule_day.unwrap_or(payment_anchor.day() as i16);
            let month = schedule_month.unwrap_or(payment_anchor.month() as i16) as u32;
            let candidate = NaiveDate::from_ymd_opt(
                payment_anchor.year(),
                month,
                (day.max(1) as u32).min(days_in_month(payment_anchor.year(), month)),
            )
            .unwrap_or(payment_anchor);
            if candidate < payment_anchor {
                let next_year = payment_anchor.year() + 1;
                NaiveDate::from_ymd_opt(
                    next_year,
                    month,
                    (day.max(1) as u32).min(days_in_month(next_year, month)),
                )
                .unwrap_or(payment_anchor)
            } else {
                candidate
            }
        }
        _ => payment_anchor,
    }
}

pub fn first_billing_starts_in_month(
    payment_anchor: NaiveDate,
    frequency: &str,
    schedule_day: Option<i16>,
    schedule_month: Option<i16>,
    year: i32,
    month: u32,
) -> bool {
    let first =
        first_scheduled_on_or_after(payment_anchor, frequency, schedule_day, schedule_month);
    first.year() == year && first.month() == month
}

/// Charge dates including the configured recurrence schedule and end date.
pub fn billing_dates_in_month_scheduled(
    next_billing_date: Option<NaiveDate>,
    frequency: &str,
    schedule_day: Option<i16>,
    schedule_month: Option<i16>,
    end_date: Option<NaiveDate>,
    year: i32,
    month: u32,
) -> Vec<NaiveDate> {
    let month_start = NaiveDate::from_ymd_opt(year, month, 1).unwrap_or_default();
    let month_end =
        NaiveDate::from_ymd_opt(year, month, days_in_month(year, month)).unwrap_or_default();

    let Some(mut date) = next_billing_date else {
        return Vec::new();
    };
    let mut guard = 0;
    while date < month_start && guard < 1000 {
        date = advance_scheduled(date, frequency, schedule_day, schedule_month);
        guard += 1;
    }

    let mut dates = Vec::new();
    while date <= month_end && guard < 2000 {
        if end_date.is_some_and(|end| date >= end) {
            break;
        }
        dates.push(date);
        date = advance_scheduled(date, frequency, schedule_day, schedule_month);
        guard += 1;
    }
    dates
}

#[derive(Debug, Clone, PartialEq)]
pub struct AccountBudget {
    pub account_id: Uuid,
    pub name: String,
    pub color: String,
    pub icon: String,
    pub subscriptions: Decimal,
    pub manual: Decimal,
    pub budget: Decimal,
    pub pending: Decimal,
    pub subscription_count: usize,
    pub manual_count: usize,
    pub pending_count: usize,
}

impl AccountBudget {
    pub fn has_movements(&self) -> bool {
        self.budget > Decimal::ZERO
            || self.pending > Decimal::ZERO
            || self.subscription_count > 0
            || self.manual_count > 0
    }
}

/// Build the monthly transfer plan per account. `today` is injected so the
/// pending calculation is deterministic in tests.
pub fn build_account_budgets(
    accounts: &[Account],
    subscriptions: &[Subscription],
    transactions: &[Transaction],
    today: NaiveDate,
    rates: &RatesState,
) -> Vec<AccountBudget> {
    build_month_budgets(
        accounts,
        subscriptions,
        transactions,
        today.year(),
        today.month(),
        Some(today),
        rates,
    )
}

/// A month with either calculated pending amounts (Calendar) or the exact
/// scheduled charges shown in Dashboard's Upcoming Payments.
#[derive(Clone, Copy)]
struct LedgerMonth<'a> {
    year: i32,
    month: u32,
    pending_from: Option<NaiveDate>,
    upcoming: Option<&'a [UpcomingPayment]>,
}

impl LedgerMonth<'_> {
    fn includes_recorded(&self, date: NaiveDate) -> bool {
        date.year() == self.year
            && date.month() == self.month
            && (self.upcoming.is_none() || self.pending_from.is_none_or(|today| date < today))
    }
}

/// Build the transfer plan for an arbitrary month. `pending_from` is the
/// inclusive cutoff for recurring charges that still need paying.
pub fn build_month_budgets(
    accounts: &[Account],
    subscriptions: &[Subscription],
    transactions: &[Transaction],
    year: i32,
    month: u32,
    pending_from: Option<NaiveDate>,
    rates: &RatesState,
) -> Vec<AccountBudget> {
    account_ledger(
        accounts,
        subscriptions,
        transactions,
        LedgerMonth {
            year,
            month,
            pending_from,
            upcoming: None,
        },
        rates,
    )
}

fn account_ledger(
    accounts: &[Account],
    subscriptions: &[Subscription],
    transactions: &[Transaction],
    period: LedgerMonth<'_>,
    rates: &RatesState,
) -> Vec<AccountBudget> {
    let LedgerMonth {
        year,
        month,
        pending_from,
        upcoming,
    } = period;
    let mut plan: HashMap<Uuid, AccountBudget> = accounts
        .iter()
        .map(|account| {
            (
                account.id,
                AccountBudget {
                    account_id: account.id,
                    name: account.name.clone(),
                    color: account
                        .color
                        .clone()
                        .unwrap_or_else(|| "#6b7280".to_string()),
                    icon: account.icon.clone().unwrap_or_else(|| "Tag".to_string()),
                    subscriptions: Decimal::ZERO,
                    manual: Decimal::ZERO,
                    budget: Decimal::ZERO,
                    pending: Decimal::ZERO,
                    subscription_count: 0,
                    manual_count: 0,
                    pending_count: 0,
                },
            )
        })
        .collect();

    let mut counted_recurring = std::collections::HashSet::new();
    for sub in subscriptions.iter().filter(|s| s.is_active) {
        let occurrences = crate::utils::recurrence::occurrences_in_month(
            sub.payment_anchor,
            &sub.recurrence,
            sub.end_date,
            year,
            month,
            sub.amount,
        );
        let mut occurrences = occurrences
            .into_iter()
            .filter(|(date, _)| period.includes_recorded(*date))
            .peekable();
        if occurrences.peek().is_none() {
            continue;
        }
        let entry = plan
            .entry(sub.account_id)
            .or_insert_with(|| empty_account_budget(sub.account_id));

        entry.subscription_count += 1;
        counted_recurring.insert(sub.id);
        for (date, amount) in occurrences {
            let amount = rates.convert(amount, &sub.currency);
            entry.subscriptions += amount;
            entry.budget += amount;
            if pending_from.is_some_and(|cutoff| date >= cutoff) {
                entry.pending += amount;
                entry.pending_count += 1;
            }
        }
    }

    for txn in transactions
        .iter()
        .filter(|t| period.includes_recorded(t.date))
    {
        let entry = plan
            .entry(txn.account_id)
            .or_insert_with(|| empty_account_budget(txn.account_id));
        let amount = rates.convert(txn.amount, &txn.currency);
        entry.manual += amount;
        entry.budget += amount;
        entry.manual_count += 1;
        // A manual payment recorded on the cutoff day is already paid; only
        // later manual payments remain pending.
        if !txn.is_paused && pending_from.is_some_and(|cutoff| txn.date > cutoff) {
            entry.pending += amount;
            entry.pending_count += 1;
        }
    }

    for charge in upcoming.unwrap_or_default() {
        let entry = plan
            .entry(charge.account_id)
            .or_insert_with(|| empty_account_budget(charge.account_id));
        let amount = rates.convert(charge.amount, &charge.currency);
        if charge.kind == MoneyKind::OneOff {
            entry.manual += amount;
            entry.manual_count += 1;
        } else {
            entry.subscriptions += amount;
            if matches!(charge.kind, MoneyKind::Subscription | MoneyKind::Budget)
                && counted_recurring.insert(charge.id)
            {
                entry.subscription_count += 1;
            }
        }
        entry.budget += amount;
        entry.pending += amount;
        entry.pending_count += 1;
    }
    let mut result: Vec<AccountBudget> = plan.into_values().collect();
    result.sort_by(|a, b| {
        b.budget
            .cmp(&a.budget)
            .then_with(|| b.pending.cmp(&a.pending))
            .then_with(|| a.name.cmp(&b.name))
    });
    result
}

fn empty_account_budget(account_id: Uuid) -> AccountBudget {
    AccountBudget {
        account_id,
        name: "No account".to_string(),
        color: "#6b7280".to_string(),
        icon: "Tag".to_string(),
        subscriptions: Decimal::ZERO,
        manual: Decimal::ZERO,
        budget: Decimal::ZERO,
        pending: Decimal::ZERO,
        subscription_count: 0,
        manual_count: 0,
        pending_count: 0,
    }
}

pub fn total_budget(plan: &[AccountBudget]) -> Decimal {
    plan.iter().map(|b| b.budget).sum()
}

pub fn total_pending(plan: &[AccountBudget]) -> Decimal {
    plan.iter().map(|b| b.pending).sum()
}

#[derive(Debug, Clone, PartialEq)]
pub struct CategoryBudget {
    pub category_id: Uuid,
    pub name: String,
    pub color: String,
    pub icon: String,
    pub amount: Decimal,
    pub pending: Decimal,
    pub charge_count: usize,
}

/// Build the current month's charges grouped by category.
pub fn build_category_budgets(
    categories: &[Category],
    subscriptions: &[Subscription],
    transactions: &[Transaction],
    year: i32,
    month: u32,
    pending_from: Option<NaiveDate>,
    rates: &RatesState,
) -> Vec<CategoryBudget> {
    category_ledger(
        categories,
        subscriptions,
        transactions,
        LedgerMonth {
            year,
            month,
            pending_from,
            upcoming: None,
        },
        rates,
    )
}

fn category_ledger(
    categories: &[Category],
    subscriptions: &[Subscription],
    transactions: &[Transaction],
    period: LedgerMonth<'_>,
    rates: &RatesState,
) -> Vec<CategoryBudget> {
    let LedgerMonth {
        year,
        month,
        pending_from,
        upcoming,
    } = period;
    let mut plan: HashMap<Uuid, CategoryBudget> = HashMap::new();

    let mut add = |category_id: Uuid, amount: Decimal, pending: bool| {
        let category = categories
            .iter()
            .find(|category| category.id == category_id);
        let entry = plan.entry(category_id).or_insert_with(|| CategoryBudget {
            category_id,
            name: category
                .map(|category| category.name.clone())
                .unwrap_or_else(|| "Uncategorized".to_string()),
            color: category
                .and_then(|category| category.color.clone())
                .unwrap_or_else(|| "#6b7280".to_string()),
            icon: category
                .and_then(|category| category.icon.clone())
                .unwrap_or_else(|| "Tag".to_string()),
            amount: Decimal::ZERO,
            pending: Decimal::ZERO,
            charge_count: 0,
        });
        entry.amount += amount;
        entry.charge_count += 1;
        if pending {
            entry.pending += amount;
        }
    };

    for subscription in subscriptions
        .iter()
        .filter(|subscription| subscription.is_active)
    {
        let occurrences = crate::utils::recurrence::occurrences_in_month(
            subscription.payment_anchor,
            &subscription.recurrence,
            subscription.end_date,
            year,
            month,
            subscription.amount,
        );
        for (date, amount) in occurrences
            .into_iter()
            .filter(|(date, _)| period.includes_recorded(*date))
        {
            add(
                subscription.category_id,
                rates.convert(amount, &subscription.currency),
                pending_from.is_some_and(|cutoff| date >= cutoff),
            );
        }
    }

    for transaction in transactions
        .iter()
        .filter(|transaction| period.includes_recorded(transaction.date))
    {
        add(
            transaction.category_id,
            rates.convert(transaction.amount, &transaction.currency),
            !transaction.is_paused && pending_from.is_some_and(|cutoff| transaction.date > cutoff),
        );
    }

    for charge in upcoming.unwrap_or_default() {
        add(
            charge.category_id,
            rates.convert(charge.amount, &charge.currency),
            true,
        );
    }
    let mut result: Vec<CategoryBudget> = plan.into_values().collect();
    result.sort_by(|a, b| b.amount.cmp(&a.amount).then_with(|| a.name.cmp(&b.name)));
    result
}

/// Share of the fixed budget that is still pending from today, capped at 100.
pub fn pending_ratio(budget: Decimal, pending: Decimal) -> f64 {
    if budget <= Decimal::ZERO {
        return 0.0;
    }
    let ratio = pending / budget * Decimal::from(100);
    ratio
        .min(Decimal::from(100))
        .to_string()
        .parse::<f64>()
        .unwrap_or(0.0)
}

/// Format a billing date into a human-readable relative string.
pub fn next_billing_days_text(date: Option<NaiveDate>) -> Option<String> {
    date.map(|d| {
        let now = Local::now().date_naive();
        let diff = (d - now).num_days();
        if diff == 0 {
            "Today".into()
        } else if diff == 1 {
            "Tomorrow".into()
        } else if diff < 0 {
            "Due".into()
        } else {
            format!("{} days", diff)
        }
    })
}

pub fn format_date_short_fn(d: NaiveDate) -> String {
    d.format("%a, %b %-d").to_string()
}

pub fn is_today_fn(d: NaiveDate) -> bool {
    d == Local::now().date_naive()
}

/// A scheduled charge shown in the upcoming list.
#[derive(Debug, Clone, PartialEq)]
pub struct UpcomingPayment {
    pub id: Uuid,
    pub name: String,
    pub amount: Decimal,
    pub currency: String,
    pub account_id: Uuid,
    pub category_id: Uuid,
    pub date: NaiveDate,
    pub logo_url: Option<String>,
    /// Which Money editor owns the charge.
    pub kind: MoneyKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LedgerView {
    Accounts,
    Categories,
}

/// List scheduled charges from today through the end of the month, ordered by date.
pub fn upcoming_payments(
    subscriptions: &[Subscription],
    transactions: &[Transaction],
    debts: &[Debt],
    today: NaiveDate,
) -> Vec<UpcomingPayment> {
    let end = today
        .with_day(days_in_month(today.year(), today.month()))
        .unwrap_or(today);
    let month = today..=end;
    let mut items = Vec::new();

    for subscription in subscriptions.iter().filter(|subscription| {
        subscription.is_active
            && !debts
                .iter()
                .any(|debt| debt.subscription_id == Some(subscription.id))
    }) {
        let kind = if subscription.kind == "budget" {
            MoneyKind::Budget
        } else {
            MoneyKind::Subscription
        };
        let Some(next) = subscription.next_billing_date else {
            continue;
        };
        for (date, amount) in upcoming_dates(
            &month,
            subscription.payment_anchor,
            &subscription.recurrence,
            next,
            subscription.end_date,
            subscription.amount,
        ) {
            items.push(UpcomingPayment {
                id: subscription.id,
                name: subscription.name.clone(),
                amount,
                currency: subscription.currency.clone(),
                account_id: subscription.account_id,
                category_id: subscription.category_id,
                date,
                logo_url: subscription.logo_url.clone(),
                kind,
            });
        }
    }

    for debt in debts
        .iter()
        .filter(|debt| debt.is_active && debt.remaining_amount > Decimal::ZERO)
    {
        let mut balance = debt.remaining_amount;
        for (date, scheduled_amount) in upcoming_debt_dates(debt, &month) {
            let amount = scheduled_amount.min(balance);
            if amount <= Decimal::ZERO {
                break;
            }
            balance -= amount;
            items.push(UpcomingPayment {
                id: debt.id,
                name: debt.name.clone(),
                amount,
                currency: debt.currency.clone(),
                account_id: debt.account_id,
                category_id: debt.category_id,
                date,
                logo_url: debt.logo_url.clone(),
                kind: MoneyKind::Debt,
            });
        }
    }

    for transaction in transactions
        .iter()
        .filter(|transaction| !transaction.is_paused && month.contains(&transaction.date))
    {
        items.push(UpcomingPayment {
            id: transaction.id,
            name: transaction.name.clone(),
            amount: transaction.amount,
            currency: transaction.currency.clone(),
            account_id: transaction.account_id,
            category_id: transaction.category_id,
            date: transaction.date,
            logo_url: transaction.logo_url.clone(),
            kind: MoneyKind::OneOff,
        });
    }

    items.sort_by(|a, b| a.date.cmp(&b.date).then_with(|| a.name.cmp(&b.name)));
    items
}

fn upcoming_debt_dates(
    debt: &Debt,
    month: &std::ops::RangeInclusive<NaiveDate>,
) -> Vec<(NaiveDate, Decimal)> {
    if !debt.is_automatic() {
        // A manual debt has one planned date, not a recurring schedule.
        return month
            .contains(&debt.first_payment)
            .then_some((debt.first_payment, debt.remaining_amount))
            .into_iter()
            .collect();
    }
    let (Some(next), Some(amount)) = (debt.next_payment_date, debt.monthly_payment) else {
        return Vec::new();
    };
    let recurrence = crate::models::subscription::Recurrence {
        unit: "month".into(),
        interval: 1,
        days: debt.payment_days.clone(),
        ..Default::default()
    };
    upcoming_dates(month, debt.first_payment, &recurrence, next, None, amount)
}

fn upcoming_dates(
    month: &std::ops::RangeInclusive<NaiveDate>,
    anchor: NaiveDate,
    recurrence: &crate::models::subscription::Recurrence,
    next: NaiveDate,
    end: Option<NaiveDate>,
    amount: Decimal,
) -> Vec<(NaiveDate, Decimal)> {
    let mut charges = occurrences_between(
        anchor,
        recurrence,
        (*month.start()).max(next),
        *month.end(),
        end,
        amount,
    );
    // A user-set first payment can fall outside the regular recurrence.
    if month.contains(&next)
        && end.is_none_or(|end| next <= end)
        && charges.first().is_none_or(|(date, _)| *date > next)
    {
        charges.insert(0, (next, amount));
    }
    charges
}

// ── Dashboard Component ──────────────────────────────────────────────────────

/// A month's pacing as a wave: the same track the whole way, coloured only as
/// far as the month has gone. Period 26 px, height 20 px, thickness 4.5 px.
#[component]
fn WaveBar(progress: f64, over: bool) -> Element {
    let filled = (progress.clamp(0.0, 1.0) * f64::from(WAVE_WIDTH)) as i32;
    rsx! {
        svg {
            view_box: "0 0 {WAVE_WIDTH} {WAVE_HEIGHT}",
            class: "mt-5 h-5 w-full max-w-[280px]",
            preserve_aspect_ratio: "none",
            role: "meter",
            "aria-label": "Budget pending",
            "aria-valuemin": "0",
            "aria-valuemax": "100",
            "aria-valuenow": (progress * 100.0).round(),
            defs {
                clipPath { id: "wave-fill",
                    rect { x: "0", y: "0", width: "{filled}", height: "{WAVE_HEIGHT}" }
                }
            }
            path { d: WAVE_PATH, fill: "none", stroke_width: "4.5", stroke_linecap: "round", stroke: "currentColor", class: "text-muted-foreground/60" }
            path {
                d: WAVE_PATH,
                fill: "none",
                stroke_width: "4.5",
                stroke_linecap: "round",
                stroke: "currentColor",
                class: if over { "text-amber-500" } else { "text-primary" },
                clip_path: "url(#wave-fill)",
            }
        }
    }
}

/// The kinds of money the one Add button can start, as the editor names them.
const ADD_KINDS: [(&str, crate::components::entity_dialog::EditKind); 4] = [
    (
        "Subscription",
        crate::components::entity_dialog::EditKind::Subscription,
    ),
    ("Budget", crate::components::entity_dialog::EditKind::Budget),
    (
        "One-off payment",
        crate::components::entity_dialog::EditKind::OneOff,
    ),
    ("Debt", crate::components::entity_dialog::EditKind::Debt),
];

const WAVE_WIDTH: i32 = 280;
const WAVE_HEIGHT: i32 = 20;
/// y = 10 + 8·sin(2πx/26), sampled every 2 px.
const WAVE_PATH: &str = "M0 10 C4.3 18 8.7 18 13 10 S21.7 2 26 10 S34.7 18 39 10 S47.7 2 52 10 S60.7 18 65 10 S73.7 2 78 10 S86.7 18 91 10 S99.7 2 104 10 S112.7 18 117 10 S125.7 2 130 10 S138.7 18 143 10 S151.7 2 156 10 S164.7 18 169 10 S177.7 2 182 10 S190.7 18 195 10 S203.7 2 208 10 S216.7 18 221 10 S229.7 2 234 10 S242.7 18 247 10 S255.7 2 260 10 S268.7 18 273 10 S278 5 280 10";

#[component]
pub fn Dashboard() -> Element {
    use_hook(move || {
        spawn(async move {
            if ACCOUNTS().accounts.is_empty() {
                ACCOUNTS.write().set_loading();
            }
            if SUBSCRIPTIONS().subscriptions.is_empty() {
                SUBSCRIPTIONS.write().set_loading();
            }
            if TRANSACTIONS().transactions.is_empty() {
                TRANSACTIONS.write().set_loading();
            }
            if CATEGORIES().categories.is_empty() {
                CATEGORIES.write().set_loading();
            }

            if DEBTS().debts.is_empty() {
                DEBTS.write().set_loading();
            }
            let (accounts, subscriptions, transactions, categories, debts) = futures_util::join!(
                Storage::list_accounts(),
                Storage::list_subscriptions(),
                Storage::list_transactions(),
                Storage::list_categories(),
                Storage::list_debts(),
            );
            match accounts {
                Ok(data) => ACCOUNTS.write().set_data(data),
                Err(e) => ACCOUNTS.write().set_error(e.to_string()),
            }
            match subscriptions {
                Ok(data) => SUBSCRIPTIONS.write().set_data(data),
                Err(e) => SUBSCRIPTIONS.write().set_error(e.to_string()),
            }
            match transactions {
                Ok(data) => TRANSACTIONS.write().set_data(data),
                Err(e) => TRANSACTIONS.write().set_error(e.to_string()),
            }
            match categories {
                Ok(data) => CATEGORIES.write().set_data(data),
                Err(e) => CATEGORIES.write().set_error(e.to_string()),
            }
            match debts {
                Ok(data) => DEBTS.write().set_data(data),
                Err(e) => DEBTS.write().set_error(e.to_string()),
            }
        });
    });

    let accounts_state = ACCOUNTS();
    let sub_state = SUBSCRIPTIONS();
    let txns_state = TRANSACTIONS();
    let categories_state = CATEGORIES();
    let auth_state = AUTH();

    let today = Local::now().date_naive();
    let debts_state = DEBTS();
    let upcoming = upcoming_payments(
        &sub_state.subscriptions,
        &txns_state.transactions,
        &debts_state.debts,
        today,
    );
    let period = LedgerMonth {
        year: today.year(),
        month: today.month(),
        pending_from: Some(today),
        upcoming: Some(&upcoming),
    };
    let rates = crate::state::rates::RATES();
    let visible = account_ledger(
        &accounts_state.accounts,
        &sub_state.subscriptions,
        &txns_state.transactions,
        period,
        &rates,
    );

    let budget_total = total_budget(&visible);
    let pending_total = total_pending(&visible);
    let pending_count: usize = visible.iter().map(|b| b.pending_count).sum();
    let accounts_with_pending = visible.iter().filter(|b| b.pending > Decimal::ZERO).count();
    let manual_count: usize = visible.iter().map(|b| b.manual_count).sum();
    let active_count = sub_state.active().len();
    let ratio = pending_ratio(budget_total, pending_total);
    let over_budget = pending_total > budget_total;
    let days_left = days_in_month(today.year(), today.month()).saturating_sub(today.day());
    let month_label = today.format("%B %Y").to_string();

    let currency = auth_state.currency().to_string();

    const UPCOMING_PREVIEW: usize = 5;
    let mut upcoming_expanded = use_signal(|| false);
    let has_more_upcoming = upcoming.len() > UPCOMING_PREVIEW;
    let upcoming_limit = if upcoming_expanded() {
        upcoming.len()
    } else {
        UPCOMING_PREVIEW
    };

    let mut add_open = use_signal(|| false);
    let mut edit_target = use_signal(|| None::<crate::components::entity_dialog::EditTarget>);
    let mut label_target = use_signal(|| None::<crate::components::label_dialog::LabelTarget>);
    let mut hovered_account = use_signal(|| None::<Uuid>);
    let mut hovered_category = use_signal(|| None::<Uuid>);
    let mut ledger_view = use_signal(|| LedgerView::Accounts);
    let category_plan = category_ledger(
        &categories_state.categories,
        &sub_state.subscriptions,
        &txns_state.transactions,
        period,
        &rates,
    );
    let category_total: Decimal = category_plan.iter().map(|category| category.amount).sum();
    let category_pending_total: Decimal =
        category_plan.iter().map(|category| category.pending).sum();
    let account_pending_label = if accounts_with_pending == 1 {
        "1 account with pending payments".to_string()
    } else {
        format!("{accounts_with_pending} accounts with pending payments")
    };
    let account_count_label = if visible.len() == 1 {
        "1 account".to_string()
    } else {
        format!("{} accounts", visible.len())
    };
    let category_activity_label = if category_plan.len() == 1 {
        "1 category with activity".to_string()
    } else {
        format!("{} categories with activity", category_plan.len())
    };
    let category_count_label = if category_plan.len() == 1 {
        "1 category".to_string()
    } else {
        format!("{} categories", category_plan.len())
    };

    let is_loading = (sub_state.is_loading && sub_state.subscriptions.is_empty())
        || (accounts_state.is_loading && accounts_state.accounts.is_empty())
        || (txns_state.is_loading && txns_state.transactions.is_empty())
        || (categories_state.is_loading && categories_state.categories.is_empty())
        || (debts_state.is_loading && debts_state.debts.is_empty());

    let nav = navigator();

    rsx! {
        PageLayout {
            title: month_label.clone(),
            subtitle: "What to transfer into each account, and what is still left to pay.".to_string(),
            actions: rsx! {
                div { class: "relative hidden min-[900px]:block",
                    AddPaymentButton { open: add_open }
                    if add_open() {
                        div {
                            class: "absolute right-0 top-full z-30 mt-2 w-48 overflow-hidden rounded-xl border border-border/60 bg-card shadow-xl",
                            onclick: move |event| event.stop_propagation(),
                            for (label, kind) in ADD_KINDS {
                                button {
                                    key: "{label}",
                                    r#type: "button",
                                    class: "block w-full px-3 py-2 text-left text-sm transition-colors hover:bg-muted",
                                    onclick: move |_| {
                                        edit_target.set(Some(
                                            crate::pages::money_page::blank_target(kind),
                                        ));
                                        add_open.set(false);
                                    },
                                    {label}
                                }
                            }
                        }
                    }
                }
            },
            LabelDialog {
                target: label_target,
                on_saved: move |_| {
                    spawn(async move {
                        if let Ok(data) = Storage::list_accounts().await {
                            ACCOUNTS.write().set_data(data);
                        }
                        if let Ok(data) = Storage::list_categories().await {
                            CATEGORIES.write().set_data(data);
                        }
                        if let Ok(data) = Storage::list_subscriptions().await {
                            SUBSCRIPTIONS.write().set_data(data);
                        }
                        if let Ok(data) = Storage::list_transactions().await {
                            TRANSACTIONS.write().set_data(data);
                        }
                    });
                }
            }

            EntityDialog {
                target: edit_target,
                on_saved: move |_| {
                    spawn(async move {
                        if let Ok(data) = Storage::list_subscriptions().await {
                            SUBSCRIPTIONS.write().set_data(data);
                        }
                        if let Ok(data) = Storage::list_transactions().await {
                            TRANSACTIONS.write().set_data(data);
                        }
                        if let Ok(data) = Storage::list_debts().await {
                            DEBTS.write().set_data(data);
                        }
                    });
                }
            }

            // Hero: fixed budget + pending from today
            div { class: "rounded-2xl border border-border/60 bg-card overflow-hidden",
                div { class: "grid lg:grid-cols-[1.15fr_0.85fr]",
                    div { class: "p-6 md:p-8",
                        p { class: "text-xs text-muted-foreground uppercase tracking-[0.18em] font-semibold",
                            "To transfer"
                        }
                        div { class: "amount-sensitive amount-sensitive-xl text-4xl md:text-6xl font-bold text-foreground tracking-tight font-mono tabular-nums mt-1",
                            "{format_currency(budget_total, &currency)}"
                        }
                        p { class: "text-xs text-muted-foreground mt-2",
                            "Actual charges this month + manual payments."
                        }
                        div { class: "flex flex-wrap items-center gap-x-5 gap-y-2 mt-6 text-xs text-muted-foreground",
                            span { class: "inline-flex items-center gap-1.5",
                                span { class: "h-1.5 w-1.5 rounded-full bg-primary" }
                                "{visible.len()} accounts"
                            }
                            span { "{active_count} active subscriptions" }
                            span { "{manual_count} manual payments" }
                        }
                    }
                    div { class: "border-t lg:border-t-0 lg:border-l border-border/60 p-6 md:p-8 bg-muted/20",
                        p { class: "text-xs text-muted-foreground uppercase tracking-[0.18em] font-semibold",
                            "Pending from today"
                        }
                        div {
                            class: if pending_total > Decimal::ZERO { "amount-sensitive amount-sensitive-xl text-3xl md:text-4xl font-bold tracking-tight font-mono tabular-nums mt-5 text-foreground" } else { "amount-sensitive amount-sensitive-xl text-3xl md:text-4xl font-bold tracking-tight font-mono tabular-nums mt-5 text-muted-foreground" },
                            "{format_currency(pending_total, &currency)}"
                        }
                        p { class: "text-xs text-muted-foreground mt-2",
                            {if pending_count == 0 {
                                "All covered through today.".to_string()
                            } else if days_left == 0 {
                                format!("{} payments · last day of the month", pending_count)
                            } else {
                                format!("{} payments · {} days left", pending_count, days_left)
                            }}
                        }
                        WaveBar { progress: ratio / 100.0, over: over_budget }
                        p { class: "text-[11px] text-muted-foreground mt-2",
                            {if budget_total <= Decimal::ZERO {
                                "No budget this month.".to_string()
                            } else if over_budget {
                                format!(
                                    "Over the plan by {}",
                                    format_currency(pending_total - budget_total, &currency)
                                )
                            } else {
                                format!("{:.0}% of the budget pending", ratio)
                            }}
                        }
                    }
                }
            }

            if !is_loading && visible.is_empty() {
                div { class: "rounded-xl border border-border/60 bg-card p-6 text-center",
                    p { class: "font-semibold", "No money items yet" }
                    p { class: "mt-1 text-sm text-muted-foreground",
                        "Add a subscription, one-off payment or debt to see the month here."
                    }
                    Link {
                        to: crate::Route::Money {},
                        class: "mt-4 inline-flex h-9 items-center rounded-lg border border-border/60 px-4 text-sm font-medium transition-colors hover:bg-muted",
                        "Open Money"
                    }
                }
            }

            // Payments on the left; the transfer plan on the right.
            div { class: "grid gap-4 lg:grid-cols-[minmax(0,1fr)_460px] items-start",
                div { class: "order-2 flex min-w-0 flex-col gap-4 lg:order-1",
                    div { class: "rounded-xl bg-card border border-border/60",
                        div { class: "p-5 md:p-6 pb-2 flex items-center justify-between",
                            div {
                                h3 { class: "text-sm font-semibold text-muted-foreground uppercase tracking-[0.16em]", "Upcoming payments" }
                                p { class: "text-xs text-muted-foreground mt-1", "All scheduled payments left this month." }
                            }
                            {
                                let nav4 = nav;
                                rsx! {
                                    Button {
                                        variant: ButtonVariant::Link,
                                        size: ButtonSize::Xs,
                                        onclick: move |_| { nav4.push(crate::Route::Calendar {}); },
                                        "View calendar"
                                    }
                                }
                            }
                        }
                        if upcoming.is_empty() {
                            if is_loading {
                                div { class: "px-5 pb-4 md:px-6", aria_busy: "true",
                                    for _ in 0..UPCOMING_PREVIEW { DashboardRowSkeleton {} }
                                }
                            } else {
                                p { class: "p-6 pt-2 text-sm text-muted-foreground", "No upcoming payments this month." }
                            }
                        } else {
                            div { id: "dashboard-upcoming-payments", class: "px-5 md:px-6 pb-4 space-y-1",
                                for payment in upcoming.into_iter().take(upcoming_limit) {
                                    {
                                        let account_id = payment.account_id;
                                        let category_id = payment.category_id;
                                        let account_name = ACCOUNTS().name_for(&account_id);
                                        let account_color = ACCOUNTS()
                                            .accounts
                                            .iter()
                                            .find(|account| account.id == account_id)
                                            .and_then(|account| account.color.clone())
                                            .unwrap_or_else(|| "#6b7280".to_string());
                                        let date_str = format_date_short_fn(payment.date);
                                        let days_label = next_billing_days_text(Some(payment.date));
                                        let today_flag = is_today_fn(payment.date);
                                        let kind = payment.kind;
                                        let kind_label = match kind {
                                            MoneyKind::Subscription => "Subscription",
                                            MoneyKind::Budget => "Budget",
                                            MoneyKind::Debt => "Debt",
                                            MoneyKind::OneOff => "One-off payment",
                                            MoneyKind::All => "",
                                        };
                                        // Only the dimension on screen decides what
                                        // lights up: by account, or by category.
                                        let linked = if ledger_view() == LedgerView::Categories {
                                            hovered_category() == Some(category_id)
                                        } else {
                                            hovered_account() == Some(account_id)
                                        };
                                        let row_class = if linked {
                                            "bg-primary/5"
                                        } else {
                                            ""
                                        };
                                        rsx! {
                                            div {
                                                key: "{payment.id}-{payment.date}",
                                                class: "-mx-2 grid cursor-pointer grid-cols-[minmax(0,1fr)_auto] items-center gap-3 rounded-lg px-2 py-2.5 transition-colors min-[900px]:grid-cols-[minmax(0,1fr)_7rem_7rem] {row_class}",
                                                onclick: move |_| {
                                                    if let Some(record) =
                                                        crate::pages::money_page::edit_target_for(kind, payment.id)
                                                    {
                                                        edit_target.set(Some(record));
                                                    }
                                                },
                                                onmouseenter: move |_| {
                                                    hovered_account.set(Some(account_id));
                                                    hovered_category.set(Some(category_id));
                                                },
                                                onmouseleave: move |_| {
                                                    hovered_account.set(None);
                                                    hovered_category.set(None);
                                                },
                                                div { class: "flex items-center gap-3 min-w-0",
                                                    div {
                                                        class: "flex h-9 w-9 shrink-0 items-center justify-center overflow-hidden rounded-lg",
                                                        style: "background-color: {account_color}20; color: {account_color};",
                                                        {logo_image_with_fallback(&format!("upcoming-{}-{}", payment.id, payment.date), payment.logo_url.as_deref(), &payment.name, "h-9 w-9 object-contain")}
                                                    }
                                                    div { class: "min-w-0",
                                                        p { class: "text-sm font-medium text-foreground truncate", {payment.name.clone()} }
                                                        p { class: "truncate text-xs text-muted-foreground", "{account_name} · {date_str}" }
                                                    }
                                                }
                                                div { class: "hidden min-[900px]:block",
                                                    span { class: "inline-flex whitespace-nowrap rounded-md bg-muted px-2 py-0.5 text-[11px] font-medium text-muted-foreground", {kind_label} }
                                                }
                                                div { class: "text-right",
                                                    p { class: "text-sm font-semibold font-mono tabular-nums text-foreground",
                                                        ConvertedAmount { amount: payment.amount, currency: payment.currency.clone() }
                                                    }
                                                    if let Some(label) = days_label {
                                                        p {
                                                            class: if today_flag { "text-xs font-medium text-primary" } else { "text-xs text-muted-foreground" },
                                                            {label}
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            if has_more_upcoming {
                                button {
                                    r#type: "button",
                                    class: "flex h-11 w-full items-center justify-center rounded-b-xl border-t border-border/60 text-muted-foreground transition-colors hover:bg-muted/40 hover:text-foreground focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-primary",
                                    aria_expanded: upcoming_expanded(),
                                    aria_controls: "dashboard-upcoming-payments",
                                    aria_label: if upcoming_expanded() { "Show fewer upcoming payments" } else { "Show all upcoming payments" },
                                    onclick: move |_| upcoming_expanded.toggle(),
                                    if upcoming_expanded() { ChevronUp { size: 20 } } else { ChevronDown { size: 20 } }
                                }
                            }
                        }
                    }
                }

                // Account ledger, pinned to the right on desktop and kept first on mobile.
                Card { class: "order-1 min-w-0 overflow-hidden lg:order-2",
                    div { class: "p-5 md:p-6 pb-3 flex flex-col gap-2.5",
                        SegmentedControl {
                            value: (if ledger_view() == LedgerView::Accounts { "accounts" } else { "categories" }).to_string(),
                            aria_label: "Transfer ledger view".to_string(),
                            class: "w-full".to_string(),
                            options: vec![
                                SegmentOption::new("accounts", "Accounts"),
                                SegmentOption::new("categories", "Categories"),
                            ],
                            on_change: move |value| {
                                ledger_view.set(if value == "accounts" { LedgerView::Accounts } else { LedgerView::Categories });
                            },
                        }
                        p { class: "text-sm text-muted-foreground",
                            {if ledger_view() == LedgerView::Accounts {
                                "Actual charges this month and pending from today."
                            } else {
                                "This month's charges grouped by category."
                            }}
                        }
                        p { class: "text-xs text-muted-foreground",
                            {if ledger_view() == LedgerView::Accounts {
                                account_pending_label.clone()
                            } else {
                                category_activity_label.clone()
                            }}
                        }
                    }

                    if is_loading {
                        div { class: "space-y-3 p-5 md:p-6 pt-2",
                            for _ in 0..4 {
                                DashboardRowSkeleton {}
                            }
                        }
                    } else if ledger_view() == LedgerView::Accounts {
                        if visible.is_empty() {
                            div { class: "p-8 flex flex-col items-center justify-center gap-3 text-center",
                            div { class: "h-12 w-12 rounded-full bg-muted flex items-center justify-center",
                                {icon_display("Wallet")}
                            }
                            p { class: "text-base font-medium", "No movements this month" }
                            p { class: "text-sm text-muted-foreground max-w-md",
                                "Add a subscription or manual payment and the per-account plan will appear here."
                            }
                            {
                                let nav3 = nav;
                                rsx! {
                                    Button {
                                        class: "mt-2 hidden md:inline-flex",
                                        onclick: move |_| {
                                            *crate::state::create_intent::CREATE_INTENT.write() =
                                                Some(crate::state::create_intent::CreateIntent::Subscription);
                                            nav3.push(crate::Route::Subscriptions {});
                                        },
                                        "Add subscription"
                                    }
                                }
                            }
                        }
                    } else {
                        div { class: "hidden sm:grid grid-cols-[minmax(0,1fr)_6rem_6rem] gap-4 px-5 md:px-6 py-2 border-y border-border/50 bg-muted/20",
                            span { class: "text-[10px] uppercase tracking-[0.16em] text-muted-foreground font-semibold", "Account" }
                            span { class: "text-[10px] uppercase tracking-[0.16em] text-muted-foreground font-semibold text-right", "Budget" }
                            span { class: "text-[10px] uppercase tracking-[0.16em] text-muted-foreground font-semibold text-right", "Pending" }
                        }
                        div { class: "divide-y divide-border/50",
                            for account in visible.iter() {
                                {
                                    let color = account.color.clone();
                                    let icon = account.icon.clone();
                                    let name = account.name.clone();
                                    let account_id = account.account_id;
                                    let pending_class = if account.pending > Decimal::ZERO {
                                        "text-sm font-semibold font-mono tabular-nums text-foreground"
                                    } else {
                                        "text-sm font-semibold font-mono tabular-nums text-muted-foreground"
                                    };
                                    let breakdown = if account.manual > Decimal::ZERO {
                                        format!(
                                            "{} subscriptions · {} manual",
                                            account.subscription_count, account.manual_count
                                        )
                                    } else {
                                        format!("{} subscriptions", account.subscription_count)
                                    };
                                    let linked = hovered_account() == Some(account_id);
                                    let row_class = if linked {
                                        "px-5 md:px-6 py-4 grid grid-cols-2 sm:grid-cols-[minmax(0,1fr)_6rem_6rem] gap-x-4 gap-y-3 items-center bg-primary/5 ring-1 ring-inset ring-primary/20 transition-colors"
                                    } else {
                                        "px-5 md:px-6 py-4 grid grid-cols-2 sm:grid-cols-[minmax(0,1fr)_6rem_6rem] gap-x-4 gap-y-3 items-center hover:bg-muted/20 focus:bg-muted/20 focus:outline-none transition-colors"
                                    };
                                    rsx! {
                                        div {
                                            onclick: move |_| {
                                                if let Some(account) = ACCOUNTS()
                                                    .accounts
                                                    .iter()
                                                    .find(|account| account.id == account_id)
                                                {
                                                    label_target.set(Some(
                                                        crate::components::label_dialog::LabelTarget {
                                                            kind: crate::components::label_dialog::LabelKind::Account,
                                                            id: account.id,
                                                            name: account.name.clone(),
                                                            color: account
                                                                .color
                                                                .clone()
                                                                .unwrap_or_else(|| "#6b7280".to_string()),
                                                            icon: account
                                                                .icon
                                                                .clone()
                                                                .unwrap_or_else(|| "Tag".to_string()),
                                                        },
                                                    ));
                                                }
                                            },
                                            key: "{account.account_id}",
                                            class: format!("{row_class} cursor-pointer"),
                                            tabindex: "0",
                                            onmouseenter: move |_| hovered_account.set(Some(account_id)),
                                            onmouseleave: move |_| hovered_account.set(None),
                                            onfocus: move |_| hovered_account.set(Some(account_id)),
                                            onblur: move |_| hovered_account.set(None),
                                            div { class: "col-span-2 sm:col-span-1 flex items-center gap-3 min-w-0",
                                                div {
                                                    class: "flex h-10 w-10 shrink-0 items-center justify-center rounded-lg",
                                                    style: "background-color: {color}20; color: {color}",
                                                    {icon_display(&icon)}
                                                }
                                                div { class: "min-w-0",
                                                    p { class: "text-sm font-semibold text-foreground truncate", {name} }
                                                    p { class: "text-xs text-muted-foreground truncate", {breakdown} }
                                                }
                                            }
                                            div { class: "text-left sm:text-right",
                                                p { class: "sm:hidden text-[10px] uppercase tracking-wider text-muted-foreground", "Budget" }
                                                p { class: "amount-sensitive text-sm font-semibold font-mono tabular-nums text-foreground",
                                                    "{format_currency(account.budget, &currency)}"
                                                }
                                                p { class: "text-[11px] text-muted-foreground",
                                                    span { class: "amount-sensitive", "{format_currency(account.subscriptions, &currency)}" }
                                                    " recurring"
                                                }
                                            }
                                            div { class: "text-right",
                                                p { class: "sm:hidden text-[10px] uppercase tracking-wider text-muted-foreground", "Pending" }
                                                p { class: format!("amount-sensitive {pending_class}"),
                                                    {format_currency(account.pending, &currency)}
                                                }
                                                p { class: "text-[11px] text-muted-foreground",
                                                    {if account.pending_count == 0 {
                                                        "Up to date".to_string()
                                                    } else {
                                                        format!("{} payments", account.pending_count)
                                                    }}
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        div { class: "px-5 md:px-6 py-4 bg-muted/30 border-t border-border/50 flex flex-col sm:flex-row sm:items-center sm:justify-between gap-3",
                            div {
                                p { class: "text-xs uppercase tracking-[0.16em] text-muted-foreground font-semibold", "Month total" }
                                p { class: "text-xs text-muted-foreground",
                                    {account_count_label.clone()}
                                }
                            }
                            div { class: "flex items-center gap-8 sm:gap-12",
                                div { class: "text-left sm:text-right",
                                    p { class: "text-[10px] uppercase tracking-wider text-muted-foreground", "Budget" }
                                    p { class: "amount-sensitive text-base font-bold font-mono tabular-nums", "{format_currency(budget_total, &currency)}" }
                                }
                                div { class: "text-right",
                                    p { class: "text-[10px] uppercase tracking-wider text-muted-foreground", "Pending" }
                                    p { class: "amount-sensitive text-base font-bold font-mono tabular-nums", "{format_currency(pending_total, &currency)}" }
                                }
                            }
                        }
                    }
                    } else if category_plan.is_empty() {
                        div { class: "p-8 flex flex-col items-center justify-center gap-3 text-center",
                            div { class: "h-12 w-12 rounded-full bg-muted flex items-center justify-center",
                                {icon_display("Tag")}
                            }
                            p { class: "text-base font-medium", "No charges this month" }
                            p { class: "text-sm text-muted-foreground max-w-md",
                                "Subscriptions and one-time payments will appear grouped by category here."
                            }
                        }
                    } else {
                        div { class: "hidden sm:grid grid-cols-[minmax(0,1fr)_6rem_6rem] gap-4 px-5 md:px-6 py-2 border-y border-border/50 bg-muted/20",
                            span { class: "text-[10px] uppercase tracking-[0.16em] text-muted-foreground font-semibold", "Category" }
                            span { class: "text-[10px] uppercase tracking-[0.16em] text-muted-foreground font-semibold text-right", "Amount" }
                            span { class: "text-[10px] uppercase tracking-[0.16em] text-muted-foreground font-semibold text-right", "Pending" }
                        }
                        div { class: "divide-y divide-border/50",
                            for category in category_plan.iter() {
                                {
                                    let pending_class = if category.pending > Decimal::ZERO {
                                        "text-sm font-semibold font-mono tabular-nums text-foreground"
                                    } else {
                                        "text-sm font-semibold font-mono tabular-nums text-muted-foreground"
                                    };
                                    let category_id = category.category_id;
                                    let category_is_system = CATEGORIES()
                                        .categories
                                        .iter()
                                        .find(|entry| entry.id == category_id)
                                        .map(|entry| entry.is_system)
                                        .unwrap_or(false);
                                    let category_cursor = if category_is_system {
                                        "cursor-not-allowed"
                                    } else {
                                        "cursor-pointer"
                                    };
                                    let linked = hovered_category() == Some(category_id);
                                    let row_class = if linked {
                                        "px-5 md:px-6 py-4 grid grid-cols-2 sm:grid-cols-[minmax(0,1fr)_6rem_6rem] gap-x-4 gap-y-3 items-center bg-primary/5 ring-1 ring-inset ring-primary/20 transition-colors"
                                    } else {
                                        "px-5 md:px-6 py-4 grid grid-cols-2 sm:grid-cols-[minmax(0,1fr)_6rem_6rem] gap-x-4 gap-y-3 items-center hover:bg-muted/20 focus:bg-muted/20 focus:outline-none transition-colors"
                                    };
                                    rsx! {
                                        div {
                                            key: "{category.category_id}",
                                            class: format!("{row_class} {category_cursor}"),
                                            tabindex: "0",
                                            onclick: move |_| {
                                                if category_is_system {
                                                    return;
                                                }
                                                if let Some(entry) = CATEGORIES()
                                                    .categories
                                                    .iter()
                                                    .find(|entry| entry.id == category_id)
                                                {
                                                    label_target.set(Some(
                                                        crate::components::label_dialog::LabelTarget {
                                                            kind: crate::components::label_dialog::LabelKind::Category,
                                                            id: entry.id,
                                                            name: entry.name.clone(),
                                                            color: entry
                                                                .color
                                                                .clone()
                                                                .unwrap_or_else(|| "#6b7280".to_string()),
                                                            icon: entry
                                                                .icon
                                                                .clone()
                                                                .unwrap_or_else(|| "Tag".to_string()),
                                                        },
                                                    ));
                                                }
                                            },
                                            onmouseenter: move |_| hovered_category.set(Some(category_id)),
                                            onmouseleave: move |_| hovered_category.set(None),
                                            onfocus: move |_| hovered_category.set(Some(category_id)),
                                            onblur: move |_| hovered_category.set(None),
                                            div { class: "col-span-2 sm:col-span-1 flex items-center gap-3 min-w-0",
                                                div {
                                                    class: "flex h-10 w-10 shrink-0 items-center justify-center rounded-lg",
                                                    style: "background-color: {category.color}20; color: {category.color};",
                                                    {icon_display(&category.icon)}
                                                }
                                                div { class: "min-w-0",
                                                    p { class: "text-sm font-semibold text-foreground truncate", {category.name.clone()} }
                                                    p { class: "text-xs text-muted-foreground truncate",
                                                        {format!("{} charges", category.charge_count)}
                                                    }
                                                }
                                            }
                                            div { class: "text-left sm:text-right",
                                                p { class: "sm:hidden text-[10px] uppercase tracking-wider text-muted-foreground", "Amount" }
                                                p { class: "amount-sensitive text-sm font-semibold font-mono tabular-nums text-foreground",
                                                    {format_currency(category.amount, &currency)}
                                                }
                                            }
                                            div { class: "text-right",
                                                p { class: "sm:hidden text-[10px] uppercase tracking-wider text-muted-foreground", "Pending" }
                                                p { class: format!("amount-sensitive {pending_class}"),
                                                    {format_currency(category.pending, &currency)}
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        div { class: "px-5 md:px-6 py-4 bg-muted/30 border-t border-border/50 flex flex-col sm:flex-row sm:items-center sm:justify-between gap-3",
                            div {
                                p { class: "text-xs uppercase tracking-[0.16em] text-muted-foreground font-semibold", "This month" }
                                p { class: "text-xs text-muted-foreground",
                                    {category_count_label.clone()}
                                }
                            }
                            div { class: "flex items-center gap-8 sm:gap-12",
                                div { class: "text-left sm:text-right",
                                    p { class: "text-[10px] uppercase tracking-wider text-muted-foreground", "Amount" }
                                    p { class: "amount-sensitive text-base font-bold font-mono tabular-nums", "{format_currency(category_total, &currency)}" }
                                }
                                div { class: "text-right",
                                    p { class: "text-[10px] uppercase tracking-wider text-muted-foreground", "Pending" }
                                    p { class: "amount-sensitive text-base font-bold font-mono tabular-nums", "{format_currency(category_pending_total, &currency)}" }
                                }
                            }
                        }
                    }
                }

            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::subscription::Recurrence;
    use chrono::NaiveDate;
    use rust_decimal_macros::dec;

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).expect("valid test date")
    }

    fn account(name: &str) -> Account {
        Account {
            id: Uuid::new_v4(),
            user_id: Uuid::new_v4(),
            name: name.into(),
            icon: None,
            color: None,
            is_default: false,
            created_at: chrono::DateTime::UNIX_EPOCH,
            updated_at: chrono::DateTime::UNIX_EPOCH,
        }
    }

    fn subscription(
        account_id: Uuid,
        amount: Decimal,
        frequency: &str,
        payment_anchor: NaiveDate,
        next_billing_date: Option<NaiveDate>,
        is_active: bool,
    ) -> Subscription {
        Subscription {
            id: Uuid::new_v4(),
            user_id: Uuid::new_v4(),
            account_id,
            category_id: Uuid::new_v4(),
            name: "Test".into(),
            amount,
            currency: "EUR".into(),
            frequency: frequency.into(),
            schedule_day: None,
            schedule_month: None,
            recurrence: Recurrence::from_legacy(frequency, payment_anchor, None, None),
            payment_anchor,
            end_date: None,
            next_billing_date,
            kind: "subscription".to_string(),
            is_active,
            notes: None,
            logo_url: None,
            created_at: chrono::DateTime::UNIX_EPOCH,
            updated_at: chrono::DateTime::UNIX_EPOCH,
        }
    }

    fn transaction(account_id: Uuid, amount: Decimal, date: NaiveDate) -> Transaction {
        Transaction {
            is_paused: false,
            id: Uuid::new_v4(),
            user_id: Uuid::new_v4(),
            account_id,
            category_id: Uuid::new_v4(),
            name: "Manual".into(),
            amount,
            currency: "EUR".into(),
            date,
            notes: None,
            logo_url: None,
            created_at: chrono::DateTime::UNIX_EPOCH,
            updated_at: chrono::DateTime::UNIX_EPOCH,
        }
    }

    #[test]
    fn monthly_equivalent_normalizes_frequencies() {
        assert_eq!(monthly_equivalent(dec!(15), "monthly"), dec!(15));
        assert_eq!(monthly_equivalent(dec!(30), "quarterly"), dec!(10));
        assert_eq!(monthly_equivalent(dec!(120), "yearly"), dec!(10));
        assert_eq!(monthly_equivalent(dec!(5), "weekly"), dec!(21.65));
        assert_eq!(monthly_equivalent(dec!(5), "biweekly"), dec!(5));
    }

    #[test]
    fn add_months_clamps_end_of_month() {
        assert_eq!(add_months(date(2024, 1, 31), 1), date(2024, 2, 29));
        assert_eq!(add_months(date(2023, 1, 31), 1), date(2023, 2, 28));
        assert_eq!(add_months(date(2024, 12, 15), 1), date(2025, 1, 15));
    }

    #[test]
    fn billing_dates_monthly_inside_month() {
        let dates = billing_dates_in_month(
            Some(date(2024, 6, 15)),
            date(2024, 1, 15),
            "monthly",
            2024,
            6,
        );
        assert_eq!(dates, vec![date(2024, 6, 15)]);
    }

    #[test]
    fn billing_dates_weekly_multiple() {
        let dates =
            billing_dates_in_month(Some(date(2024, 6, 3)), date(2024, 6, 3), "weekly", 2024, 6);
        assert_eq!(dates.len(), 4);
        assert_eq!(dates[0], date(2024, 6, 3));
        assert_eq!(dates[3], date(2024, 6, 24));
    }

    #[test]
    fn billing_dates_yearly_only_in_billing_month() {
        let none =
            billing_dates_in_month(Some(date(2024, 7, 1)), date(2024, 1, 1), "yearly", 2024, 6);
        assert!(none.is_empty());
        let some =
            billing_dates_in_month(Some(date(2024, 6, 10)), date(2024, 1, 1), "yearly", 2024, 6);
        assert_eq!(some, vec![date(2024, 6, 10)]);
    }

    #[test]
    fn scheduled_billing_respects_end_date() {
        let end = Some(date(2024, 3, 1));
        let feb = billing_dates_in_month_scheduled(
            Some(date(2024, 1, 15)),
            "monthly",
            Some(15),
            None,
            end,
            2024,
            2,
        );
        assert_eq!(feb, vec![date(2024, 2, 15)]);
        let march = billing_dates_in_month_scheduled(
            Some(date(2024, 1, 15)),
            "monthly",
            Some(15),
            None,
            end,
            2024,
            3,
        );
        assert!(march.is_empty());
    }

    #[test]
    fn scheduled_yearly_keeps_configured_month() {
        let dates = billing_dates_in_month_scheduled(
            Some(date(2024, 6, 10)),
            "yearly",
            Some(10),
            Some(6),
            None,
            2025,
            6,
        );
        assert_eq!(dates, vec![date(2025, 6, 10)]);
    }

    #[test]
    fn past_billing_dates_are_never_overdue() {
        let past = Local::now().date_naive() - chrono::Duration::days(2);
        assert_eq!(next_billing_days_text(Some(past)).as_deref(), Some("Due"));
    }

    #[test]
    fn dashboard_add_actions_are_desktop_only() {
        let src = include_str!("dashboard.rs");
        assert!(src.contains("hidden md:flex flex-wrap gap-2"));
        assert!(src.contains("hidden md:inline-flex mt-2"));
    }

    #[test]
    fn first_billing_month_follows_start_activation() {
        let start_past = date(2024, 11, 3);
        let start_future = date(2024, 11, 12);
        assert!(first_billing_starts_in_month(
            start_past,
            "monthly",
            Some(3),
            None,
            2024,
            11
        ));
        assert!(!first_billing_starts_in_month(
            start_future,
            "monthly",
            Some(3),
            None,
            2024,
            11
        ));
        assert!(first_billing_starts_in_month(
            start_future,
            "monthly",
            Some(3),
            None,
            2024,
            12
        ));
    }

    #[test]
    fn build_plan_splits_subscriptions_and_manual_payments() {
        let main = account("Main");
        let savings = account("Savings");
        let main_id = main.id;
        let savings_id = savings.id;
        let today = date(2024, 6, 15);

        let subs = vec![
            subscription(
                main_id,
                dec!(10),
                "monthly",
                date(2024, 6, 20),
                Some(date(2024, 6, 20)),
                true,
            ),
            subscription(
                savings_id,
                dec!(120),
                "yearly",
                date(2024, 6, 10),
                Some(date(2024, 6, 10)),
                true,
            ),
            subscription(
                main_id,
                dec!(99),
                "monthly",
                date(2024, 6, 20),
                Some(date(2024, 6, 20)),
                false,
            ),
        ];
        let txns = vec![
            transaction(main_id, dec!(5), date(2024, 6, 10)),
            transaction(main_id, dec!(7), date(2024, 6, 20)),
            transaction(main_id, dec!(8), date(2024, 5, 20)),
        ];

        let plan = build_account_budgets(
            &[main, savings],
            &subs,
            &txns,
            today,
            &RatesState::default(),
        );
        let main_plan = plan.iter().find(|b| b.account_id == main_id).unwrap();
        let savings_plan = plan.iter().find(|b| b.account_id == savings_id).unwrap();

        assert_eq!(main_plan.subscriptions, dec!(10));
        assert_eq!(main_plan.manual, dec!(12));
        assert_eq!(main_plan.budget, dec!(22));
        assert_eq!(main_plan.pending, dec!(17));
        assert_eq!(main_plan.pending_count, 2);

        let today_txn = transaction(main_id, dec!(4), today);
        let plan_with_today = build_account_budgets(
            &[account("Main")],
            &[],
            &[today_txn],
            today,
            &RatesState::default(),
        );
        assert_eq!(plan_with_today[0].budget, dec!(4));
        assert_eq!(plan_with_today[0].pending, dec!(0));

        assert_eq!(savings_plan.subscriptions, dec!(120));
        assert_eq!(savings_plan.pending, dec!(0));
        assert_eq!(savings_plan.budget, dec!(120));
    }

    #[test]
    fn upcoming_payments_merge_subscriptions_and_future_transactions() {
        let main = account("Main");
        let main_id = main.id;
        let today = date(2026, 11, 21);

        let subs = vec![
            subscription(
                main_id,
                dec!(10),
                "monthly",
                date(2026, 11, 20),
                Some(date(2026, 11, 25)),
                true,
            ),
            subscription(
                main_id,
                dec!(99),
                "monthly",
                date(2026, 11, 20),
                Some(date(2026, 11, 22)),
                false,
            ),
            subscription(main_id, dec!(50), "monthly", date(2026, 11, 20), None, true),
        ];
        let txns = vec![
            transaction(main_id, dec!(4), date(2026, 11, 20)),
            transaction(main_id, dec!(7), today),
            transaction(main_id, dec!(8), date(2026, 11, 23)),
            transaction(main_id, dec!(90), date(2026, 12, 1)),
        ];

        let payments = upcoming_payments(&subs, &txns, &[], today);
        assert_eq!(payments.len(), 3);
        assert_eq!(payments[0].date, today);
        assert_eq!(payments[0].kind, MoneyKind::OneOff);
        assert_eq!(payments[1].date, date(2026, 11, 23));
        assert_eq!(payments[1].kind, MoneyKind::OneOff);
        assert_eq!(payments[2].date, date(2026, 11, 25));
        assert_eq!(payments[2].kind, MoneyKind::Subscription);
        assert_eq!(payments[2].amount, dec!(10));
    }

    #[test]
    fn ledgers_use_the_same_pending_charges_as_upcoming_payments() {
        let account = account("Main");
        let today = date(2026, 11, 25);
        let mut off_cycle = subscription(
            account.id,
            dec!(10),
            "monthly",
            date(2026, 11, 1),
            Some(today),
            true,
        );
        let historical = transaction(account.id, dec!(7), date(2026, 11, 10));
        let today_payment = transaction(account.id, dec!(3), today);
        let mut paused = transaction(account.id, dec!(90), today);
        paused.is_paused = true;
        off_cycle.category_id = today_payment.category_id;
        let subscriptions = [off_cycle];
        let transactions = [historical, today_payment, paused];
        let upcoming = upcoming_payments(&subscriptions, &transactions, &[], today);
        let period = LedgerMonth {
            year: 2026,
            month: 11,
            pending_from: Some(today),
            upcoming: Some(&upcoming),
        };
        let rates = RatesState::default();
        let accounts = account_ledger(&[account], &subscriptions, &transactions, period, &rates);
        let categories = category_ledger(&[], &subscriptions, &transactions, period, &rates);
        let category_pending: Decimal = categories.iter().map(|category| category.pending).sum();

        assert_eq!(
            (
                total_pending(&accounts),
                category_pending,
                accounts[0].pending_count
            ),
            (dec!(13), dec!(13), 2)
        );
    }

    #[test]
    fn upcoming_payments_include_budgets_and_debts_without_double_counting() {
        let today = date(2026, 11, 25);
        let account_id = Uuid::nil();
        let mut budget = subscription(account_id, dec!(10), "daily", today, Some(today), true);
        budget.kind = "budget".into();
        budget.end_date = Some(date(2026, 11, 26));
        let due = date(2026, 11, 27);
        let linked = subscription(account_id, dec!(50), "monthly", due, Some(due), true);
        let automatic = Debt {
            id: Uuid::new_v4(),
            user_id: Uuid::nil(),
            account_id,
            category_id: Uuid::nil(),
            name: "Automatic debt".into(),
            currency: "EUR".into(),
            total_amount: dec!(100),
            remaining_amount: dec!(75),
            paid_amount: dec!(25),
            debt_type: "automatic".into(),
            monthly_payment: Some(dec!(50)),
            payment_days: vec![27, 28, 29],
            first_payment: due,
            next_payment_date: Some(due),
            subscription_id: Some(linked.id),
            is_active: true,
            notes: None,
            logo_url: None,
            created_at: chrono::DateTime::UNIX_EPOCH,
            updated_at: chrono::DateTime::UNIX_EPOCH,
        };
        let manual = Debt {
            id: Uuid::new_v4(),
            debt_type: "manual".into(),
            first_payment: date(2026, 11, 30),
            subscription_id: None,
            next_payment_date: None,
            ..automatic.clone()
        };
        let paused = Debt {
            id: Uuid::new_v4(),
            is_active: false,
            ..manual.clone()
        };
        let upcoming =
            upcoming_payments(&[linked, budget], &[], &[automatic, manual, paused], today);
        let charges: Vec<_> = upcoming
            .into_iter()
            .map(|p| (p.kind, p.date.day(), p.amount))
            .collect();

        assert_eq!(
            charges,
            [
                (MoneyKind::Budget, 25, dec!(10)),
                (MoneyKind::Budget, 26, dec!(10)),
                (MoneyKind::Debt, 27, dec!(50)),
                (MoneyKind::Debt, 28, dec!(25)),
                (MoneyKind::Debt, 30, dec!(75)),
            ]
        );
    }

    #[test]
    fn category_budgets_group_charges_and_pending() {
        let main = account("Main");
        let main_id = main.id;
        let food = Category {
            id: Uuid::new_v4(),
            user_id: Uuid::new_v4(),
            name: "Food".into(),
            icon: Some("Utensils".into()),
            color: Some("#ef4444".into()),
            is_system: false,
            is_default: false,
            created_at: chrono::DateTime::UNIX_EPOCH,
            updated_at: chrono::DateTime::UNIX_EPOCH,
        };
        let food_id = food.id;
        let today = date(2026, 11, 21);
        let mut sub = subscription(
            main_id,
            dec!(10),
            "monthly",
            date(2026, 11, 25),
            Some(date(2026, 11, 25)),
            true,
        );
        sub.category_id = food_id;
        let mut txn = transaction(main_id, dec!(4), date(2026, 11, 22));
        txn.category_id = food_id;

        let plan = build_category_budgets(
            std::slice::from_ref(&food),
            &[sub],
            &[txn],
            2026,
            11,
            Some(today),
            &RatesState::default(),
        );
        assert_eq!(plan.len(), 1);
        assert_eq!(plan[0].name, "Food");
        assert_eq!(plan[0].amount, dec!(14));
        assert_eq!(plan[0].pending, dec!(14));
        assert_eq!(plan[0].charge_count, 2);
    }

    #[test]
    fn upcoming_payments_excludes_past_transactions_and_inactive_subscriptions() {
        let main = account("Main");
        let main_id = main.id;
        let today = date(2026, 11, 21);
        let subs = vec![subscription(
            main_id,
            dec!(10),
            "monthly",
            date(2026, 11, 20),
            Some(date(2026, 11, 25)),
            false,
        )];
        let txns = vec![transaction(main_id, dec!(4), date(2026, 11, 20))];
        assert!(upcoming_payments(&subs, &txns, &[], today).is_empty());
    }

    #[test]
    fn build_plan_includes_unassigned_bucket() {
        let today = date(2024, 6, 15);
        let orphan = subscription(
            Uuid::nil(),
            dec!(10),
            "monthly",
            date(2024, 6, 20),
            Some(date(2024, 6, 20)),
            true,
        );
        let plan = build_account_budgets(&[], &[orphan], &[], today, &RatesState::default());
        assert_eq!(plan.len(), 1);
        assert_eq!(plan[0].name, "No account");
        assert_eq!(plan[0].pending, dec!(10));
    }

    #[test]
    fn dashboard_converts_foreign_currency_totals() {
        let account = account("Main");
        let account_id = account.id;
        let today = date(2026, 5, 10);
        let mut usd = subscription(
            account_id,
            dec!(11),
            "monthly",
            date(2026, 5, 1),
            Some(date(2026, 5, 1)),
            true,
        );
        usd.currency = "USD".into();
        let mut rates = RatesState::default();
        rates.base = "EUR".into();
        rates.rates.insert("USD".into(), dec!(1.1));
        let plan = build_account_budgets(&[account], &[usd], &[], today, &rates);
        assert_eq!(plan[0].budget, dec!(10));
    }

    #[test]
    fn totals_and_ratio() {
        let plan = vec![
            AccountBudget {
                account_id: Uuid::new_v4(),
                name: "A".into(),
                color: "#000".into(),
                icon: "Tag".into(),
                subscriptions: dec!(10),
                manual: dec!(5),
                budget: dec!(15),
                pending: dec!(7.5),
                subscription_count: 1,
                manual_count: 1,
                pending_count: 1,
            },
            AccountBudget {
                account_id: Uuid::new_v4(),
                name: "B".into(),
                color: "#000".into(),
                icon: "Tag".into(),
                subscriptions: dec!(20),
                manual: dec!(0),
                budget: dec!(20),
                pending: dec!(30),
                subscription_count: 1,
                manual_count: 0,
                pending_count: 1,
            },
        ];
        assert_eq!(total_budget(&plan), dec!(35));
        assert_eq!(total_pending(&plan), dec!(37.5));
        assert_eq!(pending_ratio(dec!(35), dec!(37.5)), 100.0);
        assert_eq!(pending_ratio(dec!(20), dec!(10)), 50.0);
        assert_eq!(pending_ratio(dec!(0), dec!(10)), 0.0);
    }

    #[test]
    fn has_movements_ignores_empty_accounts() {
        let empty = AccountBudget {
            account_id: Uuid::new_v4(),
            name: "Empty".into(),
            color: "#000".into(),
            icon: "Tag".into(),
            subscriptions: Decimal::ZERO,
            manual: Decimal::ZERO,
            budget: Decimal::ZERO,
            pending: Decimal::ZERO,
            subscription_count: 0,
            manual_count: 0,
            pending_count: 0,
        };
        assert!(!empty.has_movements());
    }
    #[test]
    fn month_budgets_support_arbitrary_months() {
        let account = account("Main");
        let account_id = account.id;
        let sub = subscription(
            account_id,
            dec!(10),
            "monthly",
            date(2026, 1, 1),
            Some(date(2026, 1, 1)),
            true,
        );
        let plan = build_month_budgets(
            &[account],
            &[sub],
            &[],
            2026,
            6,
            None,
            &RatesState::default(),
        );
        assert_eq!(total_budget(&plan), dec!(10));
        assert_eq!(total_pending(&plan), dec!(0));
    }
}
