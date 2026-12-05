use dioxus::prelude::*;
use uuid::Uuid;

use crate::components::button::{Button, ButtonSize, ButtonVariant};
use crate::components::color_picker::ColorField;
use crate::components::dialog::Dialog;
use crate::components::field::Field;
use crate::components::input::Input;
use crate::storage::provider::Storage;
use crate::utils::icons::ICON_NAMES;

/// Icons built at once. The grid grows by this many as the reader nears its
/// end, so opening the editor never constructs the whole catalogue.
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

    /// The editor opened on a saved record.
    pub fn from_record(
        kind: LabelKind,
        id: Uuid,
        name: &str,
        color: Option<&str>,
        icon: Option<&str>,
    ) -> Self {
        Self {
            kind,
            id: Some(id),
            name: name.to_string(),
            color: color.unwrap_or("#6b7280").to_string(),
            icon: icon.unwrap_or("Tag").to_string(),
        }
    }
}

/// The one editor for an account and for a category, creating or editing,
/// shared by the dashboard, Settings and the inline create flow of a picker.
/// `on_saved` receives the new record's id when the editor created it.
#[component]
pub fn LabelDialog(
    target: Signal<Option<LabelTarget>>,
    on_saved: EventHandler<Option<Uuid>>,
) -> Element {
    let mut name = use_signal(String::new);
    let mut color = use_signal(String::new);
    let mut icon = use_signal(String::new);
    let mut icon_search = use_signal(String::new);
    let mut icon_limit = use_signal(|| ICON_PAGE);
    // The grid arrives a frame after the dialog so opening it stays instant.
    let mut icons_ready = use_signal(|| false);
    let mut saving = use_signal(|| false);
    let mut error = use_signal(String::new);

    use_effect(move || {
        let Some(record) = target() else {
            return;
        };
        name.set(record.name.clone());
        color.set(record.color.clone());
        icon.set(record.icon.clone());
        icon_search.set(String::new());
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
    let name_field = "label-editor-name";
    let icon_field = "label-editor-icon";

    rsx! {
        Dialog {
            open: true,
            on_close: move |_| target.set(None),
            title,
            footer: Some(rsx! {
                div { class: "flex flex-col-reverse gap-2 sm:flex-row sm:justify-end",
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
                Field { label: "Name", required: true, html_for: name_field,
                    Input {
                        id: name_field,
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
                Field { label: "Icon", html_for: icon_field,
                    Input {
                        id: icon_field,
                        value: icon_search(),
                        placeholder: "Search icons".to_string(),
                        on_input: move |value: String| {
                            icon_search.set(value);
                            icon_limit.set(ICON_PAGE);
                        },
                    }
                    div {
                        class: "mt-2 grid max-h-40 grid-cols-8 gap-1 overflow-y-auto rounded-md border border-border/60 p-1.5",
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
                    p { class: "text-sm text-red-500", role: "alert", {error()} }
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

    #[component]
    fn EditorHarness() -> Element {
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

    fn render() -> String {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("test runtime");
        runtime.block_on(async {
            let mut dom = VirtualDom::new(EditorHarness);
            dom.rebuild_in_place();
            settle(&mut dom).await;
            html(&dom)
        })
    }

    #[test]
    fn bounds_the_initial_icon_grid_but_searches_the_whole_catalog() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("test runtime");
        runtime.block_on(async {
            let mut dom = VirtualDom::new(EditorHarness);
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

    #[test]
    fn every_label_points_at_the_control_it_names() {
        let markup = render();

        assert!(markup.contains("for=\"label-editor-name\""));
        assert!(markup.contains("id=\"label-editor-name\""));
        assert!(markup.contains("for=\"label-editor-icon\""));
        assert!(markup.contains("id=\"label-editor-icon\""));
    }
}
