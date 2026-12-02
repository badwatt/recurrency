//! Shared native shell primitives. They mirror the current Tailwind shapes
//! without copying markup: one navigation bar, one surface, one page header.

use crate::Route;
use crate::auth::AuthSession;
use crate::components::theme_picker;
use nsh_base::{button, input, theme};
use nsh_core::element::Owner;
use nsh_core::prelude::*;
use nsh_core::storage::Storage;
use std::cell::RefCell;
use uuid::Uuid;

const ROUTE_KEY: &str = "recurrency.route";

thread_local! {
    static PRIVACY: RefCell<Option<Signal<bool>>> = const { RefCell::new(None) };
    static SETTINGS_INTENT: RefCell<Option<Signal<Option<String>>>> = const { RefCell::new(None) };
    static AI_CHAT: RefCell<Option<Signal<bool>>> = const { RefCell::new(None) };
    static ROUTE: RefCell<Option<Signal<Route>>> = const { RefCell::new(None) };
    static NOTIFICATIONS: RefCell<Option<Signal<bool>>> = const { RefCell::new(None) };
    static MENU_STATE: RefCell<Option<MenuState>> = const { RefCell::new(None) };
    static MENU_VERSION: RefCell<Option<Signal<u64>>> = const { RefCell::new(None) };
    static SUBSCRIPTION_INTENT: RefCell<Option<Signal<Option<SubscriptionIntent>>>> = const { RefCell::new(None) };
    static LOGO_MODAL: RefCell<Option<crate::components::dialog::DialogHost>> = const { RefCell::new(None) };
    static MODAL_HOST: RefCell<Option<crate::components::dialog::DialogHost>> = const { RefCell::new(None) };
    static DIALOG_VERSION: RefCell<Option<Signal<u64>>> = const { RefCell::new(None) };
    static PENDING_CREATE: std::cell::Cell<Option<Create>> = const { std::cell::Cell::new(None) };
    static CREATE_TICK: RefCell<Option<Signal<u64>>> = const { RefCell::new(None) };
    static DATA_REVISION: RefCell<Option<Signal<u64>>> = const { RefCell::new(None) };
}
thread_local! {
    static COMPACT: RefCell<Option<Signal<bool>>> = const { RefCell::new(None) };
}

thread_local! {
    static SELECT_HOST: RefCell<Option<Signal<Option<u64>>>> = const { RefCell::new(None) };
    static SELECT_COUNTER: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// Bumped when the surface changes size: every screen is measured again,
    /// as a reload would, instead of keeping the width it was drawn at.
    static VIEWPORT_EPOCH: RefCell<Option<Signal<u64>>> = const { RefCell::new(None) };
    /// Accounts and categories with what uses them: read by the settings card,
    /// filled from the shell so a re-render cannot start the fetch again.
    static MONEY_COUNTS: RefCell<
        Option<Signal<Option<(
            Vec<crate::models::AccountWithCounts>,
            Vec<crate::models::CategoryWithCounts>,
        )>>>,
    > = const { RefCell::new(None) };
    /// The width the shell last answered for.
    static VIEWPORT_LAST: std::cell::Cell<f32> = const { std::cell::Cell::new(0.0) };
}

thread_local! {
    /// The shell's owner: a form opened from anywhere makes its signals here,
    /// so they live as long as the shell instead of dying with the button.
    static SHELL_OWNER: RefCell<Option<Owner>> = const { RefCell::new(None) };
}

pub fn init_shell_owner(owner: Owner) {
    SHELL_OWNER.with(|slot| *slot.borrow_mut() = Some(owner));
}

pub fn run_in_shell(create: impl FnOnce()) {
    let owner = SHELL_OWNER.with(|slot| *slot.borrow());
    match owner {
        Some(owner) if owner.is_live() => owner.run(create),
        _ => Owner::detached().run(create),
    }
}

/// [`Self::run_in_shell`] for something the caller needs back.
pub fn run_in_shell_with<T>(create: impl FnOnce() -> T) -> T {
    let owner = SHELL_OWNER.with(|slot| *slot.borrow());
    match owner {
        Some(owner) if owner.is_live() => owner.run(create),
        _ => Owner::detached().run(create),
    }
}

thread_local! {
    static SUBSCRIPTION_CREATOR: RefCell<Option<std::rc::Rc<dyn Fn(Option<chrono::NaiveDate>)>>> =
        const { RefCell::new(None) };
}

thread_local! {
    static TRANSACTION_CREATOR: RefCell<Option<std::rc::Rc<dyn Fn(Option<chrono::NaiveDate>)>>> =
        const { RefCell::new(None) };
    static DEBT_CREATOR: RefCell<Option<std::rc::Rc<dyn Fn(Option<chrono::NaiveDate>)>>> =
        const { RefCell::new(None) };
    static BUDGET_CREATOR: RefCell<Option<std::rc::Rc<dyn Fn(Option<chrono::NaiveDate>)>>> =
        const { RefCell::new(None) };
}

pub fn init_budget_creator(create: impl Fn(Option<chrono::NaiveDate>) + 'static) {
    BUDGET_CREATOR.with(|slot| {
        *slot.borrow_mut() = Some(std::rc::Rc::new(create));
    });
}

pub fn create_budget(date: Option<chrono::NaiveDate>) {
    BUDGET_CREATOR.with(|slot| {
        if let Some(create) = slot.borrow().as_ref() {
            let create = create.clone();
            run_in_shell(move || create(date));
        }
    });
}

pub fn init_transaction_creator(create: impl Fn(Option<chrono::NaiveDate>) + 'static) {
    TRANSACTION_CREATOR.with(|slot| {
        *slot.borrow_mut() = Some(std::rc::Rc::new(create));
    });
}

pub fn create_transaction(date: Option<chrono::NaiveDate>) {
    TRANSACTION_CREATOR.with(|slot| {
        if let Some(create) = slot.borrow().as_ref() {
            let create = create.clone();
            run_in_shell(move || create(date));
        }
    });
}

pub fn init_debt_creator(create: impl Fn(Option<chrono::NaiveDate>) + 'static) {
    DEBT_CREATOR.with(|slot| {
        *slot.borrow_mut() = Some(std::rc::Rc::new(create));
    });
}

pub fn create_debt(date: Option<chrono::NaiveDate>) {
    DEBT_CREATOR.with(|slot| {
        if let Some(create) = slot.borrow().as_ref() {
            let create = create.clone();
            run_in_shell(move || create(date));
        }
    });
}

pub fn init_subscription_creator(create: impl Fn(Option<chrono::NaiveDate>) + 'static) {
    SUBSCRIPTION_CREATOR.with(|slot| {
        *slot.borrow_mut() = Some(std::rc::Rc::new(create));
    });
}

pub fn create_subscription(date: Option<chrono::NaiveDate>) {
    SUBSCRIPTION_CREATOR.with(|slot| {
        if let Some(create) = slot.borrow().as_ref() {
            let create = create.clone();
            run_in_shell(move || create(date));
        }
    });
}

