use chrono::{Datelike, Local, NaiveDate};
use dioxus::prelude::*;
use dioxus_icons::lucide::{CalendarDays, Clock, Info, X};
use rust_decimal::Decimal;

use crate::components::button::{Button, ButtonSize, ButtonVariant};
use crate::components::field::Field;
use crate::components::input::Input;
use crate::components::molecules::month_picker::month_label;
use crate::components::molecules::select_menu::{SelectMenu, SelectOption};
use crate::models::subscription::{AnnualDate, Recurrence};

const UNITS: [(&str, &str); 4] = [
    ("day", "day"),
    ("week", "week"),
    ("month", "month"),
    ("year", "year"),
];

const WEEKDAYS: [(&str, u8, &str); 7] = [
    ("Mon", 1, "1"),
    ("Tue", 2, "2"),
    ("Wed", 3, "3"),
    ("Thu", 4, "4"),
    ("Fri", 5, "5"),
    ("Sat", 6, "6"),
    ("Sun", 7, "7"),
];

fn chip(active: bool) -> &'static str {
    if active {
        "inline-flex h-8 min-w-8 items-center justify-center rounded-md bg-primary px-2 text-xs font-medium text-primary-foreground"
    } else {
        "inline-flex h-8 min-w-8 items-center justify-center rounded-md border border-border/60 bg-muted/20 px-2 text-xs font-medium text-foreground transition-colors hover:bg-muted"
    }
}

fn unit_caption(unit: &str, interval: u16) -> String {
    if interval == 1 {
        match unit {
            "day" => "CHARGES DAILY".to_string(),
            "week" => "CHARGES WEEKLY".to_string(),
            "year" => "CHARGES YEARLY".to_string(),
            _ => "CHARGES MONTHLY".to_string(),
        }
    } else {
        format!("EVERY {interval} {}S", unit.to_uppercase())
    }
}

fn annual_date_label(date: &AnnualDate) -> String {
    let month = month_label(2000, u32::from(date.month));
    let month = month.split_whitespace().next().unwrap_or("");
    format!("{} {month}", date.day)
}

fn schedule_value(recurrence: &Recurrence) -> String {
    match recurrence.unit.as_str() {
        "day" => format!(
            "Every {} day{}",
            recurrence.interval.max(1),
            if recurrence.interval.max(1) == 1 {
                ""
            } else {
                "s"
            }
        ),
        "week" => {
            let labels = recurrence
                .weekdays
                .iter()
                .filter_map(|day| {
                    WEEKDAYS
                        .iter()
                        .find(|(_, value, _)| value == day)
                        .map(|(label, _, _)| *label)
                })
                .collect::<Vec<_>>();
            if labels.is_empty() {
                "Every week".to_string()
            } else {
                labels.join(" · ")
            }
        }
        "year" => {
            let labels = recurrence
                .dates
                .iter()
                .map(annual_date_label)
                .collect::<Vec<_>>();
            if labels.is_empty() {
                "Once a year".to_string()
            } else {
                labels.join(" · ")
            }
        }
        _ => {
            let labels = recurrence
                .days
                .iter()
                .map(|day| {
                    if *day == 0 {
                        "Last day".to_string()
                    } else {
                        day.to_string()
                    }
                })
                .collect::<Vec<_>>();
            if labels.is_empty() {
                "One day a month".to_string()
            } else {
                labels.join(" · ")
            }
        }
    }
}

fn first_charge_label(first_payment: &str, recurrence: Recurrence) -> String {
    let date = NaiveDate::parse_from_str(first_payment.trim(), "%Y-%m-%d").unwrap_or_else(|_| {
        crate::utils::recurrence::first_scheduled_charge(Local::now().date_naive(), recurrence)
    });
    date.format("%d/%m/%Y").to_string()
}

