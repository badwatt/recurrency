//! Drives a real `VirtualDom` from tests: finds a control by the attribute it
//! announces, marks the scope that owns it, and sends the event a browser would.
//!
//! Every attribute written here is dynamic in the component, which is also what
//! makes the node addressable: SSR only gives a hydration id to dynamic nodes.

use dioxus::core::{AttributeValue, DynamicNode, ElementId, Event, RuntimeGuard};
use dioxus::prelude::*;
use dioxus_html::{
    PlatformEventData, SerializedFormData, SerializedHtmlEventConverter, SerializedMouseData,
};
use std::rc::Rc;
use std::time::Duration;

/// A node a test can act on, with the scope that owns its handler.
type Target = (ScopeId, ElementId);

fn text_of(value: &AttributeValue) -> Option<String> {
    match value {
        AttributeValue::Text(text) => Some(text.clone()),
        AttributeValue::Int(number) => Some(number.to_string()),
        AttributeValue::Float(number) => Some(number.to_string()),
        AttributeValue::Bool(flag) => Some(flag.to_string()),
        AttributeValue::Listener(_) | AttributeValue::Any(_) | AttributeValue::None => None,
    }
}

fn walk(dom: &VirtualDom, node: &VNode, owner: ScopeId, visit: &mut dyn FnMut(&VNode, ScopeId)) {
    visit(node, owner);
    for (index, dynamic) in node.dynamic_nodes.iter().enumerate() {
        match dynamic {
            DynamicNode::Component(component) => {
                if let Some(scope) = component.mounted_scope(index, node, dom)
                    && let Some(root) = scope.try_root_node()
                {
                    walk(dom, root, scope.id(), visit);
                }
            }
            DynamicNode::Fragment(nodes) => {
                for child in nodes {
                    walk(dom, child, owner, visit);
                }
            }
            DynamicNode::Text(_) | DynamicNode::Placeholder(_) => {}
        }
    }
}

/// Every node that announces `label` through `aria-label`.
fn targets_by_label(dom: &VirtualDom, label: &str) -> Vec<Target> {
    targets(dom, "aria-label", label)
}

/// The input that shows `placeholder`.
fn targets_by_placeholder(dom: &VirtualDom, placeholder: &str) -> Vec<Target> {
    targets(dom, "placeholder", placeholder)
}

fn targets(dom: &VirtualDom, attribute: &str, expected: &str) -> Vec<Target> {
    let mut found = Vec::new();
    let mut collect = |node: &VNode, owner: ScopeId| {
        let mut index = 0;
        for candidate in node.dynamic_attrs.iter().flatten() {
            let matches = candidate.name == attribute
                && text_of(&candidate.value).as_deref() == Some(expected);
            if matches && let Some(id) = node.mounted_dynamic_attribute(index, dom) {
                found.push((owner, id));
            }
            index += 1;
        }
    };
    if let Some(root) = dom.base_scope().try_root_node() {
        walk(dom, root, dom.base_scope().id(), &mut collect);
    }
    found
}

/// Renders the tree so that components mount and their children become
/// addressable, then returns the HTML a browser would have received.
pub fn html(dom: &VirtualDom) -> String {
    install_event_converter();
    dioxus_ssr::pre_render(dom)
}

/// The browser installs this converter; without it every event panics on the
/// missing converter instead of reaching the handler.
pub(crate) fn install_event_converter() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| dioxus_html::set_event_converter(Box::new(SerializedHtmlEventConverter)));
}

#[test]
fn a_button_is_found_by_its_label_and_its_handler_runs() {
    fn probe() -> Element {
        let mut clicks = use_signal(|| 0_u32);
        rsx! {
            button {
                aria_label: format!("Probe {}", clicks()),
                onclick: move |_| clicks += 1,
                "Probe"
            }
        }
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("test runtime");
    runtime.block_on(async {
        let mut dom = VirtualDom::new(probe);
        dom.rebuild_in_place();
        let _ = html(&dom);
        click(&mut dom, "Probe 0").await;
        assert!(html(&dom).contains("Probe 1"));
    });
}

/// Mounts `component`, lets its effects run, and returns the resulting HTML.
pub fn rendered<P: dioxus::core::Properties + 'static>(
    component: fn(P) -> Element,
    props: P,
) -> String {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("test runtime");
    runtime.block_on(async {
        let mut dom = VirtualDom::new_with_props(component, props);
        dom.rebuild_in_place();
        settle(&mut dom).await;
        html(&dom)
    })
}

/// Polls tasks and re-renders until nothing is left to do.
pub async fn settle(dom: &mut VirtualDom) {
    install_event_converter();
    // A handler may spawn work that touches the store; the frame is only
    // complete once the scheduler has been idle twice in a row.
    let mut idle = 0;
    for _ in 0..64 {
        dom.render_immediate_to_vec();
        if tokio::time::timeout(Duration::from_millis(100), dom.wait_for_work())
            .await
            .is_err()
        {
            idle += 1;
            if idle == 2 {
                break;
            }
        } else {
            idle = 0;
        }
    }
    dom.render_immediate_to_vec();
}

fn dispatch(dom: &mut VirtualDom, event: &str, data: Rc<dyn std::any::Any>, targets: Vec<Target>) {
    install_event_converter();
    let _runtime = RuntimeGuard::new(dom.runtime());
    for (scope, id) in targets {
        dom.mark_dirty(scope);
        dom.runtime()
            .handle_event(event, Event::new(data.clone(), true), id);
    }
}

/// Clicks every control labelled `label`, then settles.
pub async fn click(dom: &mut VirtualDom, label: &str) {
    let found = targets_by_label(dom, label);
    assert!(!found.is_empty(), "no control announces aria-label={label}");
    let data = platform(SerializedMouseData::default());
    dispatch(dom, "click", data, found);
    settle(dom).await;
}

fn platform<T: 'static>(data: T) -> Rc<PlatformEventData> {
    Rc::new(PlatformEventData::new(Box::new(data)))
}

/// Types `value` into the field showing `placeholder`, then settles.
pub async fn type_into(dom: &mut VirtualDom, placeholder: &str, value: &str) {
    let found = targets_by_placeholder(dom, placeholder);
    assert!(
        !found.is_empty(),
        "no input shows placeholder={placeholder}"
    );
    let data = platform(SerializedFormData::new(value.to_string(), Vec::new()));
    dispatch(dom, "input", data, found);
    settle(dom).await;
}
