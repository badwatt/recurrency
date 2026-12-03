use dioxus::prelude::*;

use crate::components::page_header::PageHeader;

/// What every screen shares: the frame, the title on the left, its sentence,
/// and an optional action on the right. Pages only fill the body.
#[component]
pub fn PageLayout(
    title: String,
    subtitle: String,
    actions: Option<Element>,
    children: Element,
) -> Element {
    rsx! {
        div { class: "flex flex-col gap-5 p-4 md:p-6 pb-24 lg:pb-8 page-enter",
            PageHeader { title: title, subtitle: subtitle, actions: actions }
            {children}
        }
    }
}
