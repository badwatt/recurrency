use dioxus::prelude::*;
use dioxus_icons::lucide::{Pencil, Plus, Receipt, Trash};
use uuid::Uuid;

use crate::components::button::{Button, ButtonAlign, ButtonSize, ButtonVariant};
use crate::components::dialog::Dialog;
use crate::components::entity_dialog::{EditKind, EditTarget, EntityDialog};
use crate::components::logo_image_with_fallback;
use crate::components::month_picker::MonthPicker;
use crate::components::page_layout::PageLayout;
use crate::components::skeleton::{Skeleton, SkeletonCalendar};
use crate::models::subscription::CalendarItem;
use crate::pages::dashboard::{build_month_budgets, total_budget, total_pending};
use crate::pages::money_page::{MoneyKind, blank_target, edit_target_for, reload_money};
use crate::state::accounts::ACCOUNTS;
use crate::state::auth::AUTH;
use crate::state::categories::CATEGORIES;
use crate::state::preferences::PREFERENCES;
use crate::state::rates::RATES;
use crate::state::subscriptions::SUBSCRIPTIONS;
use crate::state::transactions::TRANSACTIONS;
use crate::storage::Storage;
use crate::utils::format::format_currency;
use crate::utils::icons::icon_display;
use chrono::{Datelike, Local, NaiveDate};

mod delete_dialog;
mod logic;
use delete_dialog::DeleteSubscriptionDialog;
pub use logic::*;

#[component]
fn CalendarNavigation(
    year: i32,
    month: u32,
    on_prev: EventHandler<MouseEvent>,
    on_next: EventHandler<MouseEvent>,
    on_pick: EventHandler<(i32, u32)>,
) -> Element {
    rsx! {
        // One control on the right: the month with its arrows inside.
        div { class: "w-full sm:w-auto",
            MonthPicker {
                year: year,
                month: month,
                on_change: move |(year, month): (i32, u32)| on_pick.call((year, month)),
                class: "min-w-0 w-full".to_string(),
                on_prev: move |event| on_prev.call(event),
                on_next: move |event| on_next.call(event),
            }
        }
    }
}

type MobileCalendarRow = (String, String, String, String, Option<String>, bool, bool);

#[component]
fn CalendarPaymentRow(
    id: String,
    name: String,
    date_str: String,
    amount_str: String,
    logo_url: Option<String>,
    is_past: bool,
    is_transaction: bool,
) -> Element {
    let row_class = if is_past {
        "rounded-lg border border-border bg-card p-3 opacity-55"
    } else {
        "rounded-lg border border-border bg-card p-3"
    };
    rsx! {
        div {
            class: row_class.to_string(),
            style: if is_past { "opacity: 0.55;" } else { "" },
            div { class: "flex items-center justify-between gap-3",
                div { class: "flex min-w-0 items-center gap-3",
                    div { class: "flex h-10 w-10 shrink-0 items-center justify-center rounded-full bg-primary/10",
                        if let Some(url) = logo_url {
                            {logo_image_with_fallback(&format!("month-{id}"), Some(url.as_str()), &name, "h-6 w-6 rounded object-contain")}
                        } else if is_transaction {
                            span { class: "text-primary", Receipt { size: 16 } }
                        } else {
                            span { class: "text-primary", {icon_credit_card()} }
                        }
                    }
                    div { class: "min-w-0",
                        p { class: "truncate font-medium", {name} }
                        p { class: "text-sm text-muted-foreground",
                            {date_str}
                            if is_transaction {
                                span { class: "ml-2 rounded-full bg-muted px-2 py-0.5 text-[10px] font-medium uppercase tracking-wide",
                                    "One-time"
                                }
                            }
                        }
                    }
                }
                p { class: "amount-sensitive shrink-0 text-lg font-semibold", {amount_str} }
            }
        }
    }
}