/// The billing schedule: a card with the cadence, the first charge, the
/// interval and the charges selected inside the unit.
#[component]
pub fn BillingSchedule(recurrence: Signal<Recurrence>, first_payment: Signal<String>) -> Element {
    let mut recurrence = recurrence;
    let value = recurrence();
    let unit = value.unit.clone();
    let interval = value.interval.max(1);
    let mut annual_day = use_signal(|| "1".to_string());
    let mut annual_month = use_signal(|| "1".to_string());
    let mut annual_amount = use_signal(String::new);
    let mut annual_amount_error = use_signal(String::new);

    use_effect(move || {
        let mut current = recurrence();
        if current.unit == "week" && current.weekdays.is_empty() {
            let date = NaiveDate::parse_from_str(first_payment().trim(), "%Y-%m-%d")
                .unwrap_or_else(|_| Local::now().date_naive());
            current.weekdays = vec![date.weekday().number_from_monday() as u8];
            recurrence.set(current);
        }
    });
    use_effect(move || {
        let mut current = recurrence();
        if current.unit == "year" && current.dates.is_empty() {
            let today = Local::now().date_naive();
            current.dates = vec![AnnualDate {
                month: today.month() as u8,
                day: today.day() as u8,
                amount: None,
            }];
            recurrence.set(current);
        }
    });

    let mut set_unit = move |next: String| {
        let mut current = recurrence();
        current.unit = next;
        recurrence.set(current);
    };
    let mut toggle_weekday = move |day: u8| {
        let mut current = recurrence();
        if let Some(index) = current.weekdays.iter().position(|value| *value == day) {
            current.weekdays.remove(index);
        } else {
            current.weekdays.push(day);
            current.weekdays.sort_unstable();
        }
        recurrence.set(current);
    };
    let mut toggle_day = move |day: u8| {
        let mut current = recurrence();
        if let Some(index) = current.days.iter().position(|value| *value == day) {
            current.days.remove(index);
        } else {
            current.days.push(day);
            current.days.sort_unstable();
        }
        recurrence.set(current);
    };
    let select_all_days = move |_| {
        let mut current = recurrence();
        current.days = (1..=31u8).collect();
        recurrence.set(current);
    };
    let clear_days = move |_| {
        let mut current = recurrence();
        current.days.clear();
        recurrence.set(current);
    };
    let day = annual_day().parse::<u8>().unwrap_or(1);
    let month = annual_month().parse::<u8>().unwrap_or(1);
    let matches_date = move |date: &AnnualDate| date.day == day && date.month == month;
    let date_action = if value.dates.iter().any(matches_date) {
        "Update annual date"
    } else {
        "Add annual date"
    };
    let save_date = move |_| {
        let input = annual_amount();
        let input = input.trim();
        let amount = if input.is_empty() {
            None
        } else if let Some(amount) = crate::utils::format::parse_amount(&input)
            && amount >= Decimal::ZERO
        {
            Some(amount)
        } else {
            annual_amount_error.set("Enter a non-negative amount or leave it empty.".to_string());
            return;
        };
        let mut current = recurrence();
        if let Some(date) = current.dates.iter_mut().find(|date| matches_date(date)) {
            date.amount = amount;
        } else {
            current.dates.push(AnnualDate { month, day, amount });
        }
        recurrence.set(current);
        annual_amount_error.set(String::new());
    };

    rsx! {
        div { class: "space-y-4 rounded-xl border border-border/70 bg-card p-4",
            div { class: "flex items-center gap-3",
                div { class: "flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-primary/10 text-primary",
                    CalendarDays { size: 20 }
                }
                div { class: "min-w-0",
                    p { class: "text-sm font-semibold", "Billing schedule *" }
                    p { class: "text-xs text-muted-foreground",
                        "Choose when it repeats and when the first charge happens."
                    }
                }
            }

            div { class: "grid gap-2 sm:grid-cols-2",
                div { class: "flex items-center gap-3 rounded-lg border border-primary/20 bg-primary/5 p-3",
                    div { class: "flex h-8 w-8 shrink-0 items-center justify-center rounded-lg bg-primary/10 text-primary",
                        CalendarDays { size: 16 }
                    }
                    div { class: "min-w-0",
                        p { class: "text-[10px] font-semibold uppercase tracking-[0.12em] text-muted-foreground",
                            {unit_caption(&unit, interval)}
                        }
                        p { class: "truncate text-sm font-semibold", {schedule_value(&recurrence())} }
                    }
                }
                div { class: "flex items-center gap-3 rounded-lg border border-border/60 bg-muted/20 p-3",
                    div { class: "flex h-8 w-8 shrink-0 items-center justify-center rounded-lg bg-muted text-foreground",
                        Clock { size: 16 }
                    }
                    div { class: "min-w-0",
                        p { class: "text-[10px] font-semibold uppercase tracking-[0.12em] text-muted-foreground",
                            "FIRST CHARGE"
                        }
                        p { class: "text-sm font-semibold", {first_charge_label(&first_payment(), value)} }
                    }
                }
            }

            div { class: "space-y-2",
                p { class: "text-[10px] font-semibold uppercase tracking-[0.12em] text-muted-foreground",
                    "REPEAT EVERY"
                }
                div { class: "flex items-end gap-3",
                    div { class: "w-24 shrink-0",
                        Field { label: "Interval",
                            Input {
                                value: interval.to_string(),
                                r#type: "text",
                                inputmode: "numeric",
                                on_input: move |raw: String| {
                                    let mut current = recurrence();
                                    current.interval = raw.trim().parse::<u16>().unwrap_or(1).max(1);
                                    recurrence.set(current);
                                },
                            }
                        }
                    }
                    div { class: "min-w-0 flex-1",
                        Field { label: "Unit",
                            SelectMenu {
                                value: unit.clone(),
                                options: UNITS
                                    .iter()
                                    .map(|(value, label)| SelectOption::new(*value, *label))
                                    .collect::<Vec<_>>(),
                                on_change: move |next: String| set_unit(next),
                                searchable: false,
                                class: "w-full",
                            }
                        }
                    }
                }
            }

            if unit == "week" {
                div { class: "space-y-2",
                    div { class: "flex items-center justify-between gap-2",
                        p { class: "text-sm font-medium", "Charge on these days" }
                        div { class: "flex items-center gap-2 text-xs text-primary",
                            button { r#type: "button", onclick: move |_| {
                                let mut current = recurrence();
                                current.weekdays = (1..=7u8).collect();
                                recurrence.set(current);
                            }, "Select all" }
                            button { r#type: "button", onclick: move |_| {
                                let mut current = recurrence();
                                current.weekdays.clear();
                                recurrence.set(current);
                            }, "Clear" }
                        }
                    }
                    div { class: "flex flex-wrap gap-1",
                        for (label, value, _) in WEEKDAYS {
                            button {
                                key: "{value}",
                                r#type: "button",
                                class: chip(recurrence().weekdays.contains(&value)),
                                onclick: move |_| toggle_weekday(value),
                                {label}
                            }
                        }
                    }
                }
            }

            if unit == "month" {
                div { class: "space-y-2",
                    div { class: "flex items-center justify-between gap-2",
                        p { class: "text-sm font-medium", "Charge on these days" }
                        div { class: "flex items-center gap-2 text-xs text-primary",
                            button { r#type: "button", onclick: select_all_days, "Select all" }
                            button { r#type: "button", onclick: clear_days, "Clear" }
                        }
                    }
                    div { class: "flex flex-wrap gap-1",
                        for day in 1..=31u8 {
                            button {
                                key: "{day}",
                                r#type: "button",
                                class: chip(recurrence().days.contains(&day)),
                                onclick: move |_| toggle_day(day),
                                {day.to_string()}
                            }
                        }
                        button {
                            r#type: "button",
                            class: chip(recurrence().days.contains(&0)),
                            onclick: move |_| toggle_day(0),
                            "Last day"
                        }
                    }
                    p { class: "text-[11px] text-muted-foreground",
                        "Days 29-31 use 'last day' for short months. Each selected day is a separate charge."
                    }
                }
            }

            if unit == "day" {
                div { class: "flex items-center gap-2 rounded-lg border border-primary/20 bg-primary/5 p-3 text-xs text-muted-foreground",
                    Info { size: 14 }
                    "Charges every selected number of days from the activation date."
                }
            }

            if unit == "year" {
                div { class: "space-y-2",
                    p { class: "text-sm font-medium", "Annual dates" }
                    p { class: "text-xs text-muted-foreground", "Each date creates one charge every year." }
                    div { class: "flex flex-wrap gap-1",
                        for date in recurrence().dates {
                            {
                                let label = annual_date_label(&date);
                                let chip_label = if let Some(amount) = date.amount {
                                    format!("{label} · {amount}")
                                } else {
                                    label
                                };
                                let edit_label = format!("Edit {chip_label}");
                                rsx! {
                                    span {
                                        key: "{date.month}-{date.day}",
                                        class: "inline-flex items-center gap-1 rounded-md bg-muted/40 px-2 py-1 text-xs",
                                        button {
                                            r#type: "button",
                                            aria_label: edit_label,
                                            class: "hover:text-primary",
                                            onclick: move |_| {
                                                annual_day.set(date.day.to_string());
                                                annual_month.set(date.month.to_string());
                                                annual_amount.set(date.amount.map(|amount| amount.to_string()).unwrap_or_default());
                                                annual_amount_error.set(String::new());
                                            },
                                            {chip_label}
                                        }
                                        button {
                                            r#type: "button",
                                            aria_label: "Remove date".to_string(),
                                            class: "text-muted-foreground hover:text-foreground",
                                            onclick: move |_| {
                                                let mut current = recurrence();
                                                current.dates.retain(|entry| {
                                                    !(entry.day == date.day && entry.month == date.month)
                                                });
                                                recurrence.set(current);
                                            },
                                            X { size: 12 }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    div { class: "grid grid-cols-2 gap-2 sm:grid-cols-3",
                        Field { label: "Day",
                            Input {
                                value: annual_day(),
                                r#type: "text",
                                inputmode: "numeric",
                                on_input: move |value: String| annual_day.set(value),
                            }
                        }
                        Field { label: "Month",
                            Input {
                                value: annual_month(),
                                r#type: "text",
                                inputmode: "numeric",
                                on_input: move |value: String| annual_month.set(value),
                            }
                        }
                        Field {
                            class: "col-span-2 sm:col-span-1",
                            label: "Amount (optional)",
                            hint: "Uses the base amount when empty.",
                            error: annual_amount_error(),
                            Input {
                                value: annual_amount(),
                                r#type: "text",
                                inputmode: "decimal",
                                placeholder: "Same amount",
                                on_input: move |value: String| {
                                    annual_amount.set(value);
                                    annual_amount_error.set(String::new());
                                },
                            }
                        }
                    }
                    Button {
                        variant: ButtonVariant::Outline,
                        size: ButtonSize::Sm,
                        aria_label: Some(date_action.to_string()),
                        onclick: save_date,
                        {date_action}
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_caption_names_a_repeated_week() {
        let weekly = Recurrence {
            interval: 2,
            unit: "week".to_string(),
            ..Default::default()
        };
        assert_eq!(unit_caption(&weekly.unit, weekly.interval), "EVERY 2 WEEKS");
    }

    #[test]
    fn a_month_without_days_charges_once() {
        let monthly = Recurrence {
            interval: 1,
            unit: "month".to_string(),
            days: Vec::new(),
            ..Default::default()
        };
        assert_eq!(schedule_value(&monthly), "One day a month");
    }
}