thread_local! {
    /// What Money is looking for. It lives at the shell so the top bar's field
    /// and the page share it, and so `/` or Ctrl+K can reach it from anywhere.
    static MONEY_SEARCH: RefCell<Option<Signal<String>>> = const { RefCell::new(None) };
    /// Whether the search field is showing on a phone, where the bar has no
    /// room for it until it is asked for.
    static SEARCH_OPEN: RefCell<Option<Signal<bool>>> = const { RefCell::new(None) };
}

pub fn search_open() -> Signal<bool> {
    SEARCH_OPEN.with(|slot| {
        if let Some(open) = *slot.borrow()
            && open.try_get().is_some()
        {
            return open;
        }
        let open = signal(false);
        *slot.borrow_mut() = Some(open);
        open
    })
}

/// The magnifier, the FAB and `/` all land here: Money's search, focused.
pub fn open_search() {
    let open = search_open();
    let _ = open.try_set(true);
    if stored_route() != Route::Money {
        navigate(Route::Money);
    }
    #[cfg(target_arch = "wasm32")]
    crate::web_files::focus_search();
}

pub fn money_counts() -> Signal<
    Option<(
        Vec<crate::models::AccountWithCounts>,
        Vec<crate::models::CategoryWithCounts>,
    )>,
> {
    MONEY_COUNTS.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_none() {
            *slot = Some(signal(None));
        }
        slot.expect("the slot was just filled")
    })
}

pub fn init_money_counts() {
    let _ = money_counts();
}

pub fn money_search() -> Signal<String> {
    MONEY_SEARCH.with(|slot| {
        if let Some(search) = *slot.borrow()
            && search.try_get().is_some()
        {
            return search;
        }
        let search = signal(String::new());
        *slot.borrow_mut() = Some(search);
        search
    })
}

/// Made once, at the shell's start, so a rebuilding bar never replaces the
/// field's text or the flag that shows it.
pub fn init_search() {
    let _ = money_search();
    let _ = search_open();
}

/// The field the top bar shows and Money filters by.
fn money_search_field(grow: bool) -> impl IntoElement {
    let search = money_search();
    view()
        // The pill keeps its width on a wide screen and takes what is left
        // while it stands in for the phone's bar.
        .w(if grow {
            nsh_core::geometry::Length::Auto
        } else {
            nsh_core::geometry::Length::from(px(248.0))
        })
        .flex_grow(if grow { 1.0 } else { 0.0 })
        .flex_shrink(if grow { 1.0 } else { 0.0 })
        .basis(if grow { px(0.0) } else { px(248.0) })
        .min_w(px(0.0))
        .h(px(34.0))
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .px(px(11.0))
        .rounded(px(999.0))
        .border(px(1.0))
        .border_color(move || theme().border)
        .bg(move || theme().card)
        .child(
            nsh_icon::icon(crate::components::icons::Lucide::Search)
                .size(px(14.0))
                .text_color(move || theme().muted_foreground),
        )
        .child(
            input()
                .value(search)
                .on_change(move |next: &str| {
                    search.set(next.to_string());
                    // Typing about money takes you to it.
                    if !next.is_empty() && crate::ui::stored_route() != Route::Money {
                        crate::ui::navigate(Route::Money);
                    }
                })
                .placeholder("Search")
                .auto_fill(nsh_core::element::AutoFill::Off)
                .h(px(30.0))
                .flex_grow(1.0)
                .basis(px(0.0))
                .min_w(px(0.0))
                .bg(move || theme().card.opacity(0.0))
                .text_size(px(13.0))
                .text_color(move || theme().foreground),
        )
        .child(
            // The keyboard shortcut, as a quiet hint.
            view()
                .px(px(5.0))
                .py(px(1.0))
                .rounded(px(4.0))
                .border(px(1.0))
                .border_color(move || theme().border.opacity(0.7))
                .child(
                    text("/")
                        .text_size(px(10.0))
                        .text_color(move || theme().muted_foreground),
                ),
        )
}

pub fn init_selects() {
    SELECT_HOST.with(|slot| {
        if slot.borrow().is_none() {
            *slot.borrow_mut() = Some(signal(None::<u64>));
        }
    });
    VIEWPORT_EPOCH.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_none() {
            *slot = Some(signal(0_u64));
        }
    });
}

/// Read by the shell so a resize redraws every screen at its new width.
pub fn viewport_epoch() -> Signal<u64> {
    VIEWPORT_EPOCH.with(|slot| {
        if let Some(epoch) = *slot.borrow() {
            return epoch;
        }
        let epoch = signal(0_u64);
        *slot.borrow_mut() = Some(epoch);
        epoch
    })
}

/// The surface changed size: the compact flag moves and the shell redraws.
/// Called from the page's resize listener and from the shell's own layout.
pub fn sync_viewport(width: f32) {
    let previous = VIEWPORT_LAST.with(std::cell::Cell::get);
    if (previous - width).abs() < 1.0 {
        return;
    }
    VIEWPORT_LAST.with(|last| last.set(width));
    set_compact(width < COMPACT_BELOW);
    let epoch = viewport_epoch();
    if let Some(current) = epoch.try_get() {
        let _ = epoch.try_set(current.wrapping_add(1));
    }
}

pub fn next_select_id() -> u64 {
    SELECT_COUNTER.with(|counter| {
        let next = counter.get().wrapping_add(1).max(1);
        counter.set(next);
        next
    })
}

pub fn claim_select(id: u64) {
    SELECT_HOST.with(|slot| {
        if let Some(host) = *slot.borrow() {
            host.set(Some(id));
        }
    });
}

pub fn release_select(id: u64) {
    SELECT_HOST.with(|slot| {
        if let Some(host) = *slot.borrow()
            && host.get() == Some(id)
        {
            host.set(None);
        }
    });
}

pub fn select_host() -> Option<Signal<Option<u64>>> {
    SELECT_HOST.with(|slot| *slot.borrow())
}

pub fn init_logo_modal() {
    LOGO_MODAL.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_none() {
            *slot = Some(crate::components::dialog::DialogHost::new());
        }
    });
}

/// The shell's dialog host, made once so it survives a re-render.
pub fn modal_host() -> crate::components::dialog::DialogHost {
    MODAL_HOST.with(|slot| {
        if let Some(host) = *slot.borrow() {
            return host;
        }
        let host = crate::components::dialog::DialogHost::new();
        *slot.borrow_mut() = Some(host);
        host
    })
}

pub fn open_logo_modal(build: impl Fn() -> AnyElement + 'static) {
    LOGO_MODAL.with(|slot| {
        if let Some(modal) = *slot.borrow() {
            modal.open(build);
        }
    });
}

pub fn close_logo_modal() {
    LOGO_MODAL.with(|slot| {
        if let Some(modal) = *slot.borrow() {
            modal.close();
        }
    });
    #[cfg(target_arch = "wasm32")]
    crate::web_files::restore_dialog_scrolls();
}

pub fn logo_modal_active() -> bool {
    LOGO_MODAL.with(|slot| slot.borrow().is_some_and(|modal| modal.active()))
}

pub fn logo_modal_overlay() -> AnyElement {
    LOGO_MODAL.with(|slot| match *slot.borrow() {
        Some(modal) => modal_overlay(modal),
        None => view().h(px(0.0)).into_element(),
    })
}

