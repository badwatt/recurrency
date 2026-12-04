use dioxus::prelude::*;
use uuid::Uuid;

use crate::components::button::{Button, ButtonSize, ButtonVariant};
use crate::components::color_picker::ColorField;
use crate::components::dialog::Dialog;
use crate::components::field::Field;
use crate::components::input::Input;
use crate::components::select_menu::{SelectMenu, SelectOption};
use crate::storage::provider::Storage;
use crate::utils::icons::ICON_NAMES;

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
) -> Element {
    let mut name = use_signal(String::new);
    let mut color = use_signal(String::new);
    let mut icon = use_signal(String::new);
    let mut saving = use_signal(|| false);
    let mut error = use_signal(String::new);

    use_effect(move || {
        let Some(record) = target() else {
            return;
        };
        name.set(record.name.clone());
        color.set(record.color.clone());
        icon.set(record.icon.clone());
        error.set(String::new());
    });

    let Some(record) = target() else {
        return rsx! {};
    };
    let kind = record.kind;
    let id = record.id;
    let editing = id.is_some();
    let saving_value = saving();
    let icon_options = ICON_NAMES
        .iter()
        .map(|name| SelectOption::new(*name, *name))
        .collect::<Vec<_>>();

    let mut save = move |_| {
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

    rsx! {
        Dialog {
            open: true,
            on_close: move |_| target.set(None),
            title,
            footer: Some(rsx! {
                div { class: "flex justify-end gap-2",
                    Button {
                        variant: ButtonVariant::Outline,
                        size: ButtonSize::Sm,
                        onclick: move |e: MouseEvent| {
                            e.stop_propagation();
                            target.set(None);
                        },
                        "Cancel"
                    }
                    Button {
                        variant: ButtonVariant::Primary,
                        size: ButtonSize::Sm,
                        disabled: saving_value,
                        onclick: move |e: MouseEvent| {
                            e.stop_propagation();
                            save(e);
                        },
                        if saving_value { "Saving…" } else { "Save" }
                    }
                }
            }),
            div { class: "space-y-4",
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
                    SelectMenu {
                        value: icon(),
                        options: icon_options.clone(),
                        on_change: move |value: String| icon.set(value),
                        searchable: true,
                        class: "w-full",
                    }
                }
                if !error().is_empty() {
                    p { class: "text-sm text-red-500", {error()} }
                }
            }
        }
    }
}
