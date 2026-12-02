//! Binary entry point. All application code lives in the `recurrency_dioxus`
//! library so tests and the entry point compile from a single crate.
#![forbid(unsafe_code)]

fn main() {
    recurrency_dioxus::launch();
}
