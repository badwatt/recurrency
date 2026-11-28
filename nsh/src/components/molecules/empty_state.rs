//! Empty list state with optional icon and action slot.

use nsh_base::theme;
use nsh_core::prelude::*;

pub fn empty_state(
    icon: impl Into<nsh_core::element::ImageSrc>,
    title: &'static str,
    description: &'static str,
    action: AnyElement,
) -> impl IntoElement {
    view()
        .w_full()
        .flex_col()
        .items_center()
        .gap(px(16.0))
        .min_h(px(226.0))
        .rounded(px(12.0))
        .border(px(1.0))
        .border_color(move || theme().border)
        .bg(move || theme().card)
        .p(px(32.0))
        .child(
            nsh_icon::icon(icon.into())
                .size(px(40.0))
                .text_color(move || theme().muted_foreground),
        )
        .child(
            view()
                .flex_col()
                .items_center()
                .gap(px(0.0))
                .child(
                    text(title)
                        .text_size(px(18.0))
                        .line_height(px(28.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || theme().foreground),
                )
                .child(
                    text(description)
                        .text_size(px(14.0))
                        .line_height(px(20.0))
                        .text_color(move || theme().muted_foreground),
                ),
        )
        .child(
            view()
                .w_full()
                .flex_row()
                .justify_center()
                .mt(px(0.0))
                .child(action),
        )
}
