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

/// Which record the editor is opening.
#[derive(Debug, Clone, PartialEq)]
pub struct LabelTarget {
    pub kind: LabelKind,
    pub id: Uuid,
    pub name: String,
    pub color: String,
    pub icon: String,
}

/// One dialog for an account and for a category.
#[component]
pub fn LabelDialog(target: Signal<Option<LabelTarget>>, on_saved: EventHandler<()>) -> Element {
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
    let saving_value = saving();
    let icon_options = ICON_NAMES
        .iter()
        .map(|name| SelectOption::new(*name, *name))
        .collect::<Vec<_>>();

    let save = move |_| {
        if name().trim().is_empty() {
            error.set("The name cannot be empty".to_string());
            return;
        }
        saving.set(true);
        let name_value = name();
        let color_value = color();
        let icon_value = icon();
        spawn(async move {
            let saved = match kind {
                LabelKind::Account => {
                    let request = crate::models::account::UpdateAccountRequest {
                        name: Some(name_value),
                        icon: Some(icon_value),
                        color: Some(color_value),
                    };
                    Storage::update_account(&id, &request).await.map(|_| ())
                }
                LabelKind::Category => {
                    let request = crate::models::category::UpdateCategoryRequest {
                        name: Some(name_value),
                        icon: Some(icon_value),
                        color: Some(color_value),
                    };
                    Storage::update_category(&id, &request).await.map(|_| ())
                }
            };
            match saved {
                Ok(()) => {
                    target.set(None);
                    on_saved.call(());
                }
                Err(failure) => error.set(failure.to_string()),
            }
            saving.set(false);
        });
    };

    rsx! {
        Dialog {
            open: true,
            on_close: move |_| target.set(None),
            title: format!("Edit {}", kind.label()),
            footer: Some(rsx! {
                div { class: "flex justify-end gap-2",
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
