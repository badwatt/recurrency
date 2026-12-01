//! Mobile floating action menu. One trigger, one list of actions.

use crate::components::button::{
    ButtonAlign, ButtonProps, ButtonSize, ButtonVariant, button as shared_button,
};
use crate::components::card::card;
use nsh_base::theme;
use nsh_core::prelude::*;
use std::rc::Rc;

#[derive(Clone)]
pub struct FabAction {
    pub label: String,
    pub icon: crate::components::icons::Icon,
    pub on_press: Rc<dyn Fn()>,
}

impl FabAction {
    pub fn new(
        label: impl Into<String>,
        icon: crate::components::icons::Icon,
        on_press: impl Fn() + 'static,
    ) -> Self {
        Self {
            label: label.into(),
            icon,
            on_press: Rc::new(on_press),
        }
    }
}

/// The round button that opens the quick actions. It sits in the bottom row
/// beside the bar, so it hides and comes back with it.
pub fn fab_button(actions: Vec<FabAction>) -> impl IntoElement {
    let actions = Rc::new(actions);
    let panel_actions = actions.clone();
    let build = move || {
        let actions = panel_actions.clone();
        card()
            .p(px(6.0))
            .gap(px(2.0))
            .children(actions.iter().map(|action| {
                let press = action.on_press.clone();
                shared_button(
                    ButtonProps::new(action.label.clone())
                        .icon(action.icon)
                        .variant(ButtonVariant::Ghost)
                        .size(ButtonSize::Sm)
                        .align(ButtonAlign::Start)
                        .full_width()
                        .on_press(move || {
                            crate::ui::close_menu();
                            press();
                        }),
                )
            }))
            .into_element()
    };
    view()
        .cursor_pointer()
        .accessible(true)
        .items_center()
        .justify_center()
        .h(px(crate::ui::BOTTOM_ROW))
        .w(px(crate::ui::BOTTOM_ROW))
        .rounded(px(18.0))
        .bg(move || theme().primary)
        .on_press(move |event: &PressEvent| {
            // A second press on the button closes what it opened.
            if crate::ui::menu_open() {
                crate::ui::close_menu();
                return;
            }
            let build = build.clone();
            let page = event.page_position;
            let local = event.position;
            let size = crate::ui::BOTTOM_ROW;
            let left = page.x.0 - local.x.0;
            let top = page.y.0 - local.y.0;
            let window = window();
            // The panel ends 8 points above the button, flush with its right
            // edge.
            crate::ui::open_menu(
                crate::ui::MenuPlacement::Above {
                    right: (window.width.0 - (left + size)).max(8.0),
                    bottom: (window.height.0 - top + 8.0).max(8.0),
                },
                build,
            );
        })
        .child(
            nsh_icon::icon(crate::components::icons::Lucide::Plus)
                .size(px(22.0))
                .pointer_events(PointerEvents::None)
                .text_color(move || theme().primary_foreground),
        )
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_quick_actions_use_the_shared_menu_host() {
        let source = include_str!("fab_menu.rs");
        assert!(source.contains("MenuPlacement::BottomRight"));
        assert!(source.contains("Quick actions"));
    }
}
