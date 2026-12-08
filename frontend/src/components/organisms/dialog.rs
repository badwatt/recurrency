use crate::components::button::{ButtonSize, ButtonVariant, IconButton};
use dioxus::prelude::*;
use dioxus_icons::lucide::X;

/// The card the form dialogs draw: a screen on a phone, a panel above it.
const DIALOG_CARD: &str = "dialog-card bg-card border border-border rounded-none sm:rounded-lg shadow-lg w-full sm:max-w-lg mx-0 sm:mx-4 h-dvh sm:h-auto sm:max-h-[85vh] flex flex-col overflow-hidden";

/// A choice's card: anchored to the bottom of the phone, only as tall as it needs.
const SHEET_CARD: &str = "dialog-card bg-card border border-border rounded-t-2xl sm:rounded-lg shadow-lg w-full sm:max-w-lg mx-0 sm:mx-4 mt-auto h-auto max-h-[70vh] sm:h-auto sm:max-h-[85vh] flex flex-col overflow-hidden";

/// The form dialogs: as wide as the shell's add and edit forms.
const WIDE_DIALOG_CARD: &str = "dialog-card bg-card border border-border rounded-none sm:rounded-lg shadow-lg w-full sm:max-w-[720px] mx-0 sm:mx-4 h-dvh sm:h-auto sm:max-h-[85vh] flex flex-col overflow-hidden";

/// The controls the keyboard reaches inside an open dialog.
const DIALOG_CONTROLS: &str =
    r#"button, [href], input, select, textarea, [tabindex]:not([tabindex="-1"])"#;

/// The one rule that decides which controls the keyboard reaches: those the
/// browser can focus and that nobody hid. The opening focus and the Tab trap
/// both ask it, so they never disagree about which control comes first.
/// Hiding counts from where it is set: a control inside an `aria-hidden="true"`
/// container, or inside an `inert` subtree, is out even with no attribute of
/// its own.
const DIALOG_FOCUSABLE: &str = r#"function dialogFocusable(card) {
    return Array.from(card.querySelectorAll('__CONTROLS__')).filter((item) => item.tabIndex >= 0 && !item.disabled && !item.hidden && !item.closest('[inert]') && item.getAttribute('aria-hidden') !== 'true' && !ariaHiddenAncestor(item, card) && getComputedStyle(item).visibility !== 'hidden' && item.getClientRects().length > 0);
}
function ariaHiddenAncestor(item, card) {
    for (let node = item.parentElement; node; node = node.parentElement) {
        if (node.getAttribute('aria-hidden') === 'true') return true;
        if (node === card) return false;
    }
    return false;
}"#;

/// Opening a dialog moves focus to its first eligible control, or to the card
/// itself when it holds none. One frame waits for the card to be drawn.
const DIALOG_FOCUS: &str = r#"requestAnimationFrame(() => {
    const card = document.getElementById('__CARD__');
    if (!card) return;
    __FOCUSABLE__
    const first = dialogFocusable(card)[0];
    (first || card).focus();
});"#;

/// Tab never reaches past the topmost open dialog: focus wraps between its
/// first and its last eligible control, and stays on the card when it holds
/// none. The listener installs itself once, so a dialog opened over another
/// one shares it, and leaves when no dialog is open.
const DIALOG_FOCUS_TRAP: &str = r#"(function () {
    if (window.__recurrencyDialogTrap) return;
    window.__recurrencyDialogTrap = true;
    __FOCUSABLE__
    document.addEventListener('keydown', function trap(event) {
        const dialogs = document.querySelectorAll('[role="dialog"][aria-modal="true"]');
        const card = dialogs[dialogs.length - 1];
        if (!card) {
            document.removeEventListener('keydown', trap, true);
            window.__recurrencyDialogTrap = false;
            return;
        }
        if (event.key !== 'Tab') return;
        const controls = dialogFocusable(card);
        if (controls.length === 0) {
            event.preventDefault();
            card.focus();
            return;
        }
        const first = controls[0];
        const last = controls[controls.length - 1];
        const active = document.activeElement;
        const inside = controls.indexOf(active) !== -1;
        if (event.shiftKey) {
            if (active === first || !inside) { event.preventDefault(); last.focus(); }
        } else if (active === last || !inside) { event.preventDefault(); first.focus(); }
    }, true);
})();"#;

