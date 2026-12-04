//! What the phone's back button does. Android asks the page on every press and
//! `index.html` answers: an open overlay closes first, Settings returns to the
//! screen it was opened from, and anywhere else a press only asks to be
//! repeated before it leaves the app.

use dioxus::prelude::*;
use dioxus::router::Navigator;
use std::cell::RefCell;

type OverlayKey = (ScopeId, &'static str);
type CloseOverlay = Box<dyn FnMut()>;

thread_local! {
    /// What is open, innermost last. Each entry closes itself when asked.
    static OPEN: RefCell<Vec<(OverlayKey, CloseOverlay)>> = const { RefCell::new(Vec::new()) };
    /// The screen Settings was opened from: its back press returns there.
    static SETTINGS_FROM: RefCell<Option<crate::Route>> = const { RefCell::new(None) };
}

/// How many overlays are open. The page hands it to Android, which decides
/// whether a press may leave the app.
pub static OPEN_OVERLAYS: GlobalSignal<usize> = Signal::global(|| 0);

/// While `open` is true, the back button calls `close` before anything else.
pub fn use_closes_on_back(what: &'static str, open: bool, close: impl FnMut() + Clone + 'static) {
    let key = (dioxus::core::current_scope_id(), what);
    use_effect(use_reactive!(|(open,)| {
        if open {
            register(key, close.clone());
        } else {
            release(key);
        }
        publish();
    }));
    use_drop(move || {
        release(key);
        publish();
    });
}

/// Remember the last screen outside Settings, even across Settings subsections.
pub fn use_settings_return(current: crate::Route) {
    use_effect(use_reactive!(|(current,)| {
        if !is_settings(&current) {
            SETTINGS_FROM.with(|slot| *slot.borrow_mut() = Some(current));
        }
    }));
}

/// The screens under Settings, which share one way back.
pub fn is_settings(route: &crate::Route) -> bool {
    matches!(
        route,
        crate::Route::Settings {}
            | crate::Route::SettingsProfile {}
            | crate::Route::SettingsPreferences {}
            | crate::Route::SettingsAppearance {}
            | crate::Route::SettingsAi {}
            | crate::Route::SettingsMoney {}
            | crate::Route::SettingsNotifications {}
            | crate::Route::SettingsData {}
            | crate::Route::SettingsServer {}
            | crate::Route::SettingsAboutPage {}
            | crate::Route::SettingsAdmin {}
            | crate::Route::SettingsAccounts {}
            | crate::Route::SettingsCategories {}
            | crate::Route::Accounts {}
            | crate::Route::Categories {}
    )
}

/// What the page does with a back press Android let it handle.
pub fn handle_back(in_settings: bool, nav: Navigator) {
    match back_action(in_settings) {
        BackAction::Close => publish(),
        BackAction::LeaveSettings(route) => {
            nav.replace(route.unwrap_or(crate::Route::Dashboard {}));
        }
        BackAction::ConfirmExit => {}
    }
}

#[derive(Debug, PartialEq)]
enum BackAction {
    Close,
    LeaveSettings(Option<crate::Route>),
    ConfirmExit,
}

fn back_action(in_settings: bool) -> BackAction {
    if close_top() {
        return BackAction::Close;
    }
    if in_settings {
        return BackAction::LeaveSettings(SETTINGS_FROM.with(|slot| slot.borrow_mut().take()));
    }
    BackAction::ConfirmExit
}

fn register(key: OverlayKey, close: impl FnMut() + 'static) {
    OPEN.with(|open| {
        let mut open = open.borrow_mut();
        open.retain(|(existing, _)| *existing != key);
        open.push((key, Box::new(close)));
    });
}

fn release(key: OverlayKey) {
    OPEN.with(|open| open.borrow_mut().retain(|(existing, _)| *existing != key));
}

/// Closes the overlay opened last, and says whether there was one.
fn close_top() -> bool {
    let top = OPEN.with(|open| open.borrow_mut().pop());
    top.is_some_and(|(_, mut close)| {
        close();
        true
    })
}

fn publish() {
    *OPEN_OVERLAYS.write() = OPEN.with(|open| open.borrow().len());
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    fn overlay(closes: &Rc<Cell<u32>>) -> impl Fn() + Clone + 'static {
        let closes = Rc::clone(closes);
        move || closes.set(closes.get() + 1)
    }

    #[test]
    fn a_back_press_closes_the_overlay_opened_last() {
        let first = Rc::new(Cell::new(0));
        let second = Rc::new(Cell::new(0));
        register((ScopeId(1), "dialog"), overlay(&first));
        register((ScopeId(2), "dialog"), overlay(&second));

        assert!(close_top());
        assert_eq!((first.get(), second.get()), (0, 1));
        assert!(close_top());
        assert_eq!((first.get(), second.get()), (1, 1));
        assert!(!close_top());
    }

    #[test]
    fn a_closed_overlay_is_no_longer_closed_by_back() {
        let closes = Rc::new(Cell::new(0));
        register((ScopeId(1), "dialog"), overlay(&closes));
        release((ScopeId(1), "dialog"));

        assert!(!close_top());
        assert_eq!(closes.get(), 0);
    }

    #[test]
    fn settings_returns_where_it_came_from_once() {
        SETTINGS_FROM.with(|slot| *slot.borrow_mut() = Some(crate::Route::Dashboard {}));

        assert_eq!(
            back_action(true),
            BackAction::LeaveSettings(Some(crate::Route::Dashboard {}))
        );
        assert_eq!(back_action(true), BackAction::LeaveSettings(None));
    }

    #[test]
    fn elsewhere_a_back_press_only_asks_to_repeat() {
        assert_eq!(back_action(false), BackAction::ConfirmExit);
    }

    #[test]
    fn an_open_overlay_closes_before_settings_goes_back() {
        SETTINGS_FROM.with(|slot| *slot.borrow_mut() = Some(crate::Route::Dashboard {}));
        let closes = Rc::new(Cell::new(0));
        register((ScopeId(1), "sheet"), overlay(&closes));

        assert_eq!(back_action(true), BackAction::Close);
        assert_eq!(closes.get(), 1);
        assert_eq!(
            back_action(true),
            BackAction::LeaveSettings(Some(crate::Route::Dashboard {}))
        );
    }

    #[test]
    fn every_settings_screen_counts_as_settings() {
        assert!(is_settings(&crate::Route::SettingsMoney {}));
        assert!(is_settings(&crate::Route::Categories {}));
        assert!(!is_settings(&crate::Route::Dashboard {}));
    }
}
