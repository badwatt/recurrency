use dioxus::prelude::*;
use uuid::Uuid;

use crate::components::button::{Button, ButtonSize, ButtonVariant, IconButton};
use crate::components::color_picker::ColorField;
use crate::components::field::Field;
use crate::components::input::Input;
use crate::storage::provider::Storage;
use crate::utils::icons::ICON_NAMES;
use dioxus_icons::lucide::X;

/// Icons built at once. The grid grows by this many rows as the reader nears
/// its end, so opening the card never constructs the whole catalogue.
const ICON_PAGE: usize = 48;

/// The two things that are only a name, a colour and an icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelKind {
    Account,
    Category,
}

impl LabelKind {
    fn label(self) -> &'static str {
        match self {
            Self::Account => "account",
            Self::Category => "category",
        }
    }
}

/// Which record the editor opens: none means it is being created.
#[derive(Debug, Clone, PartialEq)]
pub struct LabelTarget {
    pub kind: LabelKind,
    pub id: Option<Uuid>,
    pub name: String,
    pub color: String,
    pub icon: String,
}

impl LabelTarget {
    /// A new account or category, seeded with the text the user already typed.
    pub fn new(kind: LabelKind, name: String) -> Self {
        let (icon, color) = match kind {
            LabelKind::Account => ("Wallet", "#6366f1"),
            LabelKind::Category => ("Tag", "#6366f1"),
        };
        Self {
            kind,
            id: None,
            name,
            color: color.to_string(),
            icon: icon.to_string(),
        }
    }
}

