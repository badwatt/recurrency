//! One headline figure: a label, an icon, the value and a quiet caption.

use dioxus::prelude::*;

use crate::components::atoms::card::{Card, CardRadius};

/// The summary tiles that open a report, and any other headline figure.
#[component]
pub fn StatCard(
    label: String,
    icon: Element,
    value: String,
    #[props(default)] caption: String,
    /// Blur the value when amounts are hidden; a name or a count stays legible.
    #[props(default = true)]
    sensitive: bool,
    /// Extra classes for the value, e.g. a smaller size for a category name.
    #[props(default)]
    value_class: String,
    /// Shown on hover when the value is truncated.
    #[props(default)]
    value_title: String,
) -> Element {
    let value_class = if value_class.is_empty() {
        "text-2xl font-bold".to_string()
    } else {
        value_class
    };
    let sensitivity = if sensitive { "amount-sensitive" } else { "" };
    rsx! {
        Card { radius: CardRadius::Lg, class: "p-6",
            div { class: "flex items-center justify-between pb-2",
                span { class: "text-sm font-medium text-muted-foreground", {label} }
                span { class: "text-muted-foreground", {icon} }
            }
            p { class: "{sensitivity} {value_class}", title: "{value_title}", {value} }
            p { class: "text-xs text-muted-foreground", {caption} }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn stat_card_is_one_shared_tile() {
        let source = include_str!("stat_card.rs");
        let production = source.split("#[cfg(test)]").next().unwrap_or_default();
        assert!(production.contains("Card {"), "uses the shared card");
        assert!(production.contains("amount-sensitive"));
        assert!(production.contains("value_class"));
    }
}
