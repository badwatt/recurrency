//! A bottom sheet of choices, in the look the sort menu uses on a phone.

use nsh_base::theme;
use nsh_core::prelude::*;
use std::rc::Rc;
use uuid::Uuid;

/// One row of the sheet: what it is, and what it reads as.
#[derive(Clone)]
pub struct SheetChoice {
    pub id: Uuid,
    pub label: String,
}

impl SheetChoice {
    pub fn new(id: Uuid, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
        }
    }
}

/// The sheet itself: title, rows, a way out. It fills the screen, so the list
/// can be as long as the data and still scroll.
pub fn option_sheet(
    title: &'static str,
    choices: Vec<SheetChoice>,
    on_pick: Rc<dyn Fn(Uuid)>,
    on_close: Rc<dyn Fn()>,
) -> AnyElement {
    let close = on_close.clone();
    let close_row = on_close.clone();
    view()
        .w_full()
        .h_full()
        .flex_col()
        .justify_end()
        .bg(move || theme().background.opacity(0.6))
        .child(
            view()
                .flex_grow(1.0)
                .on_press({
                    let close = close.clone();
                    move || close()
                })
                .into_element(),
        )
        .child(
            view()
                .w_full()
                .flex_col()
                .gap(px(4.0))
                .px(px(16.0))
                .pt(px(16.0))
                // The gesture bar owns the last strip of a phone screen.
                .pb_safe_area_plus(px(24.0))
                .rounded_t(px(16.0))
                .border_t(px(1.0))
                .border_color(move || theme().border)
                .bg(move || theme().card)
                .child(
                    view()
                        .w_full()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .pb(px(8.0))
                        .child(
                            text(title)
                                .text_size(px(18.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(move || theme().foreground),
                        )
                        .child(
                            view()
                                .cursor_pointer()
                                .h(px(36.0))
                                .w(px(36.0))
                                .items_center()
                                .justify_center()
                                .rounded(px(8.0))
                                .bg(move || theme().muted.opacity(0.4))
                                .on_press({
                                    let close = close.clone();
                                    move || close()
                                })
                                .child(
                                    nsh_icon::icon(crate::components::icons::Lucide::X)
                                        .size(px(16.0))
                                        .text_color(move || theme().muted_foreground),
                                ),
                        ),
                )
                .children(choices.into_iter().map(|choice| {
                    let pick = on_pick.clone();
                    view()
                        .cursor_pointer()
                        .w_full()
                        .h(px(48.0))
                        .px(px(14.0))
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .rounded(px(10.0))
                        .bg(move || theme().muted.opacity(0.25))
                        .on_press(move || pick(choice.id))
                        .child(
                            text(choice.label)
                                .text_size(px(15.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(move || theme().foreground),
                        )
                        .child(
                            nsh_icon::icon(crate::components::icons::Lucide::ChevronRight)
                                .size(px(16.0))
                                .text_color(move || theme().muted_foreground),
                        )
                }))
                .child(
                    view()
                        .cursor_pointer()
                        .w_full()
                        .h(px(48.0))
                        .mt(px(4.0))
                        .items_center()
                        .justify_center()
                        .rounded(px(10.0))
                        .border(px(1.0))
                        .border_color(move || theme().border)
                        .on_press(move || close_row())
                        .child(
                            text("Close")
                                .text_size(px(15.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(move || theme().foreground),
                        ),
                ),
        )
        .into_element()
}
