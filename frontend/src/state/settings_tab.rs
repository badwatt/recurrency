//! Which tab of Accounts & categories a screen asked for.

use dioxus::prelude::*;

/// `true` opens Categories, `false` Accounts. Cleared once the page reads it.
pub static SETTINGS_CATEGORIES: GlobalSignal<Option<bool>> = Signal::global(|| None);
