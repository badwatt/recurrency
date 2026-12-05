use crate::models::preferences::PreferencesResponse;
use dioxus::prelude::*;

#[allow(dead_code)]
const THEME_KEY: &str = "recurrency-theme";
const VIEW_KEY: &str = "recurrency-subscriptions-view";
const TRANSACTIONS_VIEW_KEY: &str = "recurrency-one-off payments-view";
const UPDATES_KEY: &str = "recurrency-show-updates";

const THEME_FILE: &str = "theme.txt";
const VIEW_FILE: &str = "subscriptions_view.txt";
const TRANSACTIONS_VIEW_FILE: &str = "one-off payments_view.txt";
const UPDATES_FILE: &str = "show_updates.txt";

const VALID_VIEWS: [&str; 2] = ["grid", "list"];

fn is_valid_theme(theme: &str) -> bool {
    crate::theme::catalog::theme_by_id(theme.trim()).is_some()
}

/// Persist a preference value to localStorage (WASM) or a file (native).
fn persist_local(key: &str, file_name: &str, value: &str) {
    #[cfg(test)]
    {
        let _ = (key, file_name, value);
        return;
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = file_name;
        if let Some(storage) = web_sys::window()
            .and_then(|w| w.local_storage().ok())
            .flatten()
        {
            let _ = storage.set_item(key, value);
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = key;
        crate::state::persistence::write(file_name, value);
    }
}

/// Read a persisted preference value from localStorage (WASM) or a file (native).
fn read_local(key: &str, file_name: &str) -> Option<String> {
    #[cfg(test)]
    {
        let _ = (key, file_name);
        return None;
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = file_name;
        if let Some(storage) = web_sys::window()
            .and_then(|w| w.local_storage().ok())
            .flatten()
            && let Ok(Some(value)) = storage.get_item(key)
        {
            return Some(value);
        }
        None
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = key;
        crate::state::persistence::read(file_name)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PreferencesState {
    pub preferences: PreferencesResponse,
    pub is_loading: bool,
    pub initialized: bool,
    /// Local-only view preference for the transactions page.
    pub transactions_view: String,
    /// Whether the in-app update banner is allowed to appear.
    pub show_updates: bool,
    /// True when the view mode was set locally (hydrated or toggled), meaning
    /// it must take precedence over the server value fetched later.
    view_from_local: bool,
    /// True when the theme was hydrated from disk or explicitly selected on
    /// this device. A server preferences response must not overwrite it.
    theme_from_local: bool,
    /// True when the current theme still needs to be written to the server.
    theme_dirty: bool,
    /// True when the list/grid choice still needs to be written to the server.
    view_dirty: bool,
}

impl Default for PreferencesState {
    fn default() -> Self {
        Self {
            preferences: PreferencesResponse::default(),
            is_loading: false,
            initialized: false,
            transactions_view: "list".into(),
            show_updates: true,
            view_from_local: false,
            theme_from_local: false,
            theme_dirty: false,
            view_dirty: false,
        }
    }
}

impl PreferencesState {
    /// Get current theme name.
    pub fn theme(&self) -> &str {
        &self.preferences.theme
    }

    /// Get current subscriptions view mode.
    pub fn subscriptions_view(&self) -> &str {
        &self.preferences.subscriptions_view
    }

    /// Get current transactions view mode.
    pub fn transactions_view(&self) -> &str {
        &self.transactions_view
    }

    pub fn show_updates(&self) -> bool {
        self.show_updates
    }

    pub fn theme_dirty(&self) -> bool {
        self.theme_dirty
    }

    /// Mark the current theme as persisted on the server.
    pub fn mark_theme_synced(&mut self) {
        self.theme_dirty = false;
    }

    /// Whether the list/grid choice still needs to reach the server.
    pub fn view_dirty(&self) -> bool {
        self.view_dirty
    }

    pub fn mark_view_synced(&mut self) {
        self.view_dirty = false;
    }

    pub fn set_show_updates(&mut self, show: bool) {
        self.show_updates = show;
        persist_local(
            UPDATES_KEY,
            UPDATES_FILE,
            if show { "true" } else { "false" },
        );
    }

    /// Get first day of week: "monday" or "sunday" (default: "monday").
    pub fn first_day_of_week(&self) -> &str {
        &self.preferences.first_day_of_week
    }

    /// User-selected date format, normalized to slash notation. Falls back to
    /// the browser/system locale for old or invalid stored values.
    pub fn date_format(&self) -> String {
        let stored = self.preferences.date_format.replace('-', "/");
        if matches!(stored.as_str(), "DD/MM/YYYY" | "MM/DD/YYYY" | "YYYY/MM/DD") {
            stored
        } else {
            let locale = crate::utils::dates::get_locale();
            crate::utils::dates::get_date_format_from_locale(&locale).to_string()
        }
    }

    pub fn set_date_format(&mut self, format: String) {
        if matches!(format.as_str(), "DD/MM/YYYY" | "MM/DD/YYYY" | "YYYY/MM/DD") {
            self.preferences.date_format = format;
        }
    }

    pub fn set_loading(&mut self) {
        self.is_loading = true;
    }

    pub fn set_data(&mut self, prefs: PreferencesResponse) {
        let local_theme = self
            .theme_from_local
            .then(|| self.preferences.theme.clone());
        self.preferences = prefs;
        if let Some(theme) = local_theme {
            // The device theme is authoritative; a server response must never
            // reset it to the server default.
            self.preferences.theme = theme;
        }
        self.is_loading = false;
        self.initialized = true;
    }

    /// Apply only the theme from a server response, without touching the
    /// page-level view/date state or the `initialized` flag. Used by the shell
    /// poll so the theme syncs even before the subscriptions page loads.
    pub fn apply_server_theme(&mut self, prefs: &PreferencesResponse) -> Option<String> {
        if self.theme_dirty {
            return Some(self.preferences.theme.clone());
        }
        if VALID_VIEWS.contains(&prefs.subscriptions_view.as_str()) && !self.view_dirty {
            self.preferences.subscriptions_view = prefs.subscriptions_view.clone();
            persist_local(VIEW_KEY, VIEW_FILE, &self.preferences.subscriptions_view);
        }
        if prefs.theme_is_set {
            self.preferences.theme = prefs.theme.clone();
            self.theme_from_local = false;
            persist_local(THEME_KEY, THEME_FILE, &self.preferences.theme);
            None
        } else if self.theme_from_local {
            Some(self.preferences.theme.clone())
        } else {
            None
        }
    }

    /// Merge a server preferences response into the local state.
    ///
    /// An explicitly saved server theme wins on every device. When the server
    /// has no theme row yet, keep an existing local choice and return it so the
    /// caller can migrate it to the server; otherwise adopt the server default.
    pub fn apply_server_preferences(&mut self, prefs: PreferencesResponse) -> Option<String> {
        let local_theme = self.preferences.theme.clone();
        let local_theme_was_set = self.theme_from_local;
        let server_theme_is_set = prefs.theme_is_set;
        let server_theme = prefs.theme.clone();

        self.preferences = prefs;
        self.is_loading = false;
        self.initialized = true;

        if self.theme_dirty {
            self.preferences.theme = local_theme.clone();
            self.theme_from_local = true;
            return Some(local_theme);
        }

        if server_theme_is_set {
            self.theme_from_local = false;
            self.theme_dirty = false;
            persist_local(THEME_KEY, THEME_FILE, &server_theme);
            None
        } else if local_theme_was_set {
            self.preferences.theme = local_theme.clone();
            self.theme_from_local = true;
            Some(local_theme)
        } else {
            self.theme_from_local = false;
            None
        }
    }

    pub fn set_theme(&mut self, theme: String) {
        // Only accept themes from the catalogue; reject unknown values.
        if is_valid_theme(&theme) {
            self.preferences.theme = theme.clone();
            self.theme_from_local = true;
            self.theme_dirty = true;
            persist_local(THEME_KEY, THEME_FILE, &theme);
        }
    }

    pub fn set_subscriptions_view(&mut self, view: String) {
        if VALID_VIEWS.contains(&view.as_str()) {
            persist_local(VIEW_KEY, VIEW_FILE, &view);
            self.view_from_local = true;
            self.view_dirty = true;
        }
        self.preferences.subscriptions_view = view;
    }

    pub fn set_transactions_view(&mut self, view: String) {
        if VALID_VIEWS.contains(&view.as_str()) {
            persist_local(TRANSACTIONS_VIEW_KEY, TRANSACTIONS_VIEW_FILE, &view);
            self.transactions_view = view;
        }
    }

    /// Whether the current view mode was set locally and must win over the
    /// server preferences fetched after startup.
    pub fn has_local_view(&self) -> bool {
        self.view_from_local
    }

    pub fn has_local_theme(&self) -> bool {
        self.theme_from_local
    }

    /// Restore the theme from its durable file if the first hydration ran
    /// before the data directory was available. Never invents a default.
    pub fn rehydrate_local_theme(&mut self) {
        if self.theme_from_local {
            return;
        }
        if let Some(theme) = read_local(THEME_KEY, THEME_FILE).as_deref().map(str::trim)
            && is_valid_theme(theme)
        {
            self.preferences.theme = theme.to_string();
            self.theme_from_local = true;
        }
    }

    pub fn ensure_theme_persisted(&self) {
        if self.theme_from_local {
            persist_local(THEME_KEY, THEME_FILE, self.theme());
        }
    }

    pub fn set_first_day_of_week(&mut self, day: String) {
        self.preferences.first_day_of_week = day;
    }

    /// Apply locally persisted preferences, ignoring unknown values.
    pub fn apply_local_preferences(
        &mut self,
        theme: Option<&str>,
        subscriptions_view: Option<&str>,
    ) {
        if let Some(theme) = theme.map(str::trim)
            && is_valid_theme(theme)
        {
            self.preferences.theme = theme.to_string();
            self.theme_from_local = true;
        }
        if let Some(view) = subscriptions_view.map(str::trim)
            && VALID_VIEWS.contains(&view)
        {
            self.preferences.subscriptions_view = view.to_string();
            self.view_from_local = true;
        }
    }

    /// Hydrate theme and view mode from localStorage (WASM) or files (native).
    pub fn hydrate_from_storage(&mut self) {
        let theme = read_local(THEME_KEY, THEME_FILE);
        let view = read_local(VIEW_KEY, VIEW_FILE);
        let transactions_view = read_local(TRANSACTIONS_VIEW_KEY, TRANSACTIONS_VIEW_FILE);
        let show_updates = read_local(UPDATES_KEY, UPDATES_FILE);
        self.apply_local_preferences(theme.as_deref(), view.as_deref());
        if let Some(view) = transactions_view.as_deref().map(str::trim)
            && VALID_VIEWS.contains(&view)
        {
            self.transactions_view = view.to_string();
        }
        if let Some(show) = show_updates.as_deref().map(str::trim) {
            self.show_updates = show != "false";
        }
    }

    /// Build the state already hydrated from persistent storage so the first
    /// render uses the user's saved theme and view mode (no grid flash).
    pub fn hydrated() -> Self {
        let mut state = Self::default();
        state.hydrate_from_storage();
        state
    }
}

pub static PREFERENCES: GlobalSignal<PreferencesState> = Signal::global(PreferencesState::hydrated);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_system_grid_monday() {
        let state = PreferencesState::default();
        assert_eq!(state.theme(), "mocha");
        assert_eq!(state.subscriptions_view(), "grid");
        assert_eq!(state.first_day_of_week(), "monday");
    }

    #[test]
    fn set_theme() {
        let mut state = PreferencesState::default();
        state.set_theme("dark".into());
        assert_eq!(state.theme(), "dark");
    }

    #[test]
    fn set_theme_accepts_catalogue_themes() {
        let mut state = PreferencesState::default();
        state.set_theme("mocha-bloom".into());
        assert_eq!(state.theme(), "mocha-bloom");
        state.set_theme("tokyo-night".into());
        assert_eq!(state.theme(), "tokyo-night");
        state.set_theme("solarized-light".into());
        assert_eq!(state.theme(), "solarized-light");
    }

    #[test]
    fn set_theme_accepts_every_catalogue_theme() {
        for theme in crate::theme::catalog::THEMES {
            let mut state = PreferencesState::default();
            state.set_theme(theme.id.to_string());
            assert_eq!(state.theme(), theme.id);
        }
    }

    #[test]
    fn date_format_uses_user_preference_and_normalizes_hyphens() {
        let mut state = PreferencesState::default();
        state.preferences.date_format = "MM-DD-YYYY".into();
        assert_eq!(state.date_format(), "MM/DD/YYYY");
        state.set_date_format("YYYY/MM/DD".into());
        assert_eq!(state.date_format(), "YYYY/MM/DD");
    }

    #[test]
    fn updates_are_visible_by_default() {
        assert!(PreferencesState::default().show_updates());
    }

    #[test]
    fn updates_can_be_disabled() {
        let mut state = PreferencesState::default();
        state.set_show_updates(false);
        assert!(!state.show_updates());
    }

    #[test]
    fn transactions_view_defaults_to_list() {
        assert_eq!(PreferencesState::default().transactions_view(), "list");
    }

    #[test]
    fn set_transactions_view() {
        let mut state = PreferencesState::default();
        state.set_transactions_view("grid".into());
        assert_eq!(state.transactions_view(), "grid");
    }

    #[test]
    fn set_subscriptions_view() {
        let mut state = PreferencesState::default();
        state.set_subscriptions_view("list".into());
        assert_eq!(state.subscriptions_view(), "list");
    }

    #[test]
    fn set_first_day_of_week() {
        let mut state = PreferencesState::default();
        state.set_first_day_of_week("sunday".into());
        assert_eq!(state.first_day_of_week(), "sunday");
        state.set_first_day_of_week("monday".into());
        assert_eq!(state.first_day_of_week(), "monday");
    }

    #[test]
    fn set_data_marks_initialized() {
        let mut state = PreferencesState::default();
        state.set_data(PreferencesResponse {
            theme: "mocha".into(),
            theme_is_set: true,
            subscriptions_view: "list".into(),
            first_day_of_week: "monday".into(),
            date_format: "DD-MM-YYYY".into(),
        });
        assert!(state.initialized);
        assert_eq!(state.theme(), "mocha");
    }

    #[test]
    fn shell_theme_sync_does_not_claim_preferences_initialized() {
        let mut state = PreferencesState::default();
        state.set_theme("dark".into());
        state.mark_theme_synced();
        let push = state.apply_server_theme(&PreferencesResponse {
            theme: "nord".into(),
            theme_is_set: true,
            subscriptions_view: "grid".into(),
            first_day_of_week: "monday".into(),
            date_format: "DD/MM/YYYY".into(),
        });
        assert_eq!(push, None);
        assert_eq!(state.theme(), "nord");
        assert!(!state.initialized);
    }

    #[test]
    fn server_explicit_theme_wins_over_local_choice() {
        let mut state = PreferencesState::default();
        state.set_theme("dark".into());
        state.mark_theme_synced();
        let push = state.apply_server_preferences(PreferencesResponse {
            theme: "latte".into(),
            theme_is_set: true,
            subscriptions_view: "grid".into(),
            first_day_of_week: "monday".into(),
            date_format: "DD/MM/YYYY".into(),
        });
        assert_eq!(push, None);
        assert_eq!(state.theme(), "latte");
        assert!(!state.has_local_theme());
    }

    #[test]
    fn unsynced_local_theme_wins_until_the_server_has_it() {
        let mut state = PreferencesState::default();
        state.set_theme("dracula".into());
        let server = PreferencesResponse {
            theme: "latte".into(),
            theme_is_set: true,
            subscriptions_view: "grid".into(),
            first_day_of_week: "monday".into(),
            date_format: "DD/MM/YYYY".into(),
        };
        assert_eq!(
            state.apply_server_theme(&server).as_deref(),
            Some("dracula")
        );
        assert_eq!(state.theme(), "dracula");
        assert!(state.theme_dirty());

        state.mark_theme_synced();
        assert_eq!(state.apply_server_theme(&server), None);
        assert_eq!(state.theme(), "latte");
        assert!(!state.theme_dirty());
    }

    #[test]
    fn server_without_theme_keeps_and_returns_local_choice() {
        let mut state = PreferencesState::default();
        state.set_theme("dark".into());
        let push = state.apply_server_preferences(PreferencesResponse {
            theme: "mocha".into(),
            theme_is_set: false,
            subscriptions_view: "grid".into(),
            first_day_of_week: "monday".into(),
            date_format: "DD/MM/YYYY".into(),
        });
        assert_eq!(push.as_deref(), Some("dark"));
        assert_eq!(state.theme(), "dark");
        assert!(state.has_local_theme());
    }

    #[test]
    fn set_loading_state() {
        let mut state = PreferencesState::default();
        state.set_loading();
        assert!(state.is_loading);
    }

    #[test]
    fn set_data_clears_loading() {
        let mut state = PreferencesState::default();
        state.set_loading();
        state.set_data(PreferencesResponse::default());
        assert!(!state.is_loading);
    }

    #[test]
    fn default_not_initialized() {
        let state = PreferencesState::default();
        assert!(!state.initialized);
    }

    // ── Theme persistence tests ──
    #[test]
    fn set_theme_updates_preferences() {
        let mut state = PreferencesState::default();
        state.set_theme("dark".into());
        assert_eq!(state.theme(), "dark");
    }

    #[test]
    fn set_theme_does_not_persist_by_itself() {
        // set_theme only updates in-memory state
        // Persistence should be handled separately
        let mut state = PreferencesState::default();
        state.set_theme("mocha".into());
        assert_eq!(state.theme(), "mocha");
        // State has the theme but no localStorage persistence yet
    }

    #[test]
    fn preferences_state_can_be_updated_multiple_times() {
        let mut state = PreferencesState::default();
        state.set_theme("light".into());
        assert_eq!(state.theme(), "light");
        state.set_theme("dark".into());
        assert_eq!(state.theme(), "dark");
        // "system" is rejected — theme stays "dark"
        state.set_theme("system".into());
        assert_eq!(state.theme(), "dark");
    }

    #[test]
    fn preferences_state_clone() {
        let state = PreferencesState::default();
        let cloned = state.clone();
        assert_eq!(state, cloned);
    }

    #[test]
    fn preferences_state_partial_eq() {
        let s1 = PreferencesState::default();
        let s2 = PreferencesState::default();
        assert_eq!(s1, s2);
    }

    #[test]
    fn preferences_state_set_data() {
        let mut state = PreferencesState::default();
        let resp = PreferencesResponse {
            theme: "catppuccin-mocha".into(),
            theme_is_set: true,
            subscriptions_view: "table".into(),
            first_day_of_week: "sunday".into(),
            date_format: "YYYY-MM-DD".into(),
        };
        state.set_data(resp);
        assert_eq!(state.theme(), "catppuccin-mocha");
        assert_eq!(state.subscriptions_view(), "table");
        assert_eq!(state.first_day_of_week(), "sunday");
        assert!(state.initialized);
        assert!(!state.is_loading);
    }

    #[test]
    fn preferences_state_set_subscriptions_view() {
        let mut state = PreferencesState::default();
        state.set_subscriptions_view("list".into());
        assert_eq!(state.subscriptions_view(), "list");
    }

    #[test]
    fn preferences_state_set_first_day_of_week() {
        let mut state = PreferencesState::default();
        state.set_first_day_of_week("sunday".into());
        assert_eq!(state.first_day_of_week(), "sunday");
    }

    // ── Additional PreferencesState tests ──
    #[test]
    fn preferences_state_debug() {
        let state = PreferencesState::default();
        let debug = format!("{:?}", state);
        assert!(debug.contains("PreferencesState"));
    }

    #[test]
    fn preferences_state_default_not_loading() {
        let state = PreferencesState::default();
        assert!(!state.is_loading);
        assert!(!state.initialized);
    }

    #[test]
    fn preferences_state_theme_cycle() {
        let mut state = PreferencesState::default();
        assert_eq!(state.theme(), "mocha");
        state.set_theme("light".into());
        assert_eq!(state.theme(), "light");
        state.set_theme("dark".into());
        assert_eq!(state.theme(), "dark");
        state.set_theme("mocha".into());
        assert_eq!(state.theme(), "mocha");
        state.set_theme("system".into());
        assert_eq!(state.theme(), "mocha");
    }

    #[test]
    fn preferences_state_set_data_marks_initialized() {
        let mut state = PreferencesState::default();
        assert!(!state.initialized);
        state.set_data(PreferencesResponse::default());
        assert!(state.initialized);
    }

    #[test]
    fn preferences_response_default_values() {
        let resp = PreferencesResponse::default();
        assert_eq!(resp.theme, "mocha");
        assert_eq!(resp.subscriptions_view, "grid");
        assert_eq!(resp.first_day_of_week, "monday");
    }

    // ── Local hydration (view mode persistence) ──
    #[test]
    fn apply_local_preferences_restores_list_view() {
        let mut state = PreferencesState::default();
        state.apply_local_preferences(None, Some("list"));
        assert_eq!(state.subscriptions_view(), "list");
    }

    #[test]
    fn apply_local_preferences_restores_theme_and_view() {
        let mut state = PreferencesState::default();
        state.apply_local_preferences(Some("light"), Some("list"));
        assert_eq!(state.theme(), "light");
        assert_eq!(state.subscriptions_view(), "list");
    }

    #[test]
    fn apply_local_preferences_ignores_invalid_view() {
        let mut state = PreferencesState::default();
        state.apply_local_preferences(None, Some("table"));
        assert_eq!(state.subscriptions_view(), "grid");
    }

    #[test]
    fn apply_local_preferences_ignores_invalid_theme() {
        let mut state = PreferencesState::default();
        state.apply_local_preferences(Some("neon"), Some("list"));
        assert_eq!(state.theme(), "mocha");
        assert_eq!(state.subscriptions_view(), "list");
    }

    #[test]
    fn apply_local_preferences_trims_stored_values() {
        let mut state = PreferencesState::default();
        state.apply_local_preferences(Some(" dark\n"), Some(" list\n"));
        assert_eq!(state.theme(), "dark");
        assert_eq!(state.subscriptions_view(), "list");
    }

    #[test]
    fn apply_local_preferences_none_keeps_defaults() {
        let mut state = PreferencesState::default();
        state.apply_local_preferences(None, None);
        assert_eq!(state, PreferencesState::default());
    }

    #[test]
    fn apply_local_preferences_marks_view_as_local() {
        let mut state = PreferencesState::default();
        assert!(!state.has_local_view());
        state.apply_local_preferences(None, Some("list"));
        assert!(state.has_local_view());
    }

    #[test]
    fn invalid_stored_view_is_not_marked_as_local() {
        let mut state = PreferencesState::default();
        state.apply_local_preferences(None, Some("table"));
        assert!(!state.has_local_view());
    }

    #[test]
    fn toggling_view_marks_it_as_local() {
        let mut state = PreferencesState::default();
        assert!(!state.has_local_view());
        state.set_subscriptions_view("list".into());
        assert!(state.has_local_view());
    }

    #[test]
    fn invalid_view_is_not_marked_as_local() {
        let mut state = PreferencesState::default();
        state.set_subscriptions_view("table".into());
        assert!(!state.has_local_view());
    }

    #[test]
    fn valid_views_are_grid_and_list() {
        assert!(VALID_VIEWS.contains(&"grid"));
        assert!(VALID_VIEWS.contains(&"list"));
    }
    #[test]
    fn local_theme_wins_over_server_preferences() {
        let mut state = PreferencesState::default();
        state.apply_local_preferences(Some("dark"), None);
        assert!(state.has_local_theme());
        state.set_data(PreferencesResponse {
            theme: "light".into(),
            theme_is_set: true,
            subscriptions_view: "list".into(),
            first_day_of_week: "monday".into(),
            date_format: "DD/MM/YYYY".into(),
        });
        assert_eq!(state.theme(), "dark");
    }

    #[test]
    fn server_theme_applies_when_no_device_theme_exists() {
        let mut state = PreferencesState::default();
        assert!(!state.has_local_theme());
        state.set_data(PreferencesResponse {
            theme: "light".into(),
            ..PreferencesResponse::default()
        });
        assert_eq!(state.theme(), "light");
    }
}