pub fn init_privacy() {
    crate::components::toast::init();
    PRIVACY.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_none() {
            *slot = Some(signal(false));
        }
    });
    DATA_REVISION.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_none() {
            *slot = Some(signal(0));
        }
    });
    SETTINGS_INTENT.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_none() {
            *slot = Some(signal(None));
        }
    });
    AI_CHAT.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_none() {
            *slot = Some(signal(false));
        }
    });
    NOTIFICATIONS.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_none() {
            *slot = Some(signal(false));
        }
    });
    MENU_VERSION.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_none() {
            *slot = Some(signal(0));
        }
    });
    SUBSCRIPTION_INTENT.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_none() {
            *slot = Some(signal(None));
        }
    });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubscriptionIntent {
    Edit(Uuid),
}

pub fn request_subscription_edit(id: Uuid) {
    SUBSCRIPTION_INTENT.with(|slot| {
        if let Some(intent) = *slot.borrow() {
            intent.set(Some(SubscriptionIntent::Edit(id)));
        }
    });
    navigate(Route::Money);
}

pub fn take_subscription_intent() -> Option<SubscriptionIntent> {
    SUBSCRIPTION_INTENT.with(|slot| {
        let intent = *slot.borrow();
        intent.and_then(|signal| signal.get().take())
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MenuPlacement {
    TopRight,
    ToolbarRight,
    ReportRight,
    At {
        top: f32,
        left: f32,
    },
    Center,
    FullScreen,
    BottomRight,
    /// Grows out of a button: `right` and `bottom` measured from the window's
    /// edges, so the panel sits just above it.
    Above {
        right: f32,
        bottom: f32,
    },
}

struct MenuState {
    placement: MenuPlacement,
    build: std::rc::Rc<dyn Fn() -> AnyElement>,
}

pub fn open_menu(placement: MenuPlacement, build: impl Fn() -> AnyElement + 'static) {
    MENU_STATE.with(|slot| {
        *slot.borrow_mut() = Some(MenuState {
            placement,
            build: std::rc::Rc::new(build),
        });
    });
    MENU_VERSION.with(|slot| {
        if let Some(version) = *slot.borrow() {
            version.set(version.get().wrapping_add(1));
        }
    });
}

/// Whether the app-wide menu host currently owns an open surface.
pub fn menu_open() -> bool {
    // Reading the version subscribes the caller: the floating bar disappears
    // as soon as a menu opens.
    let _ = MENU_VERSION.with(|slot| slot.borrow().map(|version| version.get()));
    MENU_STATE.with(|slot| slot.borrow().is_some())
}

/// The quick-actions menu grows out of the button that opened it: the row it
/// belongs to stays on screen while it is open.
pub fn menu_grows_from_fab() -> bool {
    let _ = MENU_VERSION.with(|slot| slot.borrow().map(|version| version.get()));
    MENU_STATE.with(|slot| {
        slot.borrow().as_ref().is_some_and(|menu| {
            matches!(
                menu.placement,
                MenuPlacement::Above { .. } | MenuPlacement::BottomRight
            )
        })
    })
}

pub fn close_menu() {
    MENU_STATE.with(|slot| {
        *slot.borrow_mut() = None;
    });
    MENU_VERSION.with(|slot| {
        if let Some(version) = *slot.borrow() {
            version.set(version.get().wrapping_add(1));
        }
    });
}

pub fn menu_overlay() -> AnyElement {
    when(
        move || {
            MENU_VERSION.with(|slot| {
                let _ = slot.borrow().map(|version| version.get());
            });
            MENU_STATE.with(|slot| slot.borrow().is_some())
        },
        move || {
            let (placement, build) = MENU_STATE.with(|slot| {
                slot.borrow().as_ref().map_or_else(
                    || {
                        (
                            MenuPlacement::TopRight,
                            std::rc::Rc::new(|| view().into_element())
                                as std::rc::Rc<dyn Fn() -> AnyElement>,
                        )
                    },
                    |menu| (menu.placement, menu.build.clone()),
                )
            });
            view()
                .absolute()
                .inset_0()
                .z_index(130)
                .child(view().absolute().inset_0().on_press(close_menu))
                .child(
                    view()
                        .absolute()
                        .when(placement == MenuPlacement::TopRight, |panel| {
                            panel.top(px(64.0)).right(px(24.0))
                        })
                        .when(placement == MenuPlacement::ToolbarRight, |panel| {
                            panel.top(px(232.0)).right(px(24.0))
                        })
                        .when(placement == MenuPlacement::ReportRight, |panel| {
                            panel.top(px(153.0)).right(px(24.0))
                        })
                        .when(placement == MenuPlacement::Center, |panel| {
                            panel
                                .inset_0()
                                .items_center()
                                .justify_center()
                                .bg(rgba(0x00000066))
                                .pointer_events(PointerEvents::BoxNone)
                        })
                        .when(placement == MenuPlacement::FullScreen, |panel| {
                            panel.inset_0()
                        })
                        .when(matches!(placement, MenuPlacement::At { .. }), |panel| {
                            if let MenuPlacement::At { top, left } = placement {
                                panel.top(px(top)).left(px(left))
                            } else {
                                panel
                            }
                        })
                        .when(placement == MenuPlacement::BottomRight, |panel| {
                            panel.bottom(px(140.0)).right(px(18.0))
                        })
                        .when(matches!(placement, MenuPlacement::Above { .. }), |panel| {
                            if let MenuPlacement::Above { right, bottom } = placement {
                                panel.bottom(px(bottom)).right(px(right))
                            } else {
                                panel
                            }
                        })
                        .child(build()),
                )
                .into_element()
        },
    )
    .otherwise(|| view().h(px(0.0)).into_element())
    .into_element()
}

pub fn notifications_open() -> bool {
    NOTIFICATIONS.with(|slot| slot.borrow().map_or(false, |open| open.get()))
}

pub fn close_notifications() {
    NOTIFICATIONS.with(|slot| {
        if let Some(open) = *slot.borrow() {
            open.set(false);
        }
    });
}

pub fn stored_route() -> Route {
    #[cfg(target_arch = "wasm32")]
    if let Some(hash) = crate::web_files::page_hash()
        && let Some(route) = Route::from_key(&hash)
    {
        return route;
    }
    Storage::get_item(ROUTE_KEY)
        .and_then(|value| Route::from_key(&value))
        .unwrap_or(Route::Dashboard)
}

pub fn persist_route(route: Route) {
    let _ = Storage::set_item(ROUTE_KEY, route.key());
    #[cfg(target_arch = "wasm32")]
    crate::web_files::set_page_hash(route.key());
}

thread_local! {
    /// Whether the money page is choosing items. It lives at the shell so a
    /// rebuild of the page (a save, a refresh) cannot leave the selection bar
    /// stuck with a signal nobody owns any more.
    static BULK: RefCell<Option<Signal<bool>>> = const { RefCell::new(None) };
}

/// The bulk-mode flag, made once.
pub fn bulk_signal() -> Signal<bool> {
    BULK.with(|slot| {
        if let Some(bulk) = *slot.borrow()
            && bulk.try_get().is_some()
        {
            return bulk;
        }
        let bulk = run_in_shell_with(|| signal(false));
        *slot.borrow_mut() = Some(bulk);
        bulk
    })
}

/// Turns bulk mode off, whatever state the page is in.
pub fn leave_bulk() {
    let bulk = bulk_signal();
    if let Some(value) = bulk.try_get()
        && value
    {
        let _ = bulk.try_set(false);
    }
}

/// The route signal the shell keeps, when there is one.
pub fn init_route(route: Signal<Route>) {
    ROUTE.with(|slot| {
        *slot.borrow_mut() = Some(route);
    });
    SETTINGS_FROM.with(|slot| slot.set(None));
}

/// A form to open once the current dialog has closed: its state belongs to
/// the shell, not to the dialog that asked for it.
#[derive(Clone, Copy)]
pub enum Create {
    Subscription,
    Budget,
    Transaction,
    Debt,
}

/// Ticked every time a form is asked for, so the shell's effect sees it.
pub fn create_tick() -> Signal<u64> {
    CREATE_TICK.with(|slot| {
        if let Some(tick) = *slot.borrow()
            && tick.try_get().is_some()
        {
            return tick;
        }
        let tick = signal(0);
        *slot.borrow_mut() = Some(tick);
        tick
    })
}

pub fn request_create(kind: Create) {
    PENDING_CREATE.with(|slot| slot.set(Some(kind)));
    let tick = create_tick();
    if let Some(value) = tick.try_get() {
        let _ = tick.try_set(value.wrapping_add(1));
    }
}

pub fn take_create() -> Option<Create> {
    PENDING_CREATE.with(std::cell::Cell::take)
}

/// The signal a dialog re-renders on: made once, at the app root, so it
/// outlives every shell render.
pub fn dialog_version() -> Signal<u64> {
    DIALOG_VERSION.with(|slot| {
        if let Some(version) = *slot.borrow()
            && version.try_get().is_some()
        {
            return version;
        }
        let version = signal(0);
        *slot.borrow_mut() = Some(version);
        version
    })
}

/// Remembers the shell's dialog host so a route change can close it.
pub fn init_modal_host(host: crate::components::dialog::DialogHost) {
    MODAL_HOST.with(|slot| *slot.borrow_mut() = Some(host));
}

thread_local! {
    /// Whether the floating bar is away because the page scrolled down.
    static BAR_HIDDEN: RefCell<Option<Signal<bool>>> = const { RefCell::new(None) };
    /// Where the open dialog's body is scrolled, and a tick to put it back
    /// after the panel of a select closes and the body is rebuilt.
    static DIALOG_SCROLL: std::cell::Cell<f32> = const { std::cell::Cell::new(0.0) };
    static SCROLL_TICK: RefCell<Option<Signal<u64>>> = const { RefCell::new(None) };
    /// The screen Settings was opened from: its back press returns there.
    static SETTINGS_FROM: std::cell::Cell<Option<Route>> = const { std::cell::Cell::new(None) };
    /// When the back button last asked to leave the app.
    static BACK_AT: std::cell::Cell<Option<std::time::Instant>> =
        const { std::cell::Cell::new(None) };
}

/// How long a second back press still counts as "leave the app".
const EXIT_WINDOW: std::time::Duration = std::time::Duration::from_secs(3);

/// The phone's back button: closes what is open. Only Settings keeps a way
/// back — everywhere else the first press asks to leave the app and the next
/// one leaves it.
pub fn go_back() -> bool {
    // A keyboard on screen owns the first back press: it goes away first.
    if keyboard_height().0 > 0.0 {
        dismiss_keyboard();
        return true;
    }
    if menu_open() {
        close_menu();
        return true;
    }
    if logo_modal_active() {
        close_logo_modal();
        return true;
    }
    if notifications_open() {
        close_notifications();
        return true;
    }
    if ai_chat_open() {
        close_ai_chat();
        return true;
    }
    let Some(current) = ROUTE.with(|slot| *slot.borrow()) else {
        return false;
    };
    if modal_host().active() {
        modal_host().close();
        return true;
    }
    if current.get() == Route::Settings {
        let previous = SETTINGS_FROM
            .with(|slot| slot.replace(None))
            .unwrap_or(Route::Dashboard);
        switch_to(previous);
        return true;
    }
    // Nothing left to go back to: ask once, and leave on the next press.
    let now = std::time::Instant::now();
    let armed = BACK_AT.with(|slot| {
        slot.get()
            .is_some_and(|at| now.duration_since(at) < EXIT_WINDOW)
    });
    if armed {
        BACK_AT.with(|slot| slot.set(None));
        return false;
    }
    BACK_AT.with(|slot| slot.set(Some(now)));
    crate::components::toast::info("Press back again to exit");
    true
}

pub fn navigate(route: Route) {
    if route == Route::Settings
        && let Some(current) = ROUTE.with(|slot| *slot.borrow())
        && let Some(here) = current.try_get()
        && here != Route::Settings
    {
        SETTINGS_FROM.with(|slot| slot.set(Some(here)));
    }
    switch_to(route);
}

/// Draws a screen without recording it in the history (a back press, the
/// first render). A menu or dialog left open would keep building the page it
/// came from: its signals die with the route and reading them panics.
fn switch_to(route: Route) {
    close_menu();
    MODAL_HOST.with(|slot| {
        if let Some(host) = *slot.borrow() {
            host.close();
        }
    });
    ROUTE.with(|slot| {
        if let Some(current) = *slot.borrow()
            && current.try_get() != Some(route)
        {
            let _ = current.try_set(route);
        }
    });
    // A new page starts at the top: the bar comes back with it.
    set_bar_hidden(false);
}

pub fn ai_chat_open() -> bool {
    AI_CHAT.with(|slot| slot.borrow().map_or(false, |open| open.get()))
}

pub fn open_ai_chat() {
    AI_CHAT.with(|slot| {
        if let Some(open) = *slot.borrow() {
            open.set(true);
        }
    });
}

pub fn close_ai_chat() {
    AI_CHAT.with(|slot| {
        if let Some(open) = *slot.borrow() {
            open.set(false);
        }
    });
}

/// Jump to a settings section, for a caller with no route signal in hand.
pub fn request_settings_section(section: &'static str) {
    SETTINGS_INTENT.with(|slot| {
        if let Some(intent) = *slot.borrow() {
            intent.set(Some(section.to_string()));
        }
    });
    navigate(Route::Settings);
}

pub fn settings_intent() -> Option<String> {
    SETTINGS_INTENT.with(|slot| slot.borrow().and_then(|intent| intent.get()))
}

pub fn clear_settings_intent() {
    SETTINGS_INTENT.with(|slot| {
        if let Some(intent) = *slot.borrow() {
            intent.set(None);
        }
    });
}

pub fn privacy_signal() -> Signal<bool> {
    PRIVACY.with(|slot| slot.borrow().unwrap_or_else(|| signal(false)))
}

pub fn data_revision() -> u64 {
    DATA_REVISION.with(|slot| slot.borrow().map_or(0, |version| version.get()))
}

pub fn bump_data() {
    DATA_REVISION.with(|slot| {
        if let Some(version) = *slot.borrow() {
            version.set(version.get().wrapping_add(1));
        }
    });
}

pub fn privacy_active() -> bool {
    PRIVACY.with(|slot| slot.borrow().map_or(false, |privacy| privacy.get()))
}

fn toggle_privacy() {
    PRIVACY.with(|slot| {
        if let Some(privacy) = *slot.borrow() {
            privacy.set(!privacy.get());
        }
    });
    bump_data();
}

/// Below this width the shell lays out for phones and tablets.
pub const COMPACT_BELOW: f32 = 900.0;

/// The shell's compact flag, made once: a re-render must not start it over at
/// `false`, or anything opened before the next layout (a dialog, a menu) would
/// take itself for a wide screen.
pub fn compact_signal() -> Signal<bool> {
    COMPACT.with(|slot| {
        if let Some(compact) = *slot.borrow()
            && compact.try_get().is_some()
        {
            return compact;
        }
        // Seeded from the surface, so the first render already knows: a cold
        // load into a phone must not draw the wide layout first.
        let compact = signal(window().width.0 < COMPACT_BELOW);
        *slot.borrow_mut() = Some(compact);
        compact
    })
}

/// Whether the surface is a phone or a tablet. The shell sets the flag from
/// its own layout; the ambient window size covers the first render and
/// anything opened before a layout runs. Either saying "compact" wins.
/// Whether a surface this wide can hold a `width`-wide dialog with its
/// margins: the one question that decides between a sheet and a card.
pub fn room_for(width: f32) -> bool {
    let available = {
        #[cfg(target_arch = "wasm32")]
        {
            crate::web_files::page_width().unwrap_or_else(|| window().width.0)
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            window().width.0
        }
    };
    available >= width + 96.0
}

/// The surface's own width: the browser viewport on the web, the window
/// elsewhere. Layout breakpoints read this, as a CSS media query would.
pub fn viewport_width() -> f32 {
    #[cfg(target_arch = "wasm32")]
    if let Some(width) = crate::web_files::page_width() {
        return width;
    }
    window().width.0
}

pub fn compact_active() -> bool {
    // Any of the three saying "phone" wins: the shell's layout (always there
    // after the first layout), the browser viewport and the surface itself.
    let by_layout = COMPACT.with(|slot| {
        slot.borrow()
            .and_then(|compact| compact.try_get())
            .unwrap_or(false)
    });
    if by_layout {
        return true;
    }
    #[cfg(target_arch = "wasm32")]
    if let Some(width) = crate::web_files::page_width() {
        return width < COMPACT_BELOW;
    }
    window().width.0 < COMPACT_BELOW
}

/// The width the shell last laid out at: the one thing that decides whether a
/// screen is a phone's.
pub fn set_compact(compact: bool) {
    let flag = compact_signal();
    if let Some(current) = flag.try_get()
        && current != compact
    {
        let _ = flag.try_set(compact);
    }
}

/// The page's own width, or the surface's when the host does not say.
pub fn page_width() -> Option<f32> {
    #[cfg(target_arch = "wasm32")]
    if let Some(width) = crate::web_files::page_width() {
        return Some(width);
    }
    Some(window().width.0)
}

/// The phone's search: the bar gives way to a field and a way out, hung under
/// the status bar while the page keeps its place behind.
pub fn search_overlay(compact: Signal<bool>) -> impl IntoElement {
    let open = search_open();
    let narrow = move || compact.get() || viewport_width() < COMPACT_BELOW;
    when(
        move || open.get() && narrow(),
        move || {
            view()
                .absolute()
                .top(px(0.0))
                .left(px(0.0))
                .right(px(0.0))
                .z_index(400)
                .pt_safe_area()
                .bg(move || theme().background)
                .border_b(px(1.0))
                .border_color(move || theme().border)
                .child(
                    view()
                        .w_full()
                        .h(px(57.0))
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .px(px(16.0))
                        .child(money_search_field(true))
                        .child(
                            view()
                                .cursor_pointer()
                                .accessible(true)
                                .h(px(34.0))
                                .w(px(34.0))
                                .items_center()
                                .justify_center()
                                .rounded(px(999.0))
                                .on_press(move || {
                                    let _ = open.try_set(false);
                                })
                                .child(
                                    nsh_icon::icon(crate::components::icons::Lucide::X)
                                        .size(px(18.0))
                                        .pointer_events(PointerEvents::None)
                                        .text_color(move || theme().muted_foreground),
                                ),
                        ),
                )
                .into_element()
        },
    )
    .otherwise(|| view().h(px(0.0)).into_element())
}

pub fn top_bar(route: Signal<Route>, auth: AuthSession, compact: Signal<bool>) -> AnyElement {
    let _ = compact;
    // Measured here, from the page, so the bar cannot wear a stale width.
    let narrow = viewport_width() < COMPACT_BELOW;
    let auth_for_ai = auth.clone();
    view()
        // The status bar is not ours: the row starts below it and keeps its
        // own height inside the padded box.
        .min_h(px(57.0))
        .pt_safe_area()
        .w_full()
        .flex_row()
        .items_center()
        .justify_center()
        .border_b(px(1.0))
        .border_color(move || theme().border)
        .bg(move || theme().background)
        .child(
            view()
                .h(px(57.0))
                .w_full()
                .max_w(px(1280.0))
                .flex_row()
                .items_center()
                .gap(px(4.0))
                .pl(px(24.0))
                .pr(px(24.0))
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .mr(px(18.0))
                        .cursor_pointer()
                        .on_press(move || navigate(Route::Dashboard))
                        .child(
                            nsh_icon::icon(crate::LOGO)
                                .size(px(24.0))
                                .text_color(move || theme().primary),
                        )
                        .child(
                            when(
                                move || !narrow,
                                move || {
                                    text("Recurrency")
                                        .text_size(px(16.0))
                                        .line_height(px(24.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(move || theme().foreground)
                                        .into_element()
                                },
                            )
                            .otherwise(|| view().h(px(0.0)).into_element()),
                        ),
                )
                .child(
                    when(
                        move || !narrow,
                        move || {
                            view()
                                .flex_row()
                                .items_center()
                                .gap(px(4.0))
                                .children(Route::NAV.iter().map(|item| nav_item(*item, route)))
                                .into_element()
                        },
                    )
                    .otherwise(|| view().h(px(0.0))),
                )
                // The cluster on the right: one spacer before it, and a
                // second one around the field so it sits halfway between the
                // navigation and the assistant.
                .child(view().flex_1())
                .child(
                    when(
                        move || !narrow,
                        move || money_search_field(false).into_element(),
                    )
                    .otherwise(|| view().h(px(0.0)).into_element()),
                )
                .child(
                    when(move || !narrow, || view().flex_1().into_element())
                        .otherwise(|| view().h(px(0.0)).into_element()),
                )
                .child(
                    when(
                        move || narrow,
                        move || {
                            // A bare magnifier, like the controls beside it.
                            view()
                                .cursor_pointer()
                                .accessible(true)
                                .items_center()
                                .justify_center()
                                .h(px(35.0))
                                .w(px(35.0))
                                .rounded(px(6.0))
                                .on_press(open_search)
                                .child(
                                    nsh_icon::icon(crate::components::icons::Lucide::Search)
                                        .size(px(19.0))
                                        // The button takes the press, not its icon.
                                        .pointer_events(PointerEvents::None)
                                        .text_color(move || theme().muted_foreground),
                                )
                                .into_element()
                        },
                    )
                    .otherwise(|| view().h(px(0.0)).into_element()),
                )
                .child(
                    when(
                        move || !crate::local::enabled(),
                        move || ai_action(route, auth_for_ai.clone()).into_element(),
                    )
                    .otherwise(|| view().h(px(0.0)).into_element()),
                )
                .child(privacy_action())
                .child(theme_action())
                .child(avatar(route, auth)),
        )
        .into_element()
}

/// Gap a floating menu keeps from the surface's edges.
const EDGE: f32 = 8.0;

fn theme_action() -> impl IntoElement {
    view()
        .cursor_pointer()
        .accessible(true)
        .items_center()
        .justify_center()
        .h(px(36.0))
        .w(px(36.0))
        .rounded(px(6.0))
        .on_press(move |event: &PressEvent| {
            let page = event.page_position;
            let local = event.position;
            let window = window();
            let panel = theme_picker::MENU_WIDTH;
            let anchor_left = page.x.0 - local.x.0;
            let top = page.y.0 - local.y.0 + 54.0;
            let left = (anchor_left + 36.0 - panel).max(EDGE);
            // A menu that would hang off the surface becomes the sheet: it is
            // never cut, whatever the screen it runs on.
            let fits = !crate::ui::compact_active()
                && left + panel <= window.width.0 - EDGE
                && top + theme_picker::MENU_HEIGHT <= window.height.0 - EDGE;
            if fits {
                open_menu(MenuPlacement::At { top, left }, || {
                    theme_picker::theme_menu()
                });
            } else {
                open_menu(MenuPlacement::FullScreen, || {
                    theme_picker::theme_fullscreen()
                });
            }
        })
        .child(
            nsh_icon::icon(crate::components::icons::Lucide::Paintbrush)
                .size(px(19.0))
                .text_color(move || theme().muted_foreground),
        )
}

fn ai_action(route: Signal<Route>, auth: AuthSession) -> impl IntoElement {
    button()
        .cursor_pointer()
        .cursor_pointer()
        .items_center()
        .justify_center()
        .h(px(35.0))
        .w(px(35.0))
        .rounded(px(6.0))
        .accessibility_label("Configure AI assistant")
        .on_press(move || open_ai(route, auth.clone()))
        .child(
            nsh_icon::icon(crate::components::icons::Lucide::Sparkles)
                .size(px(19.0))
                .text_color(move || theme().muted_foreground),
        )
}

/// Open the assistant when it is configured, otherwise jump to its settings.
pub fn open_ai(route: Signal<Route>, auth: AuthSession) {
    // The chat always opens, as it did before: a missing key is a card inside
    // it, not a jump to another screen.
    let _ = (route, auth);
    open_ai_chat();
}

fn privacy_action() -> impl IntoElement {
    crate::components::privacy_toggle::privacy_toggle(privacy_signal(), toggle_privacy)
}

fn avatar(_route: Signal<Route>, auth: AuthSession) -> impl IntoElement {
    let name = auth
        .user
        .name
        .clone()
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| auth.user.email.clone());
    button()
        .cursor_pointer()
        .cursor_pointer()
        .items_center()
        .justify_center()
        .h(px(36.0))
        .w(px(36.0))
        .rounded(px(999.0))
        .on_press(move || navigate(Route::Settings))
        .child(crate::components::avatar::avatar_badge(
            32.0,
            &name,
            &auth.user.email,
            auth.user.avatar,
        ))
}

fn nav_item(item: Route, route: Signal<Route>) -> impl IntoElement {
    let active = move || route.get() == item;
    button()
        .cursor_pointer()
        .cursor_pointer()
        .items_center()
        .justify_center()
        .h(px(32.0))
        .px(px(12.0))
        .rounded(px(6.0))
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .bg(move || {
            if active() {
                theme().accent
            } else {
                theme().card.opacity(0.0)
            }
        })
        .active(|s| s.bg(move || theme().muted))
        .on_press(move || navigate(item))
        .child(
            nsh_icon::icon(item.icon())
                .size(px(18.0))
                .text_color(move || {
                    if active() {
                        theme().foreground
                    } else {
                        theme().muted_foreground
                    }
                }),
        )
        .child(
            text(item.label())
                .text_size(px(14.0))
                .line_height(px(20.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || {
                    if active() {
                        theme().foreground
                    } else {
                        theme().muted_foreground
                    }
                }),
        )
}

pub fn scroll_tick() -> Signal<u64> {
    SCROLL_TICK.with(|slot| {
        if let Some(tick) = *slot.borrow()
            && tick.try_get().is_some()
        {
            return tick;
        }
        let tick = signal(0);
        *slot.borrow_mut() = Some(tick);
        tick
    })
}

pub fn save_dialog_scroll(offset: f32) {
    DIALOG_SCROLL.with(|slot| slot.set(offset));
}

pub fn dialog_scroll() -> f32 {
    DIALOG_SCROLL.with(std::cell::Cell::get)
}

pub fn reset_dialog_scroll() {
    save_dialog_scroll(0.0);
}

/// The body of a dialog was rebuilt: put it back where the user had it.
pub fn restore_dialog_scroll() {
    #[cfg(target_arch = "wasm32")]
    crate::web_files::restore_dialog_scrolls();
    let tick = scroll_tick();
    if let Some(value) = tick.try_get() {
        let _ = tick.try_set(value.wrapping_add(1));
    }
}

pub fn init_bar_hidden(hidden: Signal<bool>) {
    BAR_HIDDEN.with(|slot| *slot.borrow_mut() = Some(hidden));
}

/// How close to the top or the bottom counts as "there".
pub const BAR_EDGE: f64 = 24.0;
/// How far the page must move before the bar changes its mind.
pub const BAR_STEP: f64 = 6.0;

/// Whether the page is scrolled far enough down to tuck the bar away.
pub fn bar_hidden() -> bool {
    BAR_HIDDEN.with(|slot| {
        slot.borrow()
            .and_then(|hidden| hidden.try_get())
            .unwrap_or(false)
    })
}

pub fn set_bar_hidden(hidden: bool) {
    BAR_HIDDEN.with(|slot| {
        if let Some(flag) = *slot.borrow()
            && let Some(value) = flag.try_get()
            && value != hidden
        {
            let _ = flag.try_set(hidden);
        }
    });
}

pub fn bottom_bar_host(
    route: Signal<Route>,
    fab: Vec<crate::components::fab_menu::FabAction>,
    shortcuts: Vec<crate::components::fab_menu::FabShortcut>,
) -> AnyElement {
    let visible = move || {
        crate::ui::compact_active()
            && route.get() != Route::Settings
            && !bar_hidden()
            && !modal_host().active()
            && (!menu_open() || menu_grows_from_fab())
            && !logo_modal_active()
            && !ai_chat_open()
            && !notifications_open()
    };
    when(visible, move || {
        let fab = fab.clone();
        let shortcuts = shortcuts.clone();
        view()
            .test_id("nsh-bottom-bar")
            .absolute()
            .left(px(0.0))
            .right(px(0.0))
            .bottom(px(0.0))
            .z_index(300)
            .px(px(16.0))
            // The gesture bar owns the last strip of the screen.
            .pb_safe_area_plus(px(12.0))
            .flex_row()
            .items_center()
            .gap(px(10.0))
            .child(
                view()
                    .flex_grow(1.0)
                    .basis(px(0.0))
                    .child(bottom_bar(route)),
            )
            .child(crate::components::fab_menu::fab_button(fab, shortcuts))
            .into_element()
    })
    .otherwise(|| view().h(px(0.0)).into_element())
    .into_element()
}

/// The height of the floating row at the bottom of a phone screen.
pub const BOTTOM_ROW: f32 = 56.0;

pub fn bottom_bar(route: Signal<Route>) -> impl IntoElement {
    // A floating pill: inset from the edges and lifted off the content, so the
    // page reads as one surface instead of a bar cut out of it.
    view().w_full().child(
        view()
            .w_full()
            .h(px(BOTTOM_ROW))
            .flex_row()
            .items_center()
            .justify_around()
            .p(px(4.0))
            .rounded(px(18.0))
            .border(px(1.0))
            .border_color(move || theme().border.opacity(0.7))
            .bg(move || theme().card)
            .shadow([BoxShadow {
                offset_y: px(10.0),
                blur: px(28.0),
                color: rgba(0x00000066).into(),
                ..BoxShadow::default()
            }])
            .children(Route::NAV.iter().map(|item| {
                let item = *item;
                let active = move || route.get() == item;
                button()
                    .cursor_pointer()
                    .items_center()
                    .justify_center()
                    .flex_1()
                    .h(px(48.0))
                    .rounded(px(14.0))
                    .flex_col()
                    .gap(px(3.0))
                    .bg(move || {
                        if active() {
                            theme().primary.opacity(0.14)
                        } else {
                            theme().card.opacity(0.0)
                        }
                    })
                    .on_press(move || navigate(item))
                    .child(
                        nsh_icon::icon(item.icon())
                            .size(px(20.0))
                            .text_color(move || {
                                if active() {
                                    theme().primary
                                } else {
                                    theme().muted_foreground
                                }
                            }),
                    )
                    .child(
                        text(match item {
                            Route::Dashboard => "Home",
                            Route::Calendar => "Cal",
                            _ => item.label(),
                        })
                        .text_size(px(9.0))
                        .font_weight(if active() {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(move || {
                            if active() {
                                theme().primary
                            } else {
                                theme().muted_foreground
                            }
                        }),
                    )
            })),
    )
}

pub fn page_header(title: &'static str, subtitle: &'static str) -> impl IntoElement {
    view()
        .min_w(px(0.0))
        .flex_col()
        .gap(px(4.0))
        .child(
            text(title)
                .text_size(px(48.0))
                .line_height(px(48.0))
                .font_weight(FontWeight::BOLD)
                .text_color(move || theme().foreground),
        )
        .child(
            text(subtitle)
                .text_size(px(16.0))
                .line_height(px(24.0))
                .text_color(move || theme().muted_foreground),
        )
}

pub fn surface() -> nsh_core::element::View {
    crate::components::card::card()
}

pub fn pending_screen(title: &'static str) -> AnyElement {
    view()
        .w_full()
        .flex_col()
        .gap(px(crate::theme::PAGE_GAP))
        .child(page_header(title, "Native Shell migration in progress"))
        .child(
            surface().p(px(24.0)).child(
                text("This screen is being ported from the Dioxus interface.")
                    .text_size(px(15.0))
                    .text_color(move || theme().muted_foreground),
            ),
        )
        .into_element()
}

pub fn count_label(count: usize, singular: &str, plural: &str) -> String {
    if count == 1 {
        format!("1 {singular}")
    } else {
        format!("{count} {plural}")
    }
}

pub fn label(text_value: &'static str) -> impl IntoElement {
    text(text_value)
        .text_size(px(14.0))
        .line_height(px(20.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(move || theme().foreground)
}

pub fn row_item(child: impl IntoElement) -> impl IntoElement {
    view()
        .flex_grow(1.0)
        .basis(px(0.0))
        .min_w(px(0.0))
        .child(child)
}

pub fn field(
    label_text: &'static str,
    value: Signal<String>,
    placeholder: &'static str,
) -> impl IntoElement {
    view()
        .w_full()
        .flex_col()
        .gap(px(6.0))
        .min_w(px(0.0))
        .child(label(label_text))
        .child(crate::components::input::text_input(value, placeholder))
}

pub fn numeric_field(
    label_text: &'static str,
    value: Signal<String>,
    placeholder: &'static str,
) -> impl IntoElement {
    view()
        .w_full()
        .flex_col()
        .gap(px(6.0))
        .min_w(px(0.0))
        .child(label(label_text))
        .child(crate::components::input::numeric_input(value, placeholder))
}

pub fn required_numeric_field(
    label_text: &'static str,
    value: Signal<String>,
    placeholder: &'static str,
) -> impl IntoElement {
    crate::components::field::field(
        crate::components::field::FieldProps::new(label_text).required(),
        crate::components::input::numeric_input(value, placeholder).into_element(),
    )
}

pub fn integer_field(
    label_text: &'static str,
    value: Signal<String>,
    placeholder: &'static str,
) -> impl IntoElement {
    view()
        .w_full()
        .flex_col()
        .gap(px(6.0))
        .min_w(px(0.0))
        .child(label(label_text))
        .child(crate::components::input::integer_input(value, placeholder))
}

pub fn required_field(
    label_text: &'static str,
    value: Signal<String>,
    placeholder: &'static str,
) -> impl IntoElement {
    crate::components::field::field(
        crate::components::field::FieldProps::new(label_text).required(),
        crate::components::input::text_input(value, placeholder).into_element(),
    )
}

pub fn date_field(label_text: &'static str, value: Signal<String>) -> impl IntoElement {
    crate::components::field::field(
        crate::components::field::FieldProps::new(label_text),
        crate::components::date_picker::date_picker(value).into_element(),
    )
}

#[derive(Clone, Copy)]
pub enum EntityKind {
    Account,
    Category,
}

pub fn editable_choice_picker(
    label_text: &'static str,
    items: impl Fn() -> Vec<(Uuid, String)> + Clone + 'static,
    selected: Signal<Option<Uuid>>,
    kind: EntityKind,
    server: Signal<String>,
    token: Signal<String>,
    on_created: impl Fn() + Clone + 'static,
) -> impl IntoElement {
    let options = move || {
        items()
            .into_iter()
            .map(|(id, name)| crate::components::select_menu::SelectOption::new(id, name))
            .collect()
    };
    let create = move |name: String,
                       icon: String,
                       color: String,
                       done: std::rc::Rc<dyn Fn(Result<(), String>)>| {
        let name = name.trim().to_string();
        if name.is_empty() {
            return;
        }
        let server = server.get();
        let token = token.get();
        let selected = selected;
        let on_created = on_created.clone();
        spawn(async move {
            let result = match kind {
                EntityKind::Account => crate::api::create_account(
                    server,
                    token,
                    &name,
                    Some(icon.as_str()),
                    Some(color.as_str()),
                )
                .await
                .map(|account| account.id),
                EntityKind::Category => crate::api::create_category(
                    server,
                    token,
                    &name,
                    Some(icon.as_str()),
                    Some(color.as_str()),
                )
                .await
                .map(|category| category.id),
            };
            match result {
                Ok(id) => {
                    selected.set(Some(id));
                    on_created();
                    done(Ok(()));
                }
                Err(message) => {
                    crate::components::toast::error(message.clone());
                    done(Err(message));
                }
            }
        });
    };
    crate::components::select_menu::select_menu(
        crate::components::select_menu::SelectMenuProps::new(
            label_text,
            "Select...",
            selected,
            options,
        )
        .height(36.0)
        .create(create)
        .create_icon(match kind {
            EntityKind::Account => "wallet",
            EntityKind::Category => "tag",
        })
        .create_color(crate::components::color_picker::DEFAULT_COLOR)
        .create_title(match kind {
            EntityKind::Account => "Create new account",
            EntityKind::Category => "Create new category",
        })
        .search_placeholder(match kind {
            EntityKind::Account => "Search or create account...",
            EntityKind::Category => "Search or create category...",
        }),
    )
}
/// One button of a dialog footer.
pub struct DialogAction {
    label: String,
    variant: crate::components::button::ButtonVariant,
    on_press: std::rc::Rc<dyn Fn()>,
}

impl DialogAction {
    pub fn new(label: impl Into<String>, primary: bool, on_press: impl Fn() + 'static) -> Self {
        Self {
            label: label.into(),
            variant: if primary {
                crate::components::button::ButtonVariant::Primary
            } else {
                crate::components::button::ButtonVariant::Outline
            },
            on_press: std::rc::Rc::new(on_press),
        }
    }

    /// A button that destroys something: it wears the destructive colour.
    pub fn destructive(label: impl Into<String>, on_press: impl Fn() + 'static) -> Self {
        Self {
            label: label.into(),
            variant: crate::components::button::ButtonVariant::Destructive,
            on_press: std::rc::Rc::new(on_press),
        }
    }

    fn build(&self) -> AnyElement {
        let props = crate::components::button::ButtonProps::new(self.label.clone())
            .variant(self.variant)
            .size(crate::components::button::ButtonSize::Sm);
        let props = if compact_active() {
            props.full_width()
        } else {
            props
        };
        let on_press = self.on_press.clone();
        crate::components::button::button(props.on_press(move || on_press())).into_element()
    }
}

/// A dialog's footer for buttons that carry their own reactive label: on a
/// phone the action goes on top and both take the width, on a wide screen
/// they sit at the end of the row.
pub fn footer_layout(secondary: AnyElement, primary: AnyElement) -> AnyElement {
    let footer = view().w_full().gap(px(8.0));
    if compact_active() {
        footer
            .flex_col()
            .child(primary)
            .child(secondary)
            .into_element()
    } else {
        footer
            .flex_row()
            .justify_end()
            .child(secondary)
            .child(primary)
            .into_element()
    }
}

/// The footer every dialog shares: `primary` is the action that confirms
/// (Save, Delete, Pay), `secondary` backs out of it. On a phone they stack,
/// the action on top and both across the dialog; on a wide screen they sit
/// side by side at the end of the row.
pub fn dialog_actions(primary: DialogAction, secondary: DialogAction) -> AnyElement {
    let footer = view().w_full().gap(px(8.0));
    if compact_active() {
        footer
            .flex_col()
            .child(primary.build())
            .child(secondary.build())
            .into_element()
    } else {
        footer
            .flex_row()
            .justify_end()
            .child(secondary.build())
            .child(primary.build())
            .into_element()
    }
}

/// A dialog's footer: on a phone the buttons stack, the primary one on top
/// and both across the dialog; on a wide screen they sit side by side at the
/// end of the row.
pub fn dialog_footer(secondary: AnyElement, primary: AnyElement) -> AnyElement {
    let footer = view().w_full().gap(px(8.0));
    if compact_active() {
        // The primary action sits on top, right where the thumb lands.
        footer
            .flex_col()
            .child(primary)
            .child(secondary)
            .into_element()
    } else {
        footer
            .flex_row()
            .justify_end()
            .child(secondary)
            .child(primary)
            .into_element()
    }
}

pub fn action_button(
    label: impl Into<String>,
    destructive: bool,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    crate::components::button::button(
        crate::components::button::ButtonProps::new(label.into())
            .variant(if destructive {
                crate::components::button::ButtonVariant::Destructive
            } else {
                crate::components::button::ButtonVariant::Outline
            })
            .size(crate::components::button::ButtonSize::Xs)
            .radius(crate::components::button::ButtonRadius::Sm)
            .on_press(on_press),
    )
}

pub use crate::components::dialog::DialogHost as ModalHost;

pub fn modal_overlay(modal: ModalHost) -> AnyElement {
    crate::components::dialog::dialog_overlay(modal)
}

pub fn row_icon_button_labeled(
    icon: impl IntoReactive<nsh_core::element::ImageSrc>,
    label: &'static str,
    destructive: bool,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    button()
        .cursor_pointer()
        .items_center()
        .justify_center()
        .accessibility_label(label)
        .h(px(36.0))
        .w(px(36.0))
        .rounded(px(6.0))
        .on_press(on_press)
        .child(nsh_icon::icon(icon).size(px(16.0)).text_color(move || {
            if destructive {
                theme().destructive
            } else {
                // Bright, as the frontend's icon buttons.
                theme().foreground.opacity(0.72)
            }
        }))
}

pub fn mini_icon_button_labeled(
    icon: impl IntoReactive<nsh_core::element::ImageSrc>,
    label: &'static str,
    destructive: bool,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    button()
        .cursor_pointer()
        .items_center()
        .justify_center()
        .accessibility_label(label)
        .h(px(32.0))
        .w(px(32.0))
        .rounded(px(8.0))
        .on_press(on_press)
        .child(nsh_icon::icon(icon).size(px(14.0)).text_color(move || {
            if destructive {
                theme().destructive
            } else {
                // Bright, as the frontend's icon buttons.
                theme().foreground.opacity(0.72)
            }
        }))
}

pub fn mini_icon_button(
    icon: impl IntoReactive<nsh_core::element::ImageSrc>,
    destructive: bool,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    button()
        .cursor_pointer()
        .cursor_pointer()
        .items_center()
        .justify_center()
        .h(px(32.0))
        .w(px(32.0))
        .rounded(px(8.0))
        .on_press(on_press)
        .child(nsh_icon::icon(icon).size(px(14.0)).text_color(move || {
            if destructive {
                theme().destructive
            } else {
                // Bright, as the frontend's icon buttons.
                theme().foreground.opacity(0.72)
            }
        }))
}
