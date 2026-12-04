use chrono::Datelike;
use dioxus::prelude::*;
use dioxus_icons::lucide::{ChevronLeft, ChevronRight};

const SHORT_MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

const LONG_MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// The month's name and year, the way the calendar headings read them.
pub fn month_label(year: i32, month: u32) -> String {
    let name = LONG_MONTHS
        .get(month.saturating_sub(1) as usize)
        .copied()
        .unwrap_or("Month");
    format!("{name} {year}")
}

/// A month-and-year picker: the year with arrows, the twelve months in a
/// three-column grid, and one way back to this month.
#[component]
pub fn MonthPicker(
    year: i32,
    month: u32,
    on_change: EventHandler<(i32, u32)>,
    #[props(default)] label: String,
    #[props(default)] class: String,
    #[props(default)] compact: bool,
    /// Hang the panel from the right edge: for a control that sits on the right.
    #[props(default)]
    align_right: bool,
    /// Draw the previous/next arrows inside the control instead of beside it.
    #[props(default)]
    on_prev: Option<EventHandler<MouseEvent>>,
    #[props(default)] on_next: Option<EventHandler<MouseEvent>>,
) -> Element {
    let mut open = use_signal(|| false);
    crate::state::back::use_closes_on_back("month picker", open(), move || open.set(false));
    let mut picker_year = use_signal(|| year);
    let today = chrono::Utc::now().date_naive();
    let shown = if label.is_empty() {
        month_label(year, month)
    } else {
        label
    };

    rsx! {
        div { class: "relative {class}",
            div { class: if compact {
                    "flex h-9 w-full items-center gap-0.5 rounded-full border border-border/60 bg-card px-1"
                } else {
                    "flex h-10 w-full min-w-0 items-center gap-0.5 rounded-full border border-border/60 bg-card px-1 sm:min-w-[200px]"
                },
                if let Some(previous) = on_prev {
                    button {
                        r#type: "button",
                        aria_label: "Previous month".to_string(),
                        class: "inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-full text-muted-foreground transition-colors hover:bg-muted hover:text-foreground",
                        onclick: move |event| previous.call(event),
                        ChevronLeft { size: 16 }
                    }
                }
                button {
                    r#type: "button",
                    aria_label: "Choose month".to_string(),
                    aria_expanded: if open() { "true" } else { "false" },
                    class: if compact {
                        "inline-flex h-8 min-w-0 flex-1 items-center justify-center gap-1 rounded-full px-2 text-sm font-semibold transition-colors hover:bg-muted"
                    } else {
                        "inline-flex h-8 min-w-0 flex-1 items-center justify-center gap-1 rounded-full px-3 text-base font-semibold transition-colors hover:bg-muted"
                    },
                    onclick: move |_| {
                        picker_year.set(year);
                        open.toggle();
                    },
                    {shown.clone()}
                }
                if let Some(next) = on_next {
                    button {
                        r#type: "button",
                        aria_label: "Next month".to_string(),
                        class: "inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-full text-muted-foreground transition-colors hover:bg-muted hover:text-foreground",
                        onclick: move |event| next.call(event),
                        ChevronRight { size: 16 }
                    }
                }
            }

            if open() {
                div {
                    class: "fixed inset-0 z-40",
                    onclick: move |_| open.set(false),
                }
                div {
                    class: if align_right {
                        "absolute right-0 top-[calc(100%+6px)] z-50 w-[268px] rounded-xl border border-border/60 bg-card p-2 shadow-xl"
                    } else {
                        "absolute left-0 top-[calc(100%+6px)] z-50 w-[268px] rounded-xl border border-border/60 bg-card p-2 shadow-xl"
                    },
                    onclick: move |event| event.stop_propagation(),
                    div { class: "flex w-full items-center justify-between",
                        button {
                            r#type: "button",
                            aria_label: "Previous year",
                            class: "inline-flex h-7 w-7 items-center justify-center rounded-md text-muted-foreground transition-colors hover:bg-muted hover:text-foreground",
                            onclick: move |_| picker_year.set(picker_year() - 1),
                            ChevronLeft { size: 14 }
                        }
                        span { class: "text-[15px] font-bold", {picker_year().to_string()} }
                        button {
                            r#type: "button",
                            aria_label: "Next year",
                            class: "inline-flex h-7 w-7 items-center justify-center rounded-md text-muted-foreground transition-colors hover:bg-muted hover:text-foreground",
                            onclick: move |_| picker_year.set(picker_year() + 1),
                            ChevronRight { size: 14 }
                        }
                    }

                    div { class: "mt-2 grid grid-cols-3 gap-1",
                        for value in 1..=12u32 {
                            button {
                                key: "{value}",
                                r#type: "button",
                                class: if year == picker_year() && month == value {
                                    "flex h-[34px] items-center justify-center rounded-md bg-primary text-xs font-medium text-primary-foreground"
                                } else {
                                    "flex h-[34px] items-center justify-center rounded-md bg-muted/30 text-xs font-medium text-foreground transition-colors hover:bg-muted"
                                },
                                onclick: move |_| {
                                    on_change.call((picker_year(), value));
                                    open.set(false);
                                },
                                {SHORT_MONTHS[(value - 1) as usize]}
                            }
                        }
                    }

                    button {
                        r#type: "button",
                        class: "mt-2 flex h-[34px] w-full items-center justify-center rounded-md border border-border text-xs font-medium transition-colors hover:bg-muted",
                        onclick: move |_| {
                            on_change.call((today.year(), today.month()));
                            open.set(false);
                        },
                        "This month"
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
    fn the_label_names_the_month_and_the_year() {
        assert_eq!(month_label(2026, 12), "December 2026");
        assert_eq!(month_label(2026, 1), "January 2026");
    }
}