/// One dialog for an account and for a category, creating or editing.
/// `on_saved` receives the new record's id when the dialog created it.
#[component]
pub fn LabelDialog(
    target: Signal<Option<LabelTarget>>,
    on_saved: EventHandler<Option<Uuid>>,
    /// Whether an outside click closes this card instead of passing through.
    #[props(default)]
    dismiss_on_outside: bool,
) -> Element {
    let mut name = use_signal(String::new);
    let mut color = use_signal(String::new);
    let mut icon = use_signal(String::new);
    let mut icon_search = use_signal(String::new);
    let mut icon_limit = use_signal(|| ICON_PAGE);
    // The grid arrives a frame after the card so opening it stays instant.
    let mut icons_ready = use_signal(|| false);
    let mut saving = use_signal(|| false);
    crate::state::back::use_closes_on_back("new label", target().is_some(), move || {
        target.set(None)
    });
    let mut error = use_signal(String::new);

    use_effect(move || {
        let Some(record) = target() else {
            return;
        };
        name.set(record.name.clone());
        color.set(record.color.clone());
        icon.set(record.icon.clone());
        icon_limit.set(ICON_PAGE);
        error.set(String::new());
    });

    use_effect(use_reactive!(|(target,)| {
        if target().is_none() {
            icons_ready.set(false);
            return;
        }
        icons_ready.set(false);
        spawn(async move {
            let frame = document::eval(
                "new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve(null))))",
            );
            let _ = frame.join::<serde_json::Value>().await;
            icons_ready.set(true);
        });
    }));

    let Some(record) = target() else {
        return rsx! {};
    };
    let kind = record.kind;
    let id = record.id;
    let editing = id.is_some();
    let saving_value = saving();

    let save = move |_| {
        if name().trim().is_empty() {
            error.set("The name cannot be empty".to_string());
            return;
        }
        saving.set(true);
        let name_value = name().trim().to_string();
        let color_value = color();
        let icon_value = icon();
        spawn(async move {
            let saved = match (kind, id) {
                (LabelKind::Account, Some(id)) => Storage::update_account(
                    &id,
                    &crate::models::account::UpdateAccountRequest {
                        name: Some(name_value),
                        icon: Some(icon_value),
                        color: Some(color_value),
                    },
                )
                .await
                .map(|_| None),
                (LabelKind::Category, Some(id)) => Storage::update_category(
                    &id,
                    &crate::models::category::UpdateCategoryRequest {
                        name: Some(name_value),
                        icon: Some(icon_value),
                        color: Some(color_value),
                    },
                )
                .await
                .map(|_| None),
                (LabelKind::Account, None) => {
                    Storage::create_account(&crate::models::account::CreateAccountRequest {
                        name: name_value,
                        icon: Some(icon_value),
                        color: Some(color_value),
                    })
                    .await
                    .map(|created| Some(created.id))
                }
                (LabelKind::Category, None) => {
                    Storage::create_category(&crate::models::category::CreateCategoryRequest {
                        name: name_value,
                        icon: Some(icon_value),
                        color: Some(color_value),
                    })
                    .await
                    .map(|created| Some(created.id))
                }
            };
            match saved {
                Ok(created) => {
                    match kind {
                        LabelKind::Account => {
                            if let Ok(data) = Storage::list_accounts().await {
                                crate::state::accounts::ACCOUNTS.write().set_data(data);
                            }
                        }
                        LabelKind::Category => {
                            if let Ok(data) = Storage::list_categories().await {
                                crate::state::categories::CATEGORIES.write().set_data(data);
                            }
                        }
                    }
                    target.set(None);
                    on_saved.call(created);
                }
                Err(failure) => error.set(failure.to_string()),
            }
            saving.set(false);
        });
    };

    let title = if editing {
        format!("Edit {}", kind.label())
    } else {
        format!("New {}", kind.label())
    };
    let card_class = if dismiss_on_outside {
        "fixed inset-0 z-[60] flex items-center justify-center p-4"
    } else {
        "pointer-events-none fixed inset-0 z-[60] flex items-center justify-center p-4"
    };

    rsx! {
        // Inline creation keeps its existing pass-through behavior. Dashboard
        // edits intercept the outside click without dimming the page.
        div {
            class: card_class,
            onclick: move |_| {
                if dismiss_on_outside {
                    target.set(None);
                }
            },
            div {
                class: "pointer-events-auto w-full max-w-sm overflow-hidden rounded-xl border border-border bg-card shadow-2xl",
                onclick: move |e| e.stop_propagation(),
                div { class: "flex items-start justify-between gap-3 border-b border-border px-4 py-3",
                    h2 { class: "text-base font-semibold text-foreground", {title} }
                    IconButton {
                        label: "Close".to_string(),
                        size: ButtonSize::IconSm,
                        onclick: move |_| target.set(None),
                        X { size: 16 }
                    }
                }
                div { class: "space-y-3 p-4",
                    Field { label: "Name", required: true,
                        Input {
                            value: name(),
                            on_input: move |value: String| name.set(value),
                        }
                    }
                    ColorField {
                        value: color,
                        label: "Colour".to_string(),
                        name: Some(name()),
                        icon: Some(icon()),
                    }
                    Field { label: "Icon",
                        Input {
                            value: icon_search(),
                            placeholder: "Search icons".to_string(),
                            on_input: move |value: String| {
                                icon_search.set(value);
                                icon_limit.set(ICON_PAGE);
                            },
                        }
                        div {
                            class: "mt-2 grid max-h-36 grid-cols-8 gap-1 overflow-y-auto rounded-md border border-border/60 p-1.5",
                            onscroll: move |event| {
                                if event.scroll_top() + f64::from(event.client_height())
                                    >= f64::from(event.scroll_height()) - 24.0
                                {
                                    icon_limit.set(icon_limit() + ICON_PAGE);
                                }
                            },
                            if icons_ready() {
                                for option in icon_matches(&icon_search()).into_iter().take(icon_limit()) {
                                button {
                                    key: "{option}",
                                    r#type: "button",
                                    title: (*option).to_string(),
                                    aria_label: (*option).to_string(),
                                    aria_pressed: (icon() == *option).to_string(),
                                    class: if icon() == *option {
                                        "flex h-8 w-8 items-center justify-center rounded-md bg-primary/15 text-primary ring-1 ring-primary/40"
                                    } else {
                                        "flex h-8 w-8 items-center justify-center rounded-md text-muted-foreground transition-colors hover:bg-muted hover:text-foreground"
                                    },
                                    onclick: move |_| icon.set((*option).to_string()),
                                    {crate::utils::icons::icon_display(option)}
                                }
                                }
                            }
                        }
                    }
                    if !error().is_empty() {
                        p { class: "text-sm text-red-500", {error()} }
                    }
                }
                div { class: "flex justify-end gap-2 border-t border-border px-4 py-3",
                    Button {
                        variant: ButtonVariant::Outline,
                        size: ButtonSize::Sm,
                        onclick: move |_| target.set(None),
                        "Cancel"
                    }
                    Button {
                        variant: ButtonVariant::Primary,
                        size: ButtonSize::Sm,
                        disabled: saving_value,
                        onclick: save,
                        if saving_value { "Saving…" } else { "Save" }
                    }
                }
            }
        }
    }
}

/// Icons whose name contains the search text, case-insensitively.
fn icon_matches(search: &str) -> Vec<&'static str> {
    let needle = search.trim().to_lowercase();
    ICON_NAMES
        .iter()
        .copied()
        .filter(|name| needle.is_empty() || name.to_lowercase().contains(&needle))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::unit::handler_harness::{html, settle, type_into};

    #[test]
    fn bounds_the_initial_icon_grid_but_searches_the_whole_catalog() {
        fn editor() -> Element {
            let target = use_signal(|| {
                Some(LabelTarget {
                    kind: LabelKind::Account,
                    id: None,
                    name: "Fixture".into(),
                    color: String::new(),
                    icon: String::new(),
                })
            });
            rsx! { LabelDialog { target, on_saved: move |_| {} } }
        }
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("test runtime");
        runtime.block_on(async {
            let mut dom = VirtualDom::new(editor);
            dom.rebuild_in_place();
            settle(&mut dom).await;
            let initial = html(&dom);
            type_into(&mut dom, "Search icons", "ZapOff").await;
            let searched = html(&dom);

            assert!(
                !initial.contains("aria-label=\"ZapOff\"")
                    && searched.contains("aria-label=\"ZapOff\"")
            );
        });
    }
}
