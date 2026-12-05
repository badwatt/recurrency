use dioxus::prelude::*;
use dioxus_icons::lucide::ChevronDown;

/// The four kinds of money the editor's title can switch between.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoneyTitleKind {
    Subscription,
    Budget,
    OneOff,
    Debt,
    Amortization,
}

impl MoneyTitleKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Subscription => "Subscription",
            Self::Budget => "Budget",
            Self::OneOff => "One-off payment",
            Self::Debt => "Debt",
            Self::Amortization => "Amortization",
        }
    }

    fn description(self) -> &'static str {
        match self {
            Self::Subscription => "A recurring service",
            Self::Budget => "A recurring plan",
            Self::OneOff => "A single payment",
            Self::Debt => "Money to pay down",
            Self::Amortization => "A payment towards a debt",
        }
    }

    const ALL: [Self; 5] = [
        Self::Subscription,
        Self::Budget,
        Self::OneOff,
        Self::Debt,
        Self::Amortization,
    ];
}

/// The shell's dialog title: the kind is a word with a chevron, not a select.
#[component]
pub fn MoneyTitle(
    verb: String,
    kind: MoneyTitleKind,
    on_change: EventHandler<MoneyTitleKind>,
) -> Element {
    let mut open = use_signal(|| false);
    crate::state::back::use_closes_on_back("title menu", open(), move || open.set(false));

    rsx! {
        div { class: "relative flex items-center gap-2",
            span { class: "text-lg font-semibold text-foreground", {verb} }
            button {
                r#type: "button",
                aria_label: "Choose the kind of money".to_string(),
                aria_expanded: if open() { "true" } else { "false" },
                class: "inline-flex items-center gap-1 text-lg font-semibold text-primary underline-offset-4 hover:underline",
                onclick: move |_| open.toggle(),
                {kind.label()}
                ChevronDown { size: 16 }
            }
            if open() {
                div {
                    class: "fixed inset-0 z-40",
                    onclick: move |_| open.set(false),
                }
                div {
                    class: "absolute left-0 top-full z-50 mt-2 w-64 overflow-hidden rounded-xl border border-border/60 bg-card shadow-xl",
                    onclick: move |event| event.stop_propagation(),
                    for option in MoneyTitleKind::ALL {
                        button {
                            key: "{option.label()}",
                            r#type: "button",
                            class: "block w-full px-3 py-2 text-left transition-colors hover:bg-muted",
                            onclick: move |_| {
                                open.set(false);
                                if option != kind {
                                    on_change.call(option);
                                }
                            },
                            div { class: "text-sm font-medium", {option.label()} }
                            div { class: "text-xs text-muted-foreground", {option.description()} }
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

    #[test]
    fn the_kinds_name_the_four_money_types() {
        assert_eq!(MoneyTitleKind::Budget.label(), "Budget");
        assert_eq!(MoneyTitleKind::OneOff.label(), "One-off payment");
    }
}
