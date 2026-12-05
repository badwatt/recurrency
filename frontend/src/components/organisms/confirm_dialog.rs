//! The one confirmation dialog: a sentence, Cancel and the accepting action.

use dioxus::prelude::*;

use crate::components::button::{Button, ButtonSize, ButtonVariant};
use crate::components::dialog::Dialog;

/// Asks before a destructive action, with the shared dialog shell and footer.
#[component]
pub fn ConfirmDialog(
    open: bool,
    title: String,
    description: String,
    confirm_label: String,
    /// Spoken name for the accepting button; the label alone can be vague.
    #[props(default)]
    confirm_aria_label: String,
    #[props(default = false)] busy: bool,
    on_confirm: EventHandler<()>,
    on_cancel: EventHandler<()>,
) -> Element {
    let label = if busy {
        "Working…".to_string()
    } else {
        confirm_label
    };
    let aria_label = if confirm_aria_label.is_empty() {
        label.clone()
    } else {
        confirm_aria_label
    };
    rsx! {
        Dialog {
            open,
            on_close: move |_| on_cancel.call(()),
            title,
            footer: Some(rsx! {
                Button {
                    variant: ButtonVariant::Outline,
                    size: ButtonSize::Sm,
                    disabled: busy,
                    onclick: move |_| on_cancel.call(()),
                    "Cancel"
                }
                Button {
                    variant: ButtonVariant::Destructive,
                    size: ButtonSize::Sm,
                    disabled: busy,
                    aria_label: Some(aria_label),
                    onclick: move |_| on_confirm.call(()),
                    {label}
                }
            }),
            p { class: "text-sm text-muted-foreground", {description} }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn confirmation_uses_the_shared_dialog_and_footer() {
        let source = include_str!("confirm_dialog.rs");
        let production = source.split("#[cfg(test)]").next().unwrap_or_default();
        assert!(production.contains("Dialog {"));
        assert!(production.contains("footer: Some(rsx!"));
        assert!(production.contains("ButtonVariant::Destructive"));
        assert!(production.contains("ButtonVariant::Outline"));
        assert!(production.contains("on_cancel.call(())"), "Cancel closes");
    }
}
