//! One transient notification stack for the whole app.

use std::cell::{Cell, RefCell};
use std::time::Duration;

use nsh_base::{button, theme};
use nsh_core::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastTone {
    Success,
    Error,
    Info,
}

#[derive(Clone, PartialEq)]
struct ToastItem {
    id: u64,
    message: String,
    tone: ToastTone,
}

thread_local! {
    static TOASTS: RefCell<Option<Signal<Vec<ToastItem>>>> = const { RefCell::new(None) };
    static NEXT_ID: Cell<u64> = const { Cell::new(1) };
}

pub fn init() {
    TOASTS.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_none() {
            *slot = Some(signal(Vec::new()));
        }
    });
}

fn push(message: String, tone: ToastTone) {
    init();
    TOASTS.with(|slot| {
        if let Some(toasts) = *slot.borrow() {
            let id = NEXT_ID.with(|next| {
                let id = next.get();
                next.set(id + 1);
                id
            });
            let mut next = toasts.get();
            next.push(ToastItem { id, message, tone });
            toasts.set(next);
            // The task must outlive whatever opened the toast: a form's scope
            // dies with the form and would leave the toast on screen.
            crate::ui::run_in_shell(move || {
                set_timeout(Duration::from_secs(4), move || dismiss(id));
            });
        }
    });
}

pub fn success(message: impl Into<String>) {
    push(message.into(), ToastTone::Success);
}

pub fn error(message: impl Into<String>) {
    push(message.into(), ToastTone::Error);
}

pub fn info(message: impl Into<String>) {
    push(message.into(), ToastTone::Info);
}

fn dismiss(id: u64) {
    TOASTS.with(|slot| {
        if let Some(toasts) = *slot.borrow() {
            toasts.set(
                toasts
                    .get()
                    .into_iter()
                    .filter(|toast| toast.id != id)
                    .collect(),
            );
        }
    });
}

pub fn toast_overlay() -> AnyElement {
    init();
    when(
        move || {
            TOASTS.with(|slot| {
                slot.borrow()
                    .map_or(false, |toasts| !toasts.get().is_empty())
            })
        },
        move || {
            let compact = crate::ui::compact_active();
            // A snackbar sits above the navigation, never on it.
            let lift = if compact { 80.0 } else { 24.0 };
            let items =
                TOASTS.with(|slot| slot.borrow().map_or_else(Vec::new, |toasts| toasts.get()));
            view()
                .absolute()
                .left(px(0.0))
                .right(px(0.0))
                .bottom(px(0.0))
                .px(px(16.0))
                .pb_safe_area_plus(px(lift))
                .z_index(140)
                // The band is only a parking spot: the cards take the presses.
                .pointer_events(PointerEvents::BoxNone)
                .flex_col()
                .items_center()
                .gap(px(8.0))
                .children(items.into_iter().map(|toast| {
                    let id = toast.id;
                    let (color, icon) = match toast.tone {
                        ToastTone::Success => (
                            crate::theme::success(),
                            crate::components::icons::Lucide::CircleCheck,
                        ),
                        ToastTone::Error => (
                            theme().destructive,
                            crate::components::icons::Lucide::CircleAlert,
                        ),
                        ToastTone::Info => {
                            (theme().primary, crate::components::icons::Lucide::Info)
                        }
                    };
                    view()
                        .w_full()
                        .max_w(px(420.0))
                        .flex_row()
                        .items_center()
                        .gap(px(10.0))
                        .py(px(12.0))
                        .pl(px(14.0))
                        .pr(px(8.0))
                        .rounded(px(12.0))
                        .border(px(1.0))
                        .border_color(move || theme().border)
                        .bg(move || theme().popover)
                        .shadow([BoxShadow {
                            offset_y: px(8.0),
                            blur: px(24.0),
                            color: rgba(0x00000066).into(),
                            ..BoxShadow::default()
                        }])
                        .child(
                            nsh_icon::icon(icon)
                                .size(px(16.0))
                                .pointer_events(PointerEvents::None)
                                .text_color(move || color),
                        )
                        .child(
                            text(toast.message)
                                .flex_grow(1.0)
                                .text_size(px(13.0))
                                .line_height(px(18.0))
                                .text_color(move || theme().foreground),
                        )
                        .child(
                            button()
                                .cursor_pointer()
                                .h(px(26.0))
                                .w(px(26.0))
                                .items_center()
                                .justify_center()
                                .rounded(px(6.0))
                                .accessibility_label("Dismiss notification")
                                .on_press(move || dismiss(id))
                                .child(
                                    nsh_icon::icon(crate::components::icons::Lucide::X)
                                        .size(px(13.0))
                                        .text_color(move || theme().muted_foreground),
                                ),
                        )
                        .into_element()
                }))
                .into_element()
        },
    )
    .otherwise(|| view().h(px(0.0)).into_element())
    .into_element()
}

#[cfg(test)]
mod tests {
    #[test]
    fn toast_tones_have_a_shared_color_source() {
        let source = include_str!("toast.rs");
        assert!(source.contains("crate::theme::success()"));
        assert!(source.contains("Duration::from_secs(4)"));
    }
}
