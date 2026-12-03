//! The money search lives in the bar, not on the page: one field, whatever
//! screen asked for it.

use dioxus::prelude::*;

/// What the bar's search field holds. Money filters by it; nothing else does.
pub static MONEY_SEARCH: GlobalSignal<String> = Signal::global(String::new);

/// The field's DOM id, so the keyboard shortcut can reach it from script.
pub const MONEY_SEARCH_ID: &str = "money-search";

/// Whether the phone's search bar is unfolded under the top bar.
pub static SEARCH_OPEN: GlobalSignal<bool> = Signal::global(|| false);