#[component]
pub fn CalendarPage() -> Element {
    let mut current_year = use_signal(|| Local::now().year());
    let mut current_month = use_signal(|| Local::now().month());
    let mut calendar_items = use_signal(Vec::<CalendarItem>::new);
    let mut is_loading = use_signal(|| false);
    let mut selected_day = use_signal(|| None::<(i32, u32, u32)>);

    // The same editor Money uses, opened on a record or on a pre-filled day.
    let mut edit_target = use_signal(|| None::<EditTarget>);

    // Delete confirmation state
    let mut delete_confirm_id = use_signal(|| None::<Uuid>);

    let year = current_year();
    let month = current_month();

    // Load calendar data — re-runs when year or month changes
    use_effect(move || {
        let year = current_year();
        let month = current_month();
        spawn(async move {
            is_loading.set(true);
            match Storage::calendar_month(year, month).await {
                Ok(items) => calendar_items.set(items),
                Err(e) => log::error!("Failed to fetch calendar: {}", e),
            }
            is_loading.set(false);
        });
    });

    // Ensure subscriptions are loaded for category lookups and edit actions
    use_effect(move || {
        spawn(async move {
            let state = SUBSCRIPTIONS();
            if !state.is_loading && state.subscriptions.is_empty() && state.error.is_none() {
                SUBSCRIPTIONS.write().set_loading();
                match Storage::list_subscriptions().await {
                    Ok(data) => SUBSCRIPTIONS.write().set_data(data),
                    Err(e) => SUBSCRIPTIONS.write().set_error(e.to_string()),
                }
            }
        });
    });

    // Ensure categories are loaded for the edit dialog.
    use_effect(move || {
        spawn(async move {
            let state = CATEGORIES();
            if !state.is_loading && state.categories.is_empty() && state.error.is_none() {
                CATEGORIES.write().set_loading();
                match Storage::list_categories().await {
                    Ok(data) => CATEGORIES.write().set_data(data),
                    Err(e) => CATEGORIES.write().set_error(e.to_string()),
                }
            }
        });
    });

    // Ensure accounts are loaded for calendar lookups.
    use_effect(move || {
        spawn(async move {
            let state = ACCOUNTS();
            if !state.is_loading && state.accounts.is_empty() && state.error.is_none() {
                ACCOUNTS.write().set_loading();
                match Storage::list_accounts().await {
                    Ok(data) => ACCOUNTS.write().set_data(data),
                    Err(e) => ACCOUNTS.write().set_error(e.to_string()),
                }
            }
        });
    });

    use_future(move || async move {
        let state = TRANSACTIONS();
        if !state.is_loading && state.transactions.is_empty() && state.error.is_none() {
            TRANSACTIONS.write().set_loading();
            match Storage::list_transactions().await {
                Ok(data) => TRANSACTIONS.write().set_data(data),
                Err(e) => TRANSACTIONS.write().set_error(e.to_string()),
            }
        }
    });

    let currency = AUTH().currency().to_string();
    let first_day = PREFERENCES().first_day_of_week().to_string();
    let items = calendar_items();
    let entries = calendar_entries(&items, &TRANSACTIONS().transactions, year, month);
    let total = calendar_month_total(&entries);
    let total_display = format_currency(total, &currency);
    let today_date = Local::now().date_naive();
    let viewing_current_month = year == today_date.year() && month == today_date.month();
    let month_start = NaiveDate::from_ymd_opt(year, month, 1);
    let (pending_from, pending_label) = if viewing_current_month {
        (Some(today_date), "Pending from today")
    } else if (year, month) > (today_date.year(), today_date.month()) {
        (
            month_start.and_then(|date| date.pred_opt()),
            "Pending this month",
        )
    } else {
        (None, "Pending")
    };
    let plan = build_month_budgets(
        &ACCOUNTS().accounts,
        &SUBSCRIPTIONS().subscriptions,
        &TRANSACTIONS().transactions,
        year,
        month,
        pending_from,
        &RATES(),
    );
    let month_budget = total_budget(&plan);
    let month_pending = total_pending(&plan);
    let month_budget_display = format_currency(month_budget, &currency);
    let month_pending_display = format_currency(month_pending, &currency);
    let days = calendar_days(year, month, &first_day);
    let now = Local::now().date_naive();
    let weekday_headers = if first_day == "sunday" {
        WEEKDAYS_SUNDAY
    } else {
        WEEKDAYS_MONDAY
    };

    // Pre-compute day cells for desktop grid. The last week is padded with
    // blanks: a grid that ends early leaves the month looking cut in half.
    let mut day_cells: Vec<Option<CalendarDayCellInfo>> = days
        .iter()
        .map(|d| d.map(|d| calendar_day_cell_info(&entries, year, month, d, &currency)))
        .collect();
    while !day_cells.len().is_multiple_of(7) {
        day_cells.push(None);
    }

    // Split the mobile list so upcoming payments stay visible above the
    // already-processed payments from the same month.
    let mut upcoming: Vec<_> = entries.iter().collect();
    upcoming.sort_by_key(|entry| entry.date);
    let today = now;
    let mobile_rows: Vec<MobileCalendarRow> = upcoming
        .iter()
        .map(|entry| {
            (
                entry.key(),
                entry.name.clone(),
                entry.date.format("%a, %b %e").to_string(),
                format_currency(entry.amount, &entry.currency),
                entry.logo_url.clone(),
                entry.date < today,
                entry.kind == CalendarEntryKind::Transaction,
            )
        })
        .collect();
    let (past_display, upcoming_display): (Vec<_>, Vec<_>) =
        mobile_rows.into_iter().partition(|row| row.5);

    let go_prev = move |_| {
        let (y, m) = if current_month() == 1 {
            (current_year() - 1, 12)
        } else {
            (current_year(), current_month() - 1)
        };
        current_year.set(y);
        current_month.set(m);
    };

    let go_next = move |_| {
        let (y, m) = if current_month() == 12 {
            (current_year() + 1, 1)
        } else {
            (current_year(), current_month() + 1)
        };
        current_year.set(y);
        current_month.set(m);
    };

    let go_prev_mobile = move |_| {
        let (y, m) = if current_month() == 1 {
            (current_year() - 1, 12)
        } else {
            (current_year(), current_month() - 1)
        };
        current_year.set(y);
        current_month.set(m);
    };
    let go_next_mobile = move |_| {
        let (y, m) = if current_month() == 12 {
            (current_year() + 1, 1)
        } else {
            (current_year(), current_month() + 1)
        };
        current_year.set(y);
        current_month.set(m);
    };

    let pick_month = move |(y, m): (i32, u32)| {
        current_year.set(y);
        current_month.set(m);
    };
    let pick_month_mobile = pick_month;

    // Selected day dialog data: gather CalendarItems with full display info
    let selected_day_items: Vec<(CalendarEntry, String, String, String)> = selected_day()
        .map(|(sy, sm, sd)| {
            let day_refs = entries_for_day(&entries, sy, sm, sd);
            day_refs
                .iter()
                .map(|entry| {
                    let account_name = entry_account_name(entry);
                    let account_icon = entry_account_icon(entry);
                    let account_color = entry_account_color(entry);
                    ((*entry).clone(), account_name, account_icon, account_color)
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    let selected_day_label = selected_day()
        .map(|(sy, sm, sd)| {
            format!(
                "{} {} {}",
                MONTH_NAMES.get(sm as usize).unwrap_or(&""),
                sd,
                sy
            )
        })
        .unwrap_or_default();

    // Handler: open edit dialog for a subscription
    let mut handle_edit = move |sub_id: Uuid| {
        edit_target.set(edit_target_for(MoneyKind::Subscription, sub_id));
    };
    let mut open_new = move |day: NaiveDate| {
        let mut target = blank_target(EditKind::Subscription);
        target.date = day;
        target.has_date = true;
        target.recurrence.days = vec![day.day() as u8];
        edit_target.set(Some(target));
    };
    let day_action = selected_day()
        .and_then(|(year, month, day)| NaiveDate::from_ymd_opt(year, month, day))
        .map(|day| {
            rsx! {
                Button {
                    variant: ButtonVariant::Primary,
                    size: ButtonSize::Sm,
                    aria_label: Some("Add payment on this day".to_string()),
                    onclick: move |_| {
                        selected_day.set(None);
                        open_new(day);
                    },
                    Plus { size: 14 }
                    "Add payment"
                }
            }
        });

    // Handler: open delete confirmation
    let mut handle_delete_request = move |sub_id: Uuid| {
        delete_confirm_id.set(Some(sub_id));
    };

    rsx! {
        PageLayout {
            title: "Calendar".to_string(),
            subtitle: "Upcoming payments".to_string(),
            actions: rsx! {},

            div { class: "grid grid-cols-1 gap-3 sm:grid-cols-2",
                div { class: "rounded-xl border border-border/60 bg-card p-4",
                    p { class: "text-xs font-medium uppercase tracking-[0.14em] text-muted-foreground", "Transfer this month" }
                    p { class: "amount-sensitive mt-2 font-mono text-2xl font-bold tabular-nums", {month_budget_display} }
                }
                div { class: "rounded-xl border border-border/60 bg-card p-4",
                    p { class: "text-xs font-medium uppercase tracking-[0.14em] text-muted-foreground", {pending_label.to_string()} }
                    p { class: if month_pending > rust_decimal::Decimal::ZERO { "amount-sensitive mt-2 font-mono text-2xl font-bold tabular-nums" } else { "amount-sensitive mt-2 font-mono text-2xl font-bold tabular-nums text-muted-foreground" }, {month_pending_display} }
                }
            }

            // Mobile: month navigation + upcoming/past lists
            div { class: "md:hidden space-y-4",
                div { class: "rounded-xl border border-border/60 bg-card p-2",
                    CalendarNavigation {
                        year: current_year(),
                        month: current_month(),
                        on_prev: go_prev_mobile,
                        on_next: go_next_mobile,
                        on_pick: pick_month_mobile,
                    }
                }
                div { class: "flex items-center justify-between",
                    h2 { class: "flex items-center gap-2 text-lg font-semibold",
                        {icon_calendar()}
                        "Payments this month"
                    }
                    p { class: "amount-sensitive text-lg font-bold", {total_display} }
                }

                {if is_loading() {
                    rsx! {
                        div { class: "space-y-2",
                            for _ in 0..3 {
                                div { class: "rounded-lg border border-border bg-card p-3",
                                    div { class: "flex items-center gap-3",
                                        Skeleton { class: "h-10 w-10 rounded-full" }
                                        div { class: "flex-1 space-y-1.5",
                                            Skeleton { class: "h-4 w-32" }
                                            Skeleton { class: "h-3 w-24" }
                                        }
                                        Skeleton { class: "h-5 w-16" }
                                    }
                                }
                            }
                        }
                    }
                } else if upcoming_display.is_empty() && past_display.is_empty() {
                    rsx! {
                        div { class: "rounded-lg border border-border bg-card py-8 text-center text-muted-foreground",
                            "No payments scheduled this month"
                        }
                    }
                } else {
                    rsx! {
                        div { class: "space-y-4",
                            div { class: "space-y-2",
                                div { class: "flex items-center justify-between",
                                    h3 { class: "text-xs font-semibold uppercase tracking-[0.14em] text-muted-foreground",
                                        "Upcoming"
                                    }
                                    if !upcoming_display.is_empty() {
                                        span { class: "text-xs text-muted-foreground", {payment_count_label(upcoming_display.len())} }
                                    }
                                }
                                if upcoming_display.is_empty() {
                                    p { class: "rounded-lg border border-dashed border-border/60 bg-muted/10 px-3 py-4 text-center text-sm text-muted-foreground",
                                        "No upcoming payments left this month"
                                    }
                                } else {
                                    for (id, name, date_str, amount_str, logo_url, is_past, is_transaction) in &upcoming_display {
                                        CalendarPaymentRow {
                                            key: "{id}",
                                            id: id.clone(),
                                            name: name.clone(),
                                            date_str: date_str.clone(),
                                            amount_str: amount_str.clone(),
                                            logo_url: logo_url.clone(),
                                            is_past: *is_past,
                                            is_transaction: *is_transaction,
                                        }
                                    }
                                }
                            }
                            if !past_display.is_empty() {
                                div { class: "space-y-2 border-t border-border/60 pt-4",
                                    div { class: "flex items-center justify-between",
                                        h3 { class: "text-xs font-semibold uppercase tracking-[0.14em] text-muted-foreground",
                                            "Past"
                                        }
                                        span { class: "text-xs text-muted-foreground", {payment_count_label(past_display.len())} }
                                    }
                                    for (id, name, date_str, amount_str, logo_url, is_past, is_transaction) in &past_display {
                                        CalendarPaymentRow {
                                            key: "{id}",
                                            id: id.clone(),
                                            name: name.clone(),
                                            date_str: date_str.clone(),
                                            amount_str: amount_str.clone(),
                                            logo_url: logo_url.clone(),
                                            is_past: *is_past,
                                            is_transaction: *is_transaction,
                                        }
                                    }
                                }
                            }
                        }
                    }
                }}
            }

            // Desktop: Full calendar
            div { class: "hidden md:block rounded-xl bg-card/80 border border-border/40",
                // Navigation header
                div { class: "border-b border-border p-4",
                    CalendarNavigation {
                        year: current_year(),
                        month: current_month(),
                        on_prev: go_prev,
                        on_next: go_next,
                        on_pick: pick_month,
                    }
                }

                // Calendar grid
                div { class: "p-4",
                    {if is_loading() {
                        rsx! { SkeletonCalendar {} }
                    } else {
                        rsx! {
                            div { class: "grid grid-cols-[repeat(7,minmax(0,1fr))] gap-px bg-border",
                                // Weekday headers
                                for day_name in weekday_headers {
                                    {rsx! {
                                        div { class: "min-w-0 bg-muted p-2 text-center text-sm font-medium text-muted-foreground",
                                            {day_name.to_string()}                                        }
                                    }}
                                }
                                // Day cells
                                for (idx, cell) in day_cells.iter().enumerate() {
                                    {match cell {
                                        None => rsx! {
                                            div { key: "{idx}", class: "min-h-[100px] min-w-0 overflow-hidden bg-muted/30 cursor-default p-2" }
                                        },
                                        Some(info) => {
                                            let d = info.day;
                                            let today_cls = if info.is_today {
                                                "mb-1 flex h-7 w-7 items-center justify-center rounded-full text-sm bg-primary text-primary-foreground font-bold"
                                            } else {
                                                "mb-1 flex h-7 w-7 items-center justify-center rounded-full text-sm"
                                            };
                                            let cell_cls = if info.is_today {
                                                "relative group min-h-[100px] min-w-0 overflow-hidden bg-card p-2 hover:bg-muted/50 cursor-pointer border border-primary"
                                            } else {
                                                "relative group min-h-[100px] min-w-0 overflow-hidden bg-card p-2 hover:bg-muted/50 cursor-pointer"
                                            };
                                            // Format date for pre-filling the subscription form
                                            let formatted_date = format!("{:04}-{:02}-{:02}", year, month, d);
                                            // Empty days go straight to the add dialog;
                                            // days with payments open the detail modal.
                                            let empty_day = calendar_day_cell_is_empty(info);
                                            let cell_date = formatted_date.clone();
                                            rsx! {
                                                div {
                                                    key: "{idx}",
                                                    class: cell_cls.to_string(),
                                                    onclick: move |_| {
                                                        if empty_day {
                                                            if let Ok(day) = cell_date.parse() {
                                                                open_new(day);
                                                            }
                                                        } else {
                                                            selected_day.set(Some((year, month, d)));
                                                        }
                                                    },
                                                    // Day number
                                                    div { class: today_cls.to_string(), {d.to_string()} }
                                                    // Add subscription button (top-right, visible on hover)
                                                    Button {
                                                        variant: ButtonVariant::Unstyled,
                                                        size: ButtonSize::Unstyled,
                                                        align: ButtonAlign::Center,
                                                        class: "absolute right-1 top-1 hidden h-6 w-6 items-center justify-center rounded-md bg-primary text-primary-foreground opacity-0 transition-opacity hover:bg-primary/80 group-hover:flex group-hover:opacity-100".to_string(),
                                                        title: Some(format!("Add subscription for {formatted_date}")),
                                                        onclick: move |e: MouseEvent| {
                                                            e.stop_propagation();
                                                            if let Ok(day) = formatted_date.parse() {
                                                                open_new(day);
                                                            }
                                                        },
                                                        "+"
                                                    }
                                                    // Items
                                                    div { class: "space-y-1",
                                                        for item in &info.items {
                                                            {rsx! {
                                                                div {
                                                                    key: "{item.key}",
                                                                    class: if item.is_past {
                                                                        "flex items-center gap-1 rounded bg-primary/10 px-1 py-0.5 text-xs opacity-50"
                                                                    } else if item.kind == CalendarEntryKind::Transaction {
                                                                        "flex items-center gap-1 rounded bg-muted px-1 py-0.5 text-xs"
                                                                    } else {
                                                                        "flex items-center gap-1 rounded bg-primary/10 px-1 py-0.5 text-xs"
                                                                    },
                                                                    title: item.title_str.to_string(),
                                                                    if let Some(url) = &item.logo_url {
                                                                        {logo_image_with_fallback(&format!("cal-{}", item.key), Some(url.as_str()), &item.name, "h-4 w-4 rounded object-contain")
                                                                        }
                                                                    } else if item.kind == CalendarEntryKind::Transaction {
                                                                        span { class: "shrink-0", Receipt { size: 14 } }
                                                                    } else {
                                                                        span { class: "shrink-0", {icon_credit_card()} }
                                                                    }
                                                                    span { class: "truncate", {item.name.to_string()} }
                                                                    span { class: "amount-sensitive ml-auto shrink-0 font-medium", {item.amount_str.to_string()} }
                                                                }
                                                            }}
                                                        }
                                                        if info.extra_count > 0 {
                                                            div { class: "text-xs text-muted-foreground",
                                                                "+{info.extra_count} more"
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }}
                                }
                            }
                        }
                    }}

                    // Legend
                    div { class: "mt-4 flex items-center gap-4 text-sm text-muted-foreground",
                        div { class: "flex items-center gap-2",
                            div { class: "h-4 w-4 rounded-full bg-primary" }
                            span { "Today" }
                        }
                        div { class: "flex items-center gap-2",
                            div { class: "h-4 w-4 rounded bg-primary/10" }
                            span { "Payment due" }
                        }
                        div { class: "flex items-center gap-2",
                            div { class: "h-4 w-4 rounded bg-primary/10 opacity-50" }
                            span { "Completed" }
                        }
                        div { class: "flex items-center gap-2",
                            div { class: "h-4 w-4 rounded bg-muted" }
                            span { "One-time" }
                        }
                    }
                }
            }

            // Day detail modal using Dialog component
            Dialog {
                open: selected_day().is_some(),
                on_close: move |_| selected_day.set(None),
                title: selected_day_label,
                header_action: day_action,
                {rsx! {
                    if selected_day_items.is_empty() {
                        p { class: "text-muted-foreground text-center py-4", "No payments scheduled" }
                    } else {
                        div { class: "space-y-3",
                            for (item, cat_name, cat_icon, cat_color) in &selected_day_items {
                                {rsx! {
                                    div {
                                        key: "{item.key()}",
                                        class: if item.date < now { "rounded-lg border border-border p-4 space-y-2 opacity-50" } else { "rounded-lg border border-border p-4 space-y-2" },
                                        // Top row: name + amount
                                        div { class: "flex items-start justify-between gap-2",
                                            div { class: "flex-1 min-w-0",
                                                p { class: "font-semibold truncate", {item.name.to_string()} }
                                                div { class: "flex items-center gap-2 mt-1 flex-wrap",
                                                    span {
                                                        class: "inline-flex items-center rounded-full px-2 py-0.5 text-xs font-normal",
                                                        style: "color: {cat_color}; background-color: {cat_color}15;",
                                                        {icon_display(cat_icon)}
                                                        {cat_name.to_string()}
                                                    }
                                                    span { class: "text-xs text-muted-foreground",
                                                        "{format_frequency(&item.frequency)}"
                                                    }
                                                }
                                            }
                                            p { class: "amount-sensitive text-lg font-bold shrink-0",
                                                "{format_currency(item.amount, &item.currency)}"
                                            }
                                        }
                                        if item.kind == CalendarEntryKind::Subscription {
                                            div { class: "flex items-center gap-2 pt-1",
                                                Button {
                                                    variant: ButtonVariant::Outline,
                                                    size: ButtonSize::Sm,
                                                    onclick: {
                                                        let sub_id = item.id;
                                                        move |_| handle_edit(sub_id)
                                                    },
                                                    Pencil { size: 14 }
                                                    "Edit"
                                                }
                                                Button {
                                                    variant: ButtonVariant::Outline,
                                                    size: ButtonSize::Sm,
                                                    class: "text-red-600 hover:bg-red-50 dark:hover:bg-red-950",
                                                    onclick: {
                                                        let sub_id = item.id;
                                                        move |_| handle_delete_request(sub_id)
                                                    },
                                                    Trash { size: 14 }
                                                    "Delete"
                                                }
                                            }
                                        }
                                    }
                                }}
                            }
                        }
                    }
                }}
            }

            EntityDialog {
                target: edit_target,
                on_saved: move |_| {
                    spawn(async move {
                        reload_money().await;
                        if let Ok(items) = Storage::calendar_month(current_year(), current_month()).await {
                            calendar_items.set(items);
                        }
                    });
                },
            }

            // Delete confirmation dialog
            if delete_confirm_id().is_some() {
                DeleteSubscriptionDialog {
                    confirm_id: delete_confirm_id,
                    calendar_items: calendar_items,
                    current_year: current_year,
                    current_month: current_month,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
