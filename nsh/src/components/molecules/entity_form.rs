//! Name, icon and colour form shared by Settings and the inline entity
//! creation flow of Account/Category selects.

use nsh_base::{button, theme};
use nsh_core::prelude::*;

use crate::components::color_picker::color_picker;
use crate::components::field::{FieldProps, field};
use crate::components::input::text_input;

/// Everything an account or category can wear: the picker searches these.
pub const ENTITY_ICONS: &[&str] = &[
    "wallet",
    "tag",
    "receipt",
    "card",
    "credit-card",
    "banknote",
    "piggy-bank",
    "coins",
    "dollar-sign",
    "euro",
    "pound-sterling",
    "landmark",
    "subscriptions",
    "transactions",
    "debts",
    "hand-coins",
    "calendar",
    "calendar-days",
    "clock",
    "alarm-clock",
    "timer",
    "reports",
    "chart-column",
    "chart-pie",
    "chart-line",
    "trending",
    "settings",
    "sliders",
    "database",
    "server",
    "cloud",
    "hard-drive",
    "bell",
    "mail",
    "send",
    "phone",
    "smartphone",
    "monitor",
    "laptop",
    "cpu",
    "gamepad",
    "tv",
    "music",
    "headphones",
    "mic",
    "camera",
    "image",
    "film",
    "book",
    "notebook-pen",
    "notes",
    "file-text",
    "folder",
    "briefcase",
    "building",
    "house",
    "store",
    "shopping-bag",
    "shopping-cart",
    "package",
    "truck",
    "car",
    "bike",
    "plane",
    "train",
    "map-pin",
    "globe",
    "compass",
    "rocket",
    "zap",
    "flame",
    "droplet",
    "leaf",
    "tree",
    "sun",
    "moon",
    "star",
    "heart",
    "sparkles",
    "gift",
    "ticket",
    "key",
    "lock",
    "shield",
    "fingerprint",
    "user",
    "users",
    "baby",
    "paw-print",
    "dumbbell",
    "activity",
    "stethoscope",
    "pill",
    "graduation-cap",
    "palette",
    "brush",
    "scissors",
    "wrench",
    "hammer",
    "plug",
    "battery",
    "wifi",
    "bot",
    "info",
    "hash",
    "circle",
    "square",
];

pub struct EntityFormProps {
    pub name: Signal<String>,
    pub icon: Signal<String>,
    pub color: Signal<String>,
    pub error: Signal<String>,
}

pub fn entity_form(props: EntityFormProps) -> AnyElement {
    let EntityFormProps {
        name,
        icon,
        color,
        error,
    } = props;
    view()
        .w_full()
        .flex_col()
        .gap(px(12.0))
        .child(field(
            FieldProps::new("Name").required(),
            text_input(name, "Name").into_element(),
        ))
        .child(entity_icon_field(icon, color))
        .child(
            view()
                .w_full()
                .flex_col()
                .gap(px(8.0))
                .child(
                    text("Color")
                        .text_size(px(14.0))
                        .line_height(px(20.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || theme().foreground),
                )
                .child(color_picker(color)),
        )
        .child(
            when(
                move || !error.get().is_empty(),
                move || {
                    text(move || error.get())
                        .text_size(px(12.0))
                        .text_color(move || theme().destructive)
                        .into_element()
                },
            )
            .otherwise(|| view().h(px(0.0)).into_element()),
        )
        .into_element()
}

fn entity_icon_field(icon: Signal<String>, color: Signal<String>) -> AnyElement {
    let open = signal(false);
    let query = signal(String::new());
    let matches = move || {
        let needle = query.get().trim().to_lowercase();
        ENTITY_ICONS
            .iter()
            .filter(|name| needle.is_empty() || name.contains(&needle))
            .map(|name| (*name).to_string())
            .collect::<Vec<_>>()
    };
    view()
        .w_full()
        .flex_col()
        .gap(px(8.0))
        .child(
            view()
                .w_full()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    text("Icon")
                        .text_size(px(14.0))
                        .line_height(px(20.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || theme().foreground),
                )
                .child(
                    button()
                        .cursor_pointer()
                        .h(px(32.0))
                        .px(px(10.0))
                        .items_center()
                        .justify_center()
                        .rounded(px(6.0))
                        .border(px(1.0))
                        .border_color(move || theme().border)
                        .bg(move || theme().background)
                        .on_press(move || open.set(!open.get()))
                        .child(
                            text(move || {
                                if open.get() {
                                    "Hide icons"
                                } else {
                                    "Choose icon"
                                }
                            })
                            .text_size(px(12.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(move || theme().foreground),
                        ),
                ),
        )
        .child(
            view()
                .w_full()
                .flex_row()
                .items_center()
                .gap(px(10.0))
                .p(px(10.0))
                .rounded(px(8.0))
                .border(px(1.0))
                .border_color(move || theme().border.opacity(0.5))
                .child(crate::components::entity_icon::entity_icon_live(
                    icon, color, 34.0,
                ))
                .child(
                    text(move || icon.get())
                        .text_size(px(12.0))
                        .text_color(move || theme().muted_foreground),
                ),
        )
        .child(
            when(
                move || open.get(),
                move || {
                    view()
                        .w_full()
                        .flex_col()
                        .gap(px(8.0))
                        .p(px(8.0))
                        .rounded(px(8.0))
                        .border(px(1.0))
                        .border_color(move || theme().border)
                        .bg(move || theme().background)
                        .child(text_input(query, "Search icons"))
                        .child(
                            scroll().max_h(px(220.0)).child(
                                view()
                                    .w_full()
                                    .grid()
                                    .grid_template_columns(SharedString::from(
                                        "repeat(8, minmax(0, 1fr))",
                                    ))
                                    .gap(px(4.0))
                                    .child(each(
                                        matches,
                                        |name| name.clone(),
                                        move |name, _| {
                                            let value = name.get();
                                            let set_value = value.clone();
                                            let active_value = value.clone();
                                            let active = move || icon.get() == active_value;
                                            button()
                                .cursor_pointer()
                                .h(px(32.0))
                                .w_full()
                                .items_center()
                                .justify_center()
                                .rounded(px(5.0))
                                .border(px(1.0))
                                .border_color(move || {
                                    if active() {
                                        theme().primary
                                    } else {
                                        theme().border
                                    }
                                })
                                .on_press(move || icon.set(set_value.clone()))
                                .child(crate::components::entity_icon::entity_icon_colored(
                                    &value, color, 16.0,
                                ))
                                .into_element()
                                        },
                                    )),
                            ),
                        )
                        .into_element()
                },
            )
            .otherwise(|| view().h(px(0.0)).into_element()),
        )
        .into_element()
}
