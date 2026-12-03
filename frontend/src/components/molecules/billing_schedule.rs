use dioxus::prelude::*;
use dioxus_icons::lucide::X;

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

const WEEKDAYS: [(&str, &str); 7] = [
    ("1", "Mon"),
    ("2", "Tue"),
    ("3", "Wed"),
    ("4", "Thu"),
    ("5", "Fri"),
    ("6", "Sat"),
    ("7", "Sun"),
];

fn chip(active: bool) -> &'static str {
    if active {
        "inline-flex h-8 min-w-8 items-center justify-center rounded-md bg-primary px-2 text-xs font-medium text-primary-foreground"
    } else {
        "inline-flex h-8 min-w-8 items-center justify-center rounded-md bg-muted/40 px-2 text-xs font-medium text-foreground transition-colors hover:bg-muted"
    }
}

/// NSH's billing schedule: every N days, weeks, months or years, and — for the
/// unit that needs them — the day, the weekday or the annual date.
#[component]
pub fn BillingSchedule(recurrence: Signal<Recurrence>) -> Element {
    let mut recurrence = recurrence;
    let value = recurrence();
    let unit = value.unit.clone();
    let interval = value.interval.max(1);
    let mut annual_day = use_signal(|| "1".to_string());
    let mut annual_month = use_signal(|| "1".to_string());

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
    let mut add_date = move |_| {
        let day: u8 = annual_day().parse().unwrap_or(1);
        let month: u8 = annual_month().parse().unwrap_or(1);
        let mut current = recurrence();
        if !current
            .dates
            .iter()
            .any(|date| date.day == day && date.month == month)
        {
            current.dates.push(AnnualDate {
                month,
                day,
                amount: None,
            });
            recurrence.set(current);
        }
    };

    rsx! {
        div { class: "space-y-3 rounded-xl border border-border/60 p-3",
            div { class: "flex items-end gap-2",
                Field { label: "Every",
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

            if unit == "week" {
                Field { label: "Charge days",
                    div { class: "flex flex-wrap gap-1",
                        for (value, label) in WEEKDAYS {
                            button {
                                key: "{value}",
                                r#type: "button",
                                class: chip(recurrence().weekdays.contains(&value.parse::<u8>().unwrap_or(0))),
                                onclick: move |_| toggle_weekday(value.parse::<u8>().unwrap_or(1)),
                                {label}
                            }
                        }
                    }
                }
            }

            if unit == "month" {
                Field { label: "Charge days",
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
                }
            }

            if unit == "year" {
                Field { label: "Annual dates",
                    div { class: "space-y-2",
                        div { class: "flex flex-wrap gap-1",
                            for date in recurrence().dates {
                                span {
                                    key: "{date.month}-{date.day}",
                                    class: "inline-flex items-center gap-1 rounded-md bg-muted/40 px-2 py-1 text-xs",
                                    {format!("{} {}", date.day, month_label(2000, u32::from(date.month)).split(' ').next().unwrap_or(""))}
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
                        div { class: "flex items-end gap-2",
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
                            Button {
                                variant: ButtonVariant::Outline,
                                size: ButtonSize::Sm,
                                onclick: add_date,
                                "Add"
                            }
                        }
                    }
                }
            }

            p { class: "text-[11px] text-muted-foreground",
                {format!(
                    "{} · {}",
                    if unit == "day" { "Charges" } else { "Recurring" },
                    today_label(&recurrence())
                )}
            }
        }
    }
}

/// A short sentence for the current recurrence.
fn today_label(recurrence: &Recurrence) -> String {
    let interval = recurrence.interval.max(1);
    let unit = match recurrence.unit.as_str() {
        "day" => "day",
        "week" => "week",
        "year" => "year",
        _ => "month",
    };
    if interval == 1 {
        format!("every {unit}")
    } else {
        format!("every {interval} {unit}s")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_caption_reads_the_recurrence() {
        let weekly = Recurrence {
            interval: 2,
            unit: "week".to_string(),
            ..Default::default()
        };
        assert_eq!(today_label(&weekly), "every 2 weeks");
    }
}
