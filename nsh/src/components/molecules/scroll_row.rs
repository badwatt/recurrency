//! A row that scrolls sideways, with the edges saying which way there is more:
//! a fade and a small chevron on each side that has content left over.

use nsh_base::theme;
use nsh_core::prelude::*;

/// The row itself is the caller's; this adds the window it lives in.
pub fn scroll_row(row: AnyElement) -> AnyElement {
    let offset = signal(0.0_f32);
    let widths = signal(Vec::<f32>::new());
    let viewport = signal(0.0_f32);
    let content = move || {
        let each = widths.get();
        let total: f32 = each.iter().sum();
        total
    };
    let more_left = move || offset.get() > 1.0;
    let more_right = move || {
        if content() > 0.0 {
            offset.get() + viewport.get() < content() - 1.0
        } else {
            crate::ui::compact_active() && offset.get() < 1.0
        }
    };
    let scroller = element_ref();
    view()
        .w_full()
        .relative()
        .h(px(34.0))
        .overflow_hidden()
        .on_layout(
            move |bounds: &nsh_core::geometry::Bounds<nsh_core::geometry::Points>| {
                viewport.set(bounds.size.width.0);
            },
        )
        .child(
            scroll()
                .horizontal()
                .w_full()
                .h(px(34.0))
                .element_ref(&scroller)
                .on_scroll(move |event: &ScrollEvent| {
                    offset.set(event.offset.x.0);
                    viewport.set(event.size.width.0);
                    let measured = event.content_size.width.0;
                    if measured > 0.0 {
                        widths.set(vec![measured]);
                    }
                })
                .child(row),
        )
        .child(edge_fade(true, more_left))
        .child(edge_arrow(true, offset, viewport, scroller, more_left))
        .child(edge_fade(false, more_right))
        .child(edge_arrow(false, offset, viewport, scroller, more_right))
        .into_element()
}

/// The soft edge over what is on its way out.
fn edge_fade(left: bool, visible: impl Fn() -> bool + Copy + 'static) -> impl IntoElement {
    view()
        .absolute()
        .top(px(0.0))
        .when(left, |edge| edge.left(px(0.0)))
        .when(!left, |edge| edge.right(px(0.0)))
        .h(px(34.0))
        .w(px(30.0))
        .z_index(6)
        // Hidden by opacity: an unmounted edge cannot be seen to be wrong.
        .opacity(move || if visible() { 1.0_f32 } else { 0.0_f32 })
        .bg(move || theme().background.opacity(0.92))
}

/// A small chevron over that edge: press it and the row moves one screenful.
fn edge_arrow(
    left: bool,
    offset: Signal<f32>,
    viewport: Signal<f32>,
    scroller: nsh_core::element::ElementRef,
    visible: impl Fn() -> bool + Copy + 'static,
) -> impl IntoElement {
    view()
        .absolute()
        .top(px(0.0))
        .when(left, |handle| handle.left(px(0.0)))
        .when(!left, |handle| handle.right(px(0.0)))
        .h(px(34.0))
        .w(px(22.0))
        .z_index(7)
        .opacity(move || if visible() { 1.0_f32 } else { 0.0_f32 })
        .items_center()
        .justify_center()
        .cursor_pointer()
        .accessible(true)
        .on_press(move || {
            if !visible() {
                return;
            }
            let step = (viewport.get() * 0.8).max(96.0);
            let target = if left {
                (offset.get() - step).max(0.0)
            } else {
                offset.get() + step
            };
            scroller.scroll_to(point(px(target), px(0.0)), true);
        })
        .child(
            nsh_icon::icon(if left {
                crate::components::icons::Lucide::ChevronLeft
            } else {
                crate::components::icons::Lucide::ChevronRight
            })
            .size(px(15.0))
            .pointer_events(PointerEvents::None)
            .text_color(move || theme().muted_foreground),
        )
}
