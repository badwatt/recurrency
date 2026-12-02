use chrono::NaiveDate;
use dioxus::prelude::*;
use lucide_dioxus::{Eye, EyeOff, Receipt, Repeat, Wallet};
use rust_decimal::Decimal;
use uuid::Uuid;

use crate::components::badge::{Badge, BadgeVariant};
use crate::components::card::Card;
use crate::components::empty_state::EmptyState;
use crate::components::page_header::PageHeader;
use crate::components::search_input::SearchInput;
use crate::state::debts::DEBTS;
use crate::state::money_search::MONEY_SEARCH;
use crate::state::subscriptions::SUBSCRIPTIONS;
use crate::state::transactions::TRANSACTIONS;
use crate::utils::dates::format_display_date;
use crate::utils::format::format_currency;

/// Everything the user pays for is money: a subscription, a debt or a one-off
/// payment. One screen, one list, and a chip to narrow it down.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MoneyKind {
    #[default]
    All,
    Subscription,
    Debt,
    OneOff,
}

impl MoneyKind {
    const ALL: [Self; 4] = [Self::All, Self::Subscription, Self::Debt, Self::OneOff];

    fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Subscription => "Subscriptions",
            Self::Debt => "Debts",
            Self::OneOff => "One-off payments",
        }
    }

    fn matches(self, kind: Self) -> bool {
        self == Self::All || self == kind
    }
}

/// One row of the money list, whatever it came from.
struct MoneyItem {
    id: Uuid,
    kind: MoneyKind,
    name: String,
    amount: Decimal,
    currency: String,
    date: NaiveDate,
    active: bool,
    logo_url: Option<String>,
}

fn items() -> Vec<MoneyItem> {
    let subs = SUBSCRIPTIONS();
    let txns = TRANSACTIONS();
    let debts = DEBTS();

    let mut items: Vec<MoneyItem> = subs
        .subscriptions
        .iter()
        .map(|sub| MoneyItem {
            id: sub.id,
            kind: MoneyKind::Subscription,
            name: sub.name.clone(),
            amount: sub.amount,
            currency: sub.currency.clone(),
            date: sub.start_date,
            active: sub.is_active,
            logo_url: sub.logo_url.clone(),
        })
        .chain(debts.debts.iter().map(|debt| MoneyItem {
            id: debt.id,
            kind: MoneyKind::Debt,
            name: debt.name.clone(),
            amount: debt.remaining_amount,
            currency: debt.currency.clone(),
            date: debt.start_date,
            active: debt.remaining_amount > Decimal::ZERO,
            logo_url: debt.logo_url.clone(),
        }))
        .chain(txns.transactions.iter().map(|txn| MoneyItem {
            id: txn.id,
            kind: MoneyKind::OneOff,
            name: txn.name.clone(),
            amount: txn.amount,
            currency: txn.currency.clone(),
            date: txn.date,
            active: true,
            logo_url: txn.logo_url.clone(),
        }))
        .collect();

    // Soonest first, and what is still owed before what is already paid.
    items.sort_by(|a, b| b.active.cmp(&a.active).then_with(|| a.date.cmp(&b.date)));
    items
}

#[component]
pub fn MoneyPage() -> Element {
    let mut filter = use_signal(|| MoneyKind::All);

    let mut inactive_only = use_signal(|| false);
    let needle = MONEY_SEARCH().trim().to_lowercase();
    let kind = filter();
    let all = items();
    let counts = [MoneyKind::Subscription, MoneyKind::Debt, MoneyKind::OneOff].map(|wanted| {
        (
            wanted,
            all.iter().filter(|item| item.kind == wanted).count(),
        )
    });
    let count_of = |wanted: MoneyKind| {
        counts
            .iter()
            .find(|(kind, _)| *kind == wanted)
            .map(|(_, count)| *count)
            .unwrap_or_default()
    };
    let visible: Vec<MoneyItem> = all
        .into_iter()
        .filter(|item| kind.matches(item.kind))
        .filter(|item| !inactive_only() || !item.active)
        .filter(|item| needle.is_empty() || item.name.to_lowercase().contains(&needle))
        .collect();

    rsx! {
        div { class: "space-y-6",
            PageHeader {
                title: "Money".to_string(),
                subtitle: "Subscriptions, debts and one-off payments, in one place".to_string(),
                actions: rsx! {
                    SearchInput {
                        value: MONEY_SEARCH(),
                        on_input: move |value: String| *MONEY_SEARCH.write() = value,
                        placeholder: "Search".to_string(),
                        aria_label: "Search money".to_string(),
                        class: "w-full sm:w-64",
                    }
                },
            }

            div { class: "flex flex-wrap items-center gap-2",
                for option in MoneyKind::ALL {
                    button {
                        key: "{option:?}",
                        r#type: "button",
                        class: if filter() == option {
                            "inline-flex h-9 items-center gap-2 rounded-full border border-primary/40 bg-primary/10 px-4 text-sm font-medium text-foreground"
                        } else {
                            "inline-flex h-9 items-center gap-2 rounded-full border border-border/60 px-4 text-sm text-muted-foreground transition-colors hover:text-foreground"
                        },
                        onclick: move |_| filter.set(option),
                        {option.label()}
                        if option != MoneyKind::All {
                            span { class: "text-xs tabular-nums text-muted-foreground",
                                {count_of(option).to_string()}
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
            }

            if visible.is_empty() {
                EmptyState {
                    title: "Nothing here yet".to_string(),
                    description: "Add a subscription, a debt or a one-off payment to see it here.".to_string(),
                }
            } else {
                div { class: "grid gap-4 sm:grid-cols-2 lg:grid-cols-3",
                    for item in visible {
                        Card { key: "{item.id}", class: "flex flex-col gap-3 p-5",
                            div { class: "flex items-start justify-between gap-3",
                                div { class: "flex items-center gap-2",
                                    span { class: "text-muted-foreground",
                                        match item.kind {
                                            MoneyKind::Subscription => rsx! { Repeat { size: 16 } },
                                            MoneyKind::Debt => rsx! { Wallet { size: 16 } },
                                            _ => rsx! { Receipt { size: 16 } },
                                        }
                                    }
                                    h2 { class: "truncate font-semibold", "{item.name}" }
                                }
                                Badge {
                                    variant: if item.active { BadgeVariant::Secondary } else { BadgeVariant::Muted },
                                    {if item.active { item.kind.label() } else { "Inactive" }}
                                }
                            }
                            div { class: "flex items-baseline justify-between gap-2",
                                span { class: "text-xl font-bold tracking-tight",
                                    {format_currency(item.amount, &item.currency)}
                                }
                                span { class: "text-xs text-muted-foreground",
                                    {format_display_date(&item.date)}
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

    #[test]
    fn a_kind_matches_itself_and_all_matches_everything() {
        assert!(MoneyKind::All.matches(MoneyKind::Debt));
        assert!(MoneyKind::Debt.matches(MoneyKind::Debt));
        assert!(!MoneyKind::Debt.matches(MoneyKind::OneOff));
    }

    #[test]
    fn one_off_payments_are_never_labelled_transactions() {
        assert_eq!(MoneyKind::OneOff.label(), "One-off payments");
    }
}