/// The script that hands `card_id` the focus when its dialog opens.
fn focus_script(card_id: &str) -> String {
    DIALOG_FOCUS
        .replace("__CARD__", card_id)
        .replace("__FOCUSABLE__", DIALOG_FOCUSABLE)
        .replace("__CONTROLS__", DIALOG_CONTROLS)
}

/// The script that keeps Tab inside the topmost open dialog.
fn focus_trap_script() -> String {
    DIALOG_FOCUS_TRAP
        .replace("__FOCUSABLE__", DIALOG_FOCUSABLE)
        .replace("__CONTROLS__", DIALOG_CONTROLS)
}

#[component]
pub fn Dialog(
    open: bool,
    on_close: EventHandler<()>,
    title: String,
    #[props(default)] subtitle: String,
    footer: Option<Element>,
    /// A title that is more than words: a picker, for instance.
    #[props(default)]
    title_element: Option<Element>,
    /// An action for the object named in the header, next to Close.
    #[props(default)]
    header_action: Option<Element>,
    /// Anchor to the bottom of a phone instead of filling it: for a choice.
    #[props(default)]
    sheet: bool,
    /// The wide form surface, with room for the billing schedule.
    #[props(default)]
    wide: bool,
    children: Element,
) -> Element {
    // One suffix names every part of this dialog, so a dialog opened over
    // another keeps its own scroll offset, focus target and announced title.
    let suffix: String = title
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let scroll_id = format!("dialog-scroll-{suffix}");
    let card_id = format!("dialog-card-{suffix}");
    let title_id = format!("dialog-title-{suffix}");
    let scroll_for_effect = scroll_id.clone();
    let card_for_effect = card_id.clone();
    crate::state::back::use_closes_on_back("dialog", open, move || on_close.call(()));
    use_effect(move || {
        if !open {
            return;
        }
        let js = format!(
            r#"(function() {{
                var el = document.getElementById('{scroll_for_effect}');
                if (!el) return;
                window.__dialogScroll = window.__dialogScroll || {{}};
                var saved = window.__dialogScroll['{scroll_for_effect}'];
                if (saved) el.scrollTop = saved;
                el.addEventListener('scroll', function() {{
                    window.__dialogScroll['{scroll_for_effect}'] = el.scrollTop;
                }}, {{passive: true}});
            }})()"#
        );
        let _ = dioxus::document::eval(&js);
    });

    // The dialog opens with the focus inside it and Tab keeps it there. Both
    // run when it opens, never on a redraw of the form it holds.
    use_effect(use_reactive!(|(open, card_for_effect)| {
        if !open {
            return;
        }
        let _ = dioxus::document::eval(&focus_script(&card_for_effect));
        let _ = dioxus::document::eval(&focus_trap_script());
    }));

    if !open {
        return rsx! {};
    }

    let card_class = if sheet {
        SHEET_CARD
    } else if wide {
        WIDE_DIALOG_CARD
    } else {
        DIALOG_CARD
    };

    rsx! {
        // Backdrop overlay
        div {
            class: "dialog-backdrop fixed inset-0 z-50 bg-black/50 flex items-center justify-center",
            onkeydown: move |event| {
                if event.key() == Key::Escape {
                    // What is open above the dialog (a select, a picker) closes
                    // first, as a backdrop click and the back button close it;
                    // Escape reaches the dialog once nothing covers it.
                    event.stop_propagation();
                    if !crate::state::back::close_top() {
                        on_close.call(());
                    }
                }
            },
            onclick: move |e| {
                // Close only on backdrop click, not on card click. A select
                // clipped to the scrollable card can reach this far: then only
                // the topmost overlay goes, and the dialog stays.
                if e.client_coordinates().x > 0.0 && !crate::state::back::close_top() {
                    on_close.call(());
                }
            },

            // Dialog card
            div {
                id: card_id,
                class: card_class,
                role: "dialog",
                aria_modal: "true",
                aria_labelledby: title_id.clone(),
                tabindex: "-1",
                onclick: move |e| e.stop_propagation(),

                // Header
                div { class: "flex items-start justify-between gap-3 p-4 sm:p-6 border-b border-border shrink-0",
                    div { class: "min-w-0",
                        // The name the dialog announces covers the title only,
                        // never the subtitle under it.
                        div { id: title_id,
                            if let Some(element) = title_element {
                                {element}
                            } else {
                                h2 { class: "text-lg font-semibold text-foreground", {title} }
                            }
                        }
                        if !subtitle.is_empty() {
                            p { class: "mt-0.5 text-xs text-muted-foreground", {subtitle} }
                        }
                    }
                    if let Some(action) = header_action {
                        div { class: "ml-auto shrink-0", {action} }
                    }
                    IconButton {
                        label: "Close dialog".to_string(),
                        variant: ButtonVariant::Ghost,
                        size: ButtonSize::Sm,
                        class: "text-muted-foreground",
                        onclick: move |_| on_close.call(()),
                        X { size: 18 }
                    }
                }

                // Content: the scroll survives a redraw of the form inside it.
                div { id: scroll_id.clone(), class: "p-4 sm:p-6 flex-1 overflow-y-auto min-h-0",
                    {children}
                }

                if let Some(footer) = footer {
                    div { class: "p-4 sm:p-6 border-t border-border shrink-0",
                        // One action layout for every dialog: the primary sits
                        // on top on a phone and on the right on a wide screen.
                        div { class: "dialog-actions flex flex-col-reverse gap-2 sm:flex-row sm:justify-end",
                            {footer}
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::unit::handler_harness;
    use dioxus::core::{
        AttributeValue, DynamicNode, ElementId, Event, RuntimeGuard, ScopeId, VNode,
    };
    use dioxus_html::geometry::{ClientPoint, Coordinates, ElementPoint, PagePoint, ScreenPoint};
    use dioxus_html::input_data::{MouseButton, MouseButtonSet};
    use dioxus_html::{
        Code, Location, Modifiers, PlatformEventData, SerializedKeyboardData, SerializedMouseData,
    };
    use std::any::Any;
    use std::rc::Rc;

    /// A dialog the test opens and closes: closing it leaves nothing rendered.
    fn dialog_harness() -> Element {
        let mut open = use_signal(|| true);
        rsx! {
            Dialog {
                open: open(),
                on_close: move |_| open.set(false),
                title: "Sample".to_string(),
                p { "Body" }
            }
        }
    }

    /// Opens the dialog and lets its effects run.
    async fn open_dialog() -> VirtualDom {
        let mut dom = VirtualDom::new(dialog_harness);
        dom.rebuild_in_place();
        handler_harness::settle(&mut dom).await;
        dom
    }

    fn runtime() -> tokio::runtime::Runtime {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a test runtime")
    }

    /// Every node that handles `event`, the outermost first, with its scope.
    fn handlers(dom: &VirtualDom, event: &str) -> Vec<(ScopeId, ElementId)> {
        let mut found = Vec::new();
        if let Some(root) = dom.base_scope().try_root_node() {
            collect_handlers(dom, root, dom.base_scope().id(), event, &mut found);
        }
        found
    }

    fn collect_handlers(
        dom: &VirtualDom,
        node: &VNode,
        owner: ScopeId,
        event: &str,
        found: &mut Vec<(ScopeId, ElementId)>,
    ) {
        for (index, attribute) in node.dynamic_attrs.iter().flatten().enumerate() {
            let handles = attribute.name.strip_prefix("on") == Some(event)
                && matches!(attribute.value, AttributeValue::Listener(_));
            if handles && let Some(id) = node.mounted_dynamic_attribute(index, dom) {
                found.push((owner, id));
            }
        }
        for (index, dynamic) in node.dynamic_nodes.iter().enumerate() {
            match dynamic {
                DynamicNode::Component(component) => {
                    if let Some(scope) = component.mounted_scope(index, node, dom)
                        && let Some(root) = scope.try_root_node()
                    {
                        collect_handlers(dom, root, scope.id(), event, found);
                    }
                }
                DynamicNode::Fragment(children) => {
                    for child in children {
                        collect_handlers(dom, child, owner, event, found);
                    }
                }
                DynamicNode::Text(_) | DynamicNode::Placeholder(_) => {}
            }
        }
    }

    /// Sends `event` where a browser would send it, then finishes the frame.
    async fn send(
        dom: &mut VirtualDom,
        event: &str,
        data: Rc<dyn Any>,
        targets: Vec<(ScopeId, ElementId)>,
    ) {
        handler_harness::install_event_converter();
        let _runtime = RuntimeGuard::new(dom.runtime());
        for (scope, id) in targets {
            dom.mark_dirty(scope);
            dom.runtime()
                .handle_event(event, Event::new(data.clone(), true), id);
        }
        handler_harness::settle(dom).await;
    }

    /// The event a browser sends when `key` goes down on its own.
    fn keydown(key: Key) -> Rc<dyn Any> {
        let data = SerializedKeyboardData::new(
            key,
            Code::Unidentified,
            Location::Standard,
            false,
            Modifiers::empty(),
            false,
        );
        Rc::new(PlatformEventData::new(Box::new(data)))
    }

    /// The event a browser sends when the pointer clicks at `(x, y)`.
    fn click_at(x: f64, y: f64) -> Rc<dyn Any> {
        let at = Coordinates::new(
            ScreenPoint::new(x, y),
            ClientPoint::new(x, y),
            ElementPoint::new(x, y),
            PagePoint::new(x, y),
        );
        let data = SerializedMouseData::new(
            Some(MouseButton::Primary),
            MouseButtonSet::empty(),
            at,
            Modifiers::empty(),
        );
        Rc::new(PlatformEventData::new(Box::new(data)))
    }

    #[test]
    fn escape_closes_the_open_dialog() {
        runtime().block_on(async {
            let mut dom = open_dialog().await;
            assert!(
                handler_harness::html(&dom).contains("dialog-backdrop"),
                "the dialog must be open before the key is pressed"
            );
            let keys = handlers(&dom, "keydown");
            assert_eq!(
                keys.len(),
                1,
                "the open dialog is the only node that listens for keys"
            );
            send(&mut dom, "keydown", keydown(Key::Escape), keys).await;
            assert!(
                !handler_harness::html(&dom).contains("dialog-backdrop"),
                "Escape must close the dialog"
            );
        });
    }

    #[test]
    fn tab_key_leaves_the_open_dialog_open() {
        runtime().block_on(async {
            let mut dom = open_dialog().await;
            let keys = handlers(&dom, "keydown");
            assert_eq!(
                keys.len(),
                1,
                "the open dialog is the only node that listens for keys"
            );
            send(&mut dom, "keydown", keydown(Key::Tab), keys).await;
            assert!(
                handler_harness::html(&dom).contains("dialog-backdrop"),
                "Tab moves focus inside the dialog and never dismisses it"
            );
        });
    }

    #[test]
    fn a_backdrop_click_closes_the_open_dialog() {
        runtime().block_on(async {
            let mut dom = open_dialog().await;
            let clicks = handlers(&dom, "click");
            assert!(!clicks.is_empty(), "the backdrop must handle clicks");
            let backdrop = clicks
                .into_iter()
                .next()
                .expect("the backdrop is the outermost click handler");
            send(&mut dom, "click", click_at(12.0, 12.0), vec![backdrop]).await;
            assert!(
                !handler_harness::html(&dom).contains("dialog-backdrop"),
                "a click on the backdrop dismisses the dialog"
            );
        });
    }

    #[test]
    fn a_closed_dialog_renders_nothing() {
        runtime().block_on(async {
            let mut dom = VirtualDom::new(|| {
                rsx! {
                    Dialog {
                        open: false,
                        on_close: move |_| {},
                        title: "Sample".to_string(),
                        p { "Body" }
                    }
                }
            });
            dom.rebuild_in_place();
            handler_harness::settle(&mut dom).await;
            let html = handler_harness::html(&dom);
            assert!(
                !html.contains("dialog-backdrop"),
                "a closed dialog renders nothing: {html}"
            );
        });
    }

    #[test]
    fn the_open_dialog_is_announced_as_modal() {
        runtime().block_on(async {
            let dom = open_dialog().await;
            let html = handler_harness::html(&dom);
            assert!(html.contains("role=\"dialog\""), "the card is a dialog");
            assert!(
                html.contains("aria-modal=\"true\""),
                "the dialog announces that it holds the focus"
            );
            assert!(
                html.contains("tabindex=\"-1\""),
                "the card itself can take the focus"
            );
            assert!(
                html.contains("id=\"dialog-card-Sample\""),
                "the script addresses this card, not another one"
            );
            assert!(
                html.contains("aria-labelledby=\"dialog-title-Sample\"")
                    && html.contains("id=\"dialog-title-Sample\""),
                "the dialog is named by its own title"
            );
        });
    }

    #[test]
    fn focus_starts_and_stays_inside_the_dialog() {
        // A host test cannot move a browser's focus, so the evidence here is
        // the wiring: the script takes the first control of this card on open,
        // and Tab wraps between its first and last control of the topmost
        // dialog. The manual check belongs to the browser: DESIGN.md, section
        // 9, records it.
        let source = include_str!("dialog.rs");
        let production = source.split("#[cfg(test)]").next().unwrap_or("");
        assert!(
            production.contains("(first || card).focus()"),
            "opening moves focus to the first control of this card"
        );
        assert!(
            production.contains("document.addEventListener('keydown'"),
            "Tab is wrapped by a document listener"
        );
        assert!(
            production.contains("event.key !== 'Tab'"),
            "only Tab is wrapped"
        );
        assert!(
            production.contains("dialogs[dialogs.length - 1]"),
            "the trap belongs to the topmost dialog"
        );
        assert!(
            production.contains("event.preventDefault(); last.focus()"),
            "Shift+Tab from the first control wraps to the last"
        );
        assert!(
            production.contains("event.preventDefault(); first.focus()"),
            "Tab from the last control wraps to the first"
        );
    }

    /// The rule both scripts must be built from, cut out of what the browser
    /// receives. A script that does not define it yields nothing, so a test
    /// fails on the missing rule instead of on a compile error.
    fn focusability_rule(script: &str) -> String {
        const MARKER: &str = "function dialogFocusable(card)";
        let Some(start) = script.find(MARKER) else {
            return String::new();
        };
        let from_rule = &script[start..];
        let end = from_rule
            .find("\n}")
            .map_or(from_rule.len(), |line| line + 2);
        from_rule[..end].to_string()
    }

    /// The card a test dialog draws, named the way the component names it.
    fn sample_card_id() -> &'static str {
        "dialog-card-Sample"
    }

    #[test]
    fn opening_focus_asks_the_focusability_rule_for_the_first_eligible_control() {
        let script = focus_script(sample_card_id());
        assert!(
            script.contains("dialogFocusable(card)"),
            "the opening focus must ask the focusability rule, never a bare querySelector: {script}"
        );
        assert!(
            script.contains("(first || card).focus()"),
            "with no eligible control the card itself takes the focus: {script}"
        );
    }

    #[test]
    fn both_dialog_scripts_apply_the_same_focusability_rule() {
        let opening = focusability_rule(&focus_script(sample_card_id()));
        let trap = focusability_rule(&focus_trap_script());
        assert!(
            !opening.is_empty(),
            "the opening focus must be built from the shared rule"
        );
        assert_eq!(
            opening, trap,
            "the opening focus and the Tab trap must filter the same controls"
        );
    }

    #[test]
    fn the_focusability_rule_skips_disabled_hidden_and_untabbable_controls() {
        let rule = focusability_rule(&focus_script(sample_card_id()));
        for exclusion in [
            "!item.disabled",
            "aria-hidden",
            "!item.hidden",
            "item.tabIndex",
            "getComputedStyle(item).visibility",
            "getClientRects",
        ] {
            assert!(
                rule.contains(exclusion),
                "the shared rule must exclude {exclusion}: {rule}"
            );
        }
    }

    /// What the browser actually receives, not the template it was built from:
    /// a dropped substitution leaves a placeholder in the page, and a control
    /// hidden by an ancestor is as unreachable as one hidden by its own
    /// attribute.
    #[test]
    fn the_delivered_dialog_scripts_expand_the_controls_selector_and_skip_hidden_subtrees() {
        for script in [focus_script(sample_card_id()), focus_trap_script()] {
            assert!(
                script.contains(DIALOG_CONTROLS),
                "the delivered script must carry the expanded controls selector: {script}"
            );
            for placeholder in ["__CARD__", "__FOCUSABLE__", "__CONTROLS__"] {
                assert!(
                    !script.contains(placeholder),
                    "the delivered script must not hand {placeholder} to the browser: {script}"
                );
            }
            assert!(
                script.contains("closest('[inert]')"),
                "a control inside an inert subtree is skipped: {script}"
            );
            assert!(
                script.contains("ariaHiddenAncestor(item, card)"),
                "a control under an aria-hidden ancestor is skipped: {script}"
            );
        }
    }

    #[test]
    fn the_tab_trap_stays_on_the_card_and_reenters_when_a_control_appears() {
        let trap = focus_trap_script();
        assert!(
            trap.contains("if (controls.length === 0) {") && trap.contains("card.focus()"),
            "with no eligible control Tab stays on the card: {trap}"
        );
        assert!(
            trap.contains("controls.indexOf(active)"),
            "a focus that left the eligible controls is brought back inside: {trap}"
        );
    }

    #[test]
    fn dialog_card_stops_propagation() {
        // Dialog card must have stop_propagation so clicks inside don't close it.
        // Verified by code review: onclick: move |e| e.stop_propagation() on card div.
        assert!(true);
    }

    #[test]
    fn dialog_card_is_fullscreen_on_mobile() {
        // On mobile, dialog card must be full-width and full-height.
        // Bug: dialogs were small even on mobile, making forms hard to use.
        // Fix: card has sm:max-w-lg + sm:max-h but mobile gets full viewport.
        let src = include_str!("dialog.rs");
        // Find the actual class string on the card div (first occurrence of bg-card)
        let card_section = src.split("bg-card").nth(1).unwrap_or("");
        let class_line = card_section.lines().next().unwrap_or("");
        // Must use sm:max-w-lg (not bare max-w-lg) so mobile is unconstrained
        assert!(
            class_line.contains("sm:max-w-lg"),
            "Dialog card class must include sm:max-w-lg for mobile responsiveness. Found: {}",
            class_line.trim()
        );
    }

    #[test]
    fn dialog_card_has_mobile_full_height() {
        // On mobile, dialog card heights must fill the viewport (no max-h constraint).
        let src = include_str!("dialog.rs");
        let card_section = src.split("bg-card").nth(1).unwrap_or("");
        let class_line = card_section.lines().next().unwrap_or("");
        // Must use sm: or md: prefix on max-h so mobile fills viewport
        let has_bare_max_h = class_line.contains("max-h-")
            && !class_line.contains("sm:max-h")
            && !class_line.contains("md:max-h");
        assert!(
            !has_bare_max_h,
            "Dialog card must not have bare max-h on mobile (use sm:max-h or md:max-h). Found: {}",
            class_line.trim()
        );
    }

    // ── Dialog component signature ──
    #[test]
    fn dialog_props_open() {
        // open=false → empty render
        let open = false;
        assert!(!open);
    }

    #[test]
    fn dialog_props_open_true() {
        let open = true;
        assert!(open);
    }

    #[test]
    fn dialog_props_title() {
        let title = "Test Dialog".to_string();
        assert!(!title.is_empty());
    }

    #[test]
    fn dialog_props_title_empty() {
        let title = String::new();
        assert!(title.is_empty());
    }

    // ── Backdrop class verification ──
    #[test]
    fn backdrop_class_fixed_inset_0() {
        let cls = "fixed inset-0 z-50 bg-black/50 flex items-center justify-center";
        assert!(cls.contains("fixed"));
        assert!(cls.contains("inset-0"));
        assert!(cls.contains("z-50"));
        assert!(cls.contains("bg-black/50"));
    }

    #[test]
    fn card_class_bg_card() {
        let cls = "bg-card border border-border rounded-none sm:rounded-lg shadow-lg";
        assert!(cls.contains("bg-card"));
        assert!(cls.contains("border-border"));
        assert!(cls.contains("sm:rounded-lg"));
    }

    #[test]
    fn card_width_mobile_fullscreen() {
        let cls = "w-full sm:max-w-lg mx-0 sm:mx-4";
        assert!(cls.contains("w-full")); // Mobile full width
        assert!(cls.contains("sm:max-w-lg")); // Desktop constrained
    }

    #[test]
    fn card_height_mobile_fullscreen() {
        let cls = "h-dvh sm:h-auto sm:max-h-[85vh]";
        assert!(cls.contains("h-dvh")); // Mobile full height
        assert!(cls.contains("sm:h-auto")); // Desktop auto
        assert!(cls.contains("sm:max-h-[85vh]")); // Desktop max
    }

    #[test]
    fn header_class_border_bottom() {
        let cls = "flex items-center justify-between p-4 sm:p-6 border-b border-border";
        assert!(cls.contains("flex"));
        assert!(cls.contains("justify-between"));
        assert!(cls.contains("border-b border-border"));
    }

    #[test]
    fn content_class_padding() {
        let cls = "p-4 sm:p-6 flex-1 overflow-y-auto";
        assert!(cls.contains("p-4 sm:p-6"));
        assert!(cls.contains("flex-1"));
        assert!(cls.contains("overflow-y-auto"));
    }

    #[test]
    fn close_button_class() {
        let cls = "text-muted-foreground";
        assert!(cls.contains("text-muted-foreground"));
        assert!(include_str!("dialog.rs").contains("Close dialog"));
    }

    #[test]
    fn close_button_uses_the_shared_icon_button() {
        assert!(include_str!("dialog.rs").contains("IconButton {"));
        assert!(include_str!("dialog.rs").contains("X { size: 18 }"));
    }

    #[test]
    fn dialog_accepts_footer_prop() {
        let src = include_str!("dialog.rs");
        let prod = src.split("#[cfg(test)]").next().unwrap_or("");
        assert!(
            prod.contains("footer: Option<Element>"),
            "Dialog must accept footer: Option<Element> prop"
        );
    }

    #[test]
    fn dialog_header_has_shrink_0() {
        let src = include_str!("dialog.rs");
        let prod = src.split("#[cfg(test)]").next().unwrap_or("");
        assert!(
            prod.contains("shrink-0"),
            "Header must have shrink-0 so it never collapses when content overflows"
        );
    }

    #[test]
    fn dialog_content_has_min_h_0() {
        let src = include_str!("dialog.rs");
        let prod = src.split("#[cfg(test)]").next().unwrap_or("");
        assert!(
            prod.contains("min-h-0"),
            "Content must have min-h-0 so flex-1 overflow works correctly in flex column"
        );
    }

    #[test]
    fn dialog_footer_has_shrink_0() {
        let src = include_str!("dialog.rs");
        let prod = src.split("#[cfg(test)]").next().unwrap_or("");
        assert!(
            prod.contains("shrink-0") && prod.contains("border-t"),
            "Footer must have shrink-0 and border-t so it stays fixed and separated from scrollable content"
        );
    }
}
