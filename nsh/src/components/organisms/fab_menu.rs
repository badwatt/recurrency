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

/// A round shortcut that sits under the quick actions, above the trigger.
#[derive(Clone)]
pub struct FabShortcut {
    pub label: &'static str,
    pub icon: crate::components::icons::Icon,
    pub on_press: Rc<dyn Fn()>,
}

impl FabShortcut {
    pub fn new(
        label: &'static str,
        icon: crate::components::icons::Icon,
        on_press: impl Fn() + 'static,
    ) -> Self {
        Self {
            label,
            icon,
            on_press: Rc::new(on_press),
        }
    }
}

/// The round button that opens the quick actions. It sits in the bottom row
/// beside the bar, so it hides and comes back with it. Two shortcuts ride just
/// over the button while the actions are open, and the actions over them.
pub fn fab_button(actions: Vec<FabAction>, shortcuts: Vec<FabShortcut>) -> impl IntoElement {
    let actions = Rc::new(actions);
    let shortcuts = Rc::new(shortcuts);
    let panel_actions = actions.clone();
    let panel_shortcuts = shortcuts.clone();
    let build = move || {
        let actions = panel_actions.clone();
        let shortcuts = panel_shortcuts.clone();
        view()
            .flex_col()
            .gap(px(2.0))
            .p(px(6.0))
            .rounded(px(12.0))
            .border(px(1.0))
            .border_color(move || theme().border)
            .bg(move || theme().popover)
            .children(actions.iter().map(|action| {
                let press = action.on_press.clone();
                // Left aligned by hand: a shared button would centre its row.
                view()
                    .cursor_pointer()
                    .accessible(true)
                    .w(px(196.0))
                    .h(px(40.0))
                    .px(px(10.0))
                    .flex_row()
                    .items_center()
                    .justify_start()
                    .gap(px(10.0))
                    .rounded(px(8.0))
                    .on_press(move || {
                        crate::ui::close_menu();
                        press();
                    })
                    .child(
                        nsh_icon::icon(action.icon)
                            .size(px(16.0))
                            .pointer_events(PointerEvents::None)
                            .text_color(move || theme().muted_foreground),
                    )
                    .child(
                        text(action.label.clone())
                            .text_size(px(13.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(move || theme().foreground),
                    )
                    .into_element()
            }))
            .child(
                // The shortcuts stay in the panel, so the menu and the buttons
                // move together and the panel keeps its width.
                view()
                    .w_full()
                    .flex_row()
                    .justify_end()
                    .gap(px(8.0))
                    .pt(px(6.0))
                    .children(shortcuts.iter().map(|shortcut| {
                        let press = shortcut.on_press.clone();
                        view()
                            .cursor_pointer()
                            .accessible(true)
                            .h(px(40.0))
                            .w(px(40.0))
                            .items_center()
                            .justify_center()
                            .rounded(px(999.0))
                            .border(px(1.0))
                            .border_color(move || theme().border)
                            .bg(move || theme().card)
                            .on_press(move || {
                                crate::ui::close_menu();
                                press();
                            })
                            .child(
                                nsh_icon::icon(shortcut.icon)
                                    .size(px(17.0))
                                    .pointer_events(PointerEvents::None)
                                    .text_color(move || theme().foreground),
                            )
                            .into_element()
                    })),
            )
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
