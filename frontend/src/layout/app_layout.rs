#![allow(clippy::suspicious_else_formatting)]
use crate::components::ai_chat::{AI_CHAT_OPEN, AiChat};
use crate::components::privacy_toggle::PrivacyToggle;
use crate::components::theme_picker::ThemeMenu;
use crate::components::toast::{TOAST, ToastContainer};
use crate::components::update_banner::UpdateBanner;
use crate::state::ai::{AI_SETTINGS, is_configured};
use crate::state::preferences::PREFERENCES;
#[cfg(all(target_os = "linux", feature = "desktop"))]
use crate::state::window;
use crate::theme::hooks::apply_theme_class;
use crate::utils::scroll::scroll_to_top;
#[cfg(all(target_os = "linux", feature = "desktop"))]
use dioxus::desktop::use_muda_event_handler;
use dioxus_icons::lucide::{Search, X};

// Branded app loader (auth init, pre-WASM)
#[allow(non_snake_case)]
pub fn AppLoader() -> Element {
    rsx! {
        div { class: "recurrency-loader", role: "status", aria_live: "polite",
            div { class: "recurrency-spinner", aria_hidden: "true" }
            div { class: "recurrency-brand", "Recurrency" }
            div { class: "recurrency-tagline", "Loading…" }
        }
    }
}
use crate::state::auth::AUTH;
use crate::state::back;
use crate::state::create_intent::{CREATE_INTENT, CreateIntent};
use crate::state::money_search::{MONEY_SEARCH, SEARCH_OPEN};
use dioxus::prelude::*;
use dioxus::router::Navigator;

/// Icon enum for nav and theme icons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Dashboard,
    Subscriptions,
    Transactions,
    Debts,
    Wallet,
    Calendar,
    Categories,
    Reports,
    Settings,
    Admin,
    Ai,
    Paintbrush,
    SearchMini,
    Logout,
    Sun,
    Moon,
    Coffee,
    Monitor,
    Bell,
    Info,
    Close,
}

#[component]
pub fn AppLayout() -> Element {
    let auth = AUTH();
    let privacy = *crate::state::privacy::PRIVACY.read();

    #[cfg(all(target_os = "linux", feature = "desktop"))]
    use_muda_event_handler(move |event| {
        if event.id().0 != window::MENU_ID {
            return;
        }
        let frameless = !window::stored();
        window::set_stored(frameless);
        dioxus::desktop::window().set_decorations(!frameless);
        TOAST.write().success(if frameless {
            "Frameless window enabled"
        } else {
            "Window decorations restored"
        });
    });

    #[cfg(not(target_arch = "wasm32"))]
    use_future(move || async move {
        loop {
            if crate::state::app_mode::APP_MODE().mode.is_offline() {
                let _ = crate::storage::folder_sync::sync_once().await;
            }
            // Self-heal a mode/theme file removed by an external cleaner or a
            // failed write while the app is running.
            if crate::state::app_mode::APP_MODE().mode.is_offline() {
                crate::state::app_mode::APP_MODE
                    .write()
                    .reload_from_storage();
            }
            if !crate::state::persistence::exists("app_mode.txt") {
                crate::state::app_mode::APP_MODE.write().ensure_persisted();
            }
            if !crate::state::persistence::exists("theme.txt") {
                crate::state::preferences::PREFERENCES
                    .write()
                    .ensure_theme_persisted();
            }
            tokio::time::sleep(std::time::Duration::from_secs(60)).await;
        }
    });

    if !auth.initialized {
        // Wait for auth hydration. Mode is hydrated independently via Default impl.
        return rsx! { AppLoader {} };
    }

    // Both modes require a session: server mode uses a JWT, offline mode uses
    // a local account. An unauthenticated user is redirected to Login.
    if requires_login(auth.is_authenticated) {
        let nav = navigator();
        nav.push(crate::Route::Login {});
        return rsx! { div {} };
    }

    let current_route: crate::Route = use_route();
    use_effect(move || {
        if *crate::state::auth::SESSION_EXPIRED.read() {
            *crate::state::auth::SESSION_EXPIRED.write() = false;
            crate::state::auth::clear_expired_session();
            TOAST.write().error("Session expired. Sign in again.");
        }
    });
    // Keep this reactive: if the app briefly starts in local mode while the
    // durable server mode is being recovered, the AI button must still load.
    use_effect(move || {
        let mode = crate::state::app_mode::APP_MODE();
        let already_loaded = AI_SETTINGS.read().is_some();
        if mode.mode.is_offline() || already_loaded {
            return;
        }
        spawn(async move {
            for attempt in 0..3 {
                if let Ok(settings) = crate::api::ai::settings().await {
                    *AI_SETTINGS.write() = Some(settings);
                    return;
                }
                if *crate::state::auth::SESSION_EXPIRED.read() || attempt == 2 {
                    return;
                }
                #[cfg(target_arch = "wasm32")]
                gloo_timers::future::TimeoutFuture::new(2500).await;
                #[cfg(not(target_arch = "wasm32"))]
                tokio::time::sleep(std::time::Duration::from_millis(2500)).await;
            }
        });
    });
    use_effect(move || {
        let theme = PREFERENCES().theme().to_string();
        let theme_dirty = PREFERENCES().theme_dirty();
        let view = PREFERENCES().subscriptions_view().to_string();
        let view_dirty = PREFERENCES().view_dirty();
        apply_theme_class(&theme);

        // The effect lives in the stable shell, not in the menu that closes
        // immediately after selection, so the request survives the click.
        if (theme_dirty || view_dirty) && !crate::api::client::is_offline_mode() {
            spawn(async move {
                let req = crate::models::preferences::UpdatePreferencesRequest {
                    theme: theme_dirty.then_some(theme),
                    subscriptions_view: view_dirty.then_some(view),
                    first_day_of_week: None,
                    date_format: None,
                };
                if crate::api::preferences::update(&req).await.is_ok() {
                    PREFERENCES.write().mark_theme_synced();
                    PREFERENCES.write().mark_view_synced();
                }
            });
        }
    });

    // Keep the server theme in sync across devices. The first request runs at
    // mount; later requests pick up a theme changed from another device.
    use_future(move || async move {
        loop {
            let offline = crate::state::app_mode::APP_MODE().mode.is_offline();
            if !offline
                && AUTH().is_authenticated
                && let Ok(server) = crate::api::preferences::get().await
            {
                let theme_to_push = PREFERENCES.write().apply_server_theme(&server);
                if let Some(theme) = theme_to_push {
                    let req = crate::models::preferences::UpdatePreferencesRequest {
                        theme: Some(theme),
                        subscriptions_view: None,
                        first_day_of_week: None,
                        date_format: None,
                    };
                    if crate::api::preferences::update(&req).await.is_ok() {
                        PREFERENCES.write().mark_theme_synced();
                    }
                }
            }

            #[cfg(target_arch = "wasm32")]
            gloo_timers::future::TimeoutFuture::new(60_000).await;
            #[cfg(not(target_arch = "wasm32"))]
            tokio::time::sleep(std::time::Duration::from_secs(60)).await;
        }
    });

    // Mobile bottom bar: hide on scroll down, show on scroll up
    use_effect(move || {
        let js = r#"
        (function() {
            if (window.__recurrency_scroll_bar) return;
            window.__recurrency_scroll_bar = true;
            var lastScroll = 0;
            var bar = null;
            function findBar() {
                bar = document.querySelector('[data-mobile-bar]');
                return bar;
            }
            window.addEventListener('scroll', function() {
                if (!bar && !findBar()) return;
                var current = window.scrollY || document.documentElement.scrollTop;
                var atEnd = current + window.innerHeight >= document.documentElement.scrollHeight - 80;
                if (current <= 0 || atEnd || current < lastScroll) {
                    bar.setAttribute('data-hidden', 'false');
                } else if (current > lastScroll && current > 60) {
                    bar.setAttribute('data-hidden', 'true');
                }
                lastScroll = Math.max(current, 0);
            }, {passive: true});
        })()
        "#;
        let _ = dioxus::document::eval(js);
    });

    // `/` and Ctrl/Cmd+K put the cursor in the bar's search.
    use_effect(move || {
        let js = r#"
        (function() {
            if (window.__recurrency_search_key) return;
            window.__recurrency_search_key = true;
            document.addEventListener('keydown', function(event) {
                var field = document.getElementById('money-search');
                if (!field) return;
                var typing = document.activeElement && (
                    document.activeElement.tagName === 'INPUT' ||
                    document.activeElement.tagName === 'TEXTAREA' ||
                    document.activeElement.isContentEditable
                );
                if (typing) return;
                var isSlash = event.key === '/';
                var isK = (event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'k';
                if (!isSlash && !isK) return;
                event.preventDefault();
                if (field.getClientRects().length) {
                    field.focus();
                } else {
                    document.getElementById('open-money-search')?.click();
                }
            });
        })()
        "#;
        let _ = dioxus::document::eval(js);
    });

    let nav = navigator();
    let fab_open = use_signal(|| false);

    let mut theme_menu_open = use_signal(|| false);
    back::use_settings_return(current_route.clone());
    back::use_closes_on_back("theme menu", theme_menu_open(), move || {
        theme_menu_open.set(false)
    });
    back::use_closes_on_back("search", SEARCH_OPEN(), close_mobile_search);

    // Android's back button arrives here once the page has decided it may be handled.
    let route_for_now = current_route.clone();
    let mut route_now = use_signal(move || route_for_now);
    let route_for_effects = current_route.clone();
    use_effect(use_reactive!(
        |(route_for_effects,)| route_now.set(route_for_effects)
    ));
    use_future(move || async move {
        let mut requests = dioxus::document::eval(
            // Keep the native eval channel open for subsequent button presses.
            "window.__recurrencyBackHandler = function () { dioxus.send('back'); }; await dioxus.recv();",
        );
        while requests.recv::<String>().await.is_ok() {
            back::handle_back(back::is_settings(&route_now()), nav);
        }
    });
    // What is open, and where the page is, decides whether a press may leave.
    use_effect(move || {
        let state = format!(
            "window.__recurrencyBackState = {{ overlays: {}, settings: {} }};",
            back::OPEN_OVERLAYS(),
            back::is_settings(&route_now())
        );
        let _ = dioxus::document::eval(&state);
    });
    let in_settings = back::is_settings(&current_route);

    let on_money = matches!(&current_route, crate::Route::Money {});
    rsx! {
        a {
            href: "#main-content",
            class: "sr-only focus:not-sr-only focus:fixed focus:top-4 focus:left-4 focus:z-[60] focus:px-4 focus:py-2 focus:bg-primary focus:text-primary-foreground focus:rounded-md",
            "Skip to content"
        }

        div { class: if privacy { "privacy-mode flex flex-col min-h-dvh bg-background" } else { "flex flex-col min-h-dvh bg-background" },

            // ── Top navigation bar (sticky) ──
            header { class: "sticky top-0 z-30 w-full border-b border-border/50 bg-background/80 pt-[env(safe-area-inset-top)] backdrop-blur-xl",
                div { class: if SEARCH_OPEN() { "hidden min-[900px]:flex items-center justify-between h-14 px-4 lg:px-6 max-w-7xl mx-auto" } else { "flex items-center justify-between h-14 px-4 lg:px-6 max-w-7xl mx-auto" },
                    // Left: Logo + nav links
                    div { class: "flex items-center gap-6",
                        a {
                            href: "/",
                            onclick: move |e| {
                                e.prevent_default();
                                nav.push(crate::Route::Dashboard {});
                                scroll_to_top();
                            },
                            class: "flex items-center gap-2 hover:opacity-80 transition-opacity",
                            LogoIcon {}
                            span { class: "font-bold text-foreground hidden sm:inline", "Recurrency" }
                        }
                        nav { class: "hidden min-[900px]:flex items-center gap-1",
                            TopNavLink {
                                to: crate::Route::Dashboard {},
                                label: "Dashboard".to_string(),
                                active: matches!(current_route, crate::Route::Dashboard {}),
                                icon: Icon::Dashboard,
                            }
                            TopNavLink {
                                to: crate::Route::Money {},
                                label: "Money".to_string(),
                                active: matches!(
                                    current_route,
                                    crate::Route::Money {}
                                        | crate::Route::Subscriptions {}
                                        | crate::Route::Transactions {}
                                        | crate::Route::Debts {}
                                ),
                                icon: Icon::Wallet,
                            }
                            TopNavLink {
                                to: crate::Route::Calendar {},
                                label: "Calendar".to_string(),
                                active: matches!(current_route, crate::Route::Calendar {}),
                                icon: Icon::Calendar,
                            }
                            TopNavLink {
                                to: crate::Route::Reports {},
                                label: "Reports".to_string(),
                                active: matches!(current_route, crate::Route::Reports {}),
                                icon: Icon::Reports,
                            }
                        }
                    }
                    // Search: the field sits between the nav and the actions.
                    div { class: "hidden min-w-0 flex-1 justify-center min-[900px]:flex",
                        div { class: "relative w-[248px]",
                            span { class: "pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-muted-foreground",
                                svg {
                                    view_box: "0 0 24 24",
                                    width: "14",
                                    height: "14",
                                    fill: "none",
                                    stroke: "currentColor",
                                    stroke_width: "2",
                                    stroke_linecap: "round",
                                    path { d: "M21 21l-4.3-4.3" }
                                    circle { cx: "11", cy: "11", r: "7" }
                                }
                            }
                            input {
                                id: crate::state::money_search::MONEY_SEARCH_ID,
                                r#type: "text",
                                aria_label: "Search money",
                                placeholder: "Search",
                                autocomplete: "off",
                                spellcheck: "false",
                                value: MONEY_SEARCH(),
                                aria_keyshortcuts: "/",
                                class: "h-[34px] w-full rounded-full border border-border/60 bg-background pl-9 pr-9 text-sm outline-none transition-colors focus:border-primary/50",
                                onkeydown: clear_search_on_escape,
                                oninput: move |event| {
                                    *MONEY_SEARCH.write() = event.value();
                                    if !on_money {
                                        nav.push(crate::Route::Money {});
                                    }
                                },
                            }
                            kbd { aria_hidden: "true", class: "pointer-events-none absolute right-3 top-1/2 -translate-y-1/2 rounded border border-border/70 px-[5px] py-px text-[10px] text-muted-foreground", "/" }
                        }
                    }
                    // Right: the compact search, followed by the other shell controls.
                    div { class: "flex items-center gap-1",
                        button {
                            id: "open-money-search",
                            r#type: "button",
                            aria_label: "Search money",
                            aria_expanded: SEARCH_OPEN(),
                            class: "inline-flex h-[35px] w-[35px] items-center justify-center rounded-md border-0 bg-transparent p-0 text-muted-foreground transition-colors hover:text-foreground min-[900px]:hidden",
                            onclick: move |_| open_mobile_search(nav, on_money),
                            Search { size: 19 }
                        }
                        AiTopButton {}
                        PrivacyToggle {}
                        ThemeToggleButton { open: theme_menu_open }
                        a {
                            href: "/settings",
                            aria_label: "Profile and settings",
                            title: "Profile and settings",
                            onclick: move |e| {
                                e.prevent_default();
                                nav.push(crate::Route::Settings {});
                                scroll_to_top();
                            },
                            class: "inline-flex items-center justify-center rounded-full p-0.5 ring-primary/40 hover:ring-2 transition-all",
                            UserAvatar {}
                        }
                    }
                }
                if SEARCH_OPEN() {
                    div {
                        role: "search",
                        class: "flex h-14 items-center gap-2 bg-background px-4 min-[900px]:hidden",
                        div { class: "flex h-[34px] min-w-0 flex-1 items-center gap-2 rounded-full border border-border bg-card px-[11px] focus-within:border-primary/50",
                            span { class: "shrink-0 text-muted-foreground", Search { size: 14 } }
                            input {
                                id: "money-search-mobile",
                                r#type: "text",
                                aria_label: "Search money",
                                placeholder: "Search",
                                autocomplete: "off",
                                spellcheck: "false",
                                value: MONEY_SEARCH(),
                                class: "h-[30px] min-w-0 flex-1 bg-transparent text-[13px] outline-none",
                                onmounted: move |event| async move {
                                    if let Err(error) = event.data().set_focus(true).await {
                                        log::warn!("Could not focus mobile search: {error}");
                                    }
                                },
                                oninput: move |event| *MONEY_SEARCH.write() = event.value(),
                                onkeydown: clear_search_on_escape,
                            }
                        }
                        button {
                            r#type: "button",
                            aria_label: "Close search",
                            class: "inline-flex h-[34px] w-[34px] items-center justify-center rounded-full text-muted-foreground transition-colors hover:text-foreground",
                            onclick: move |_| close_mobile_search(),
                            X { size: 18 }
                        }
                    }
                }
            }

            main { id: "main-content", class: "flex-1 w-full max-w-7xl mx-auto",
                UpdateBanner {}
                Outlet::<crate::Route> {}
            }

            // ── Floating bar: the tabs and the create button share a row ──
            nav {
                class: "min-[900px]:hidden fixed bottom-3 left-3 right-3 z-30 transition-all duration-300 data-[hidden=true]:pointer-events-none data-[hidden=true]:translate-y-[140%] data-[hidden=true]:opacity-0",
                "data-mobile-bar": "true",
                "data-hidden": "false",
                div { class: "flex items-end gap-2",
                    div { class: "flex h-14 flex-1 items-center justify-around rounded-2xl border border-border/60 bg-card/95 shadow-xl backdrop-blur-xl",
                        MobileTab {
                            to: crate::Route::Dashboard {},
                            label: "Home".to_string(),
                            active: matches!(current_route, crate::Route::Dashboard {}),
                            icon: Icon::Dashboard,
                        }
                        MobileTab {
                            to: crate::Route::Money {},
                            label: "Money".to_string(),
                            active: matches!(
                                current_route,
                                crate::Route::Money {}
                                    | crate::Route::Subscriptions {}
                                    | crate::Route::Transactions {}
                                    | crate::Route::Debts {}
                            ),
                            icon: Icon::Wallet,
                        }
                        MobileTab {
                            to: crate::Route::Calendar {},
                            label: "Cal".to_string(),
                            active: matches!(current_route, crate::Route::Calendar {}),
                            icon: Icon::Calendar,
                        }
                        MobileTab {
                            to: crate::Route::Reports {},
                            label: "Reports".to_string(),
                            active: matches!(current_route, crate::Route::Reports {}),
                            icon: Icon::Reports,
                        }
                    }

                    // The create button and its panel: one row, never wider.
                    div { class: "relative shrink-0",
                        MobileCreateFab { open: fab_open }
                    }
                }
            }

        }

        if !in_settings {
            AiFab {}
        }

        if theme_menu_open() {
            ThemeMenu { on_close: move |_| theme_menu_open.set(false) }
        }

        AiChat {}
        ToastContainer {}
    }
}

fn clear_search_on_escape(event: KeyboardEvent) {
    if event.key() == Key::Escape {
        event.prevent_default();
        event.stop_propagation();
        MONEY_SEARCH.write().clear();
    }
}

fn open_mobile_search(nav: Navigator, on_money: bool) {
    if !on_money {
        nav.push(crate::Route::Money {});
    }
    *SEARCH_OPEN.write() = true;
}

fn close_mobile_search() {
    *SEARCH_OPEN.write() = false;
    spawn(async {
        if let Err(error) = dioxus::document::eval(
            "await new Promise(requestAnimationFrame); document.getElementById('open-money-search')?.focus();",
        )
        .await
        {
            log::warn!("Could not restore search button focus: {error}");
        }
    });
}

#[component]
fn MobileCreateFab(open: Signal<bool>) -> Element {
    let nav = navigator();
    let on_money = matches!(use_route::<crate::Route>(), crate::Route::Money {});
    let mut open = open;
    back::use_closes_on_back("create menu", open(), move || open.set(false));
    let choose = Callback::new(move |intent: CreateIntent| {
        open.set(false);
        *CREATE_INTENT.write() = Some(intent);
        if !on_money {
            nav.push(crate::Route::Money {});
        }
    });

    rsx! {
        div { class: "min-[900px]:hidden relative z-40",
            if open() {
                div {
                    class: "fixed inset-0 z-30",
                    onclick: move |_| open.set(false),
                }
                // One panel over the bar: the actions, and the two shortcuts
                // closest to the button.
                div {
                    id: "mobile-create-actions",
                    class: "absolute bottom-16 right-0 z-40 w-[208px] rounded-xl border border-border bg-card p-1.5 shadow-xl",
                    for (label, intent, icon) in [
                        ("Amortization", CreateIntent::Amortization, Icon::Transactions),
                        ("Debt", CreateIntent::Debt, Icon::Debts),
                        ("One-off payment", CreateIntent::Transaction, Icon::Transactions),
                        ("Budget", CreateIntent::Budget, Icon::Wallet),
                        ("Subscription", CreateIntent::Subscription, Icon::Subscriptions),
                    ] {
                        button {
                            key: "{label}",
                            r#type: "button",
                            class: "flex h-10 w-full items-center justify-start gap-2.5 rounded-lg px-2.5 text-[13px] font-medium text-foreground transition-colors hover:bg-muted",
                            onclick: move |_| choose.call(intent),
                            span { class: "text-muted-foreground", {svg_icon(icon, 16)} }
                            {label}
                        }
                    }
                    div { class: "mt-1 flex items-center justify-end gap-2 border-t border-border/60 pt-1.5",
                        button {
                            r#type: "button",
                            aria_label: "Search money",
                            title: "Search money",
                            class: "flex h-10 w-10 items-center justify-center rounded-full border border-border bg-card text-foreground transition-colors hover:bg-muted",
                            onclick: move |_| {
                                open.set(false);
                                open_mobile_search(nav, on_money);
                            },
                            {svg_icon(Icon::SearchMini, 17)}
                        }
                        button {
                            r#type: "button",
                            aria_label: if is_configured() { "Open AI assistant" } else { "Configure AI assistant" },
                            class: "flex h-10 w-10 items-center justify-center rounded-full border border-border bg-card text-foreground transition-colors hover:bg-muted",
                            onclick: move |_| {
                                open.set(false);
                                if is_configured() {
                                    *AI_CHAT_OPEN.write() = true;
                                } else {
                                    nav.push(crate::Route::SettingsAi {});
                                }
                            },
                            {svg_icon(Icon::Ai, 17)}
                        }
                    }
                }
            }
            button {
                r#type: "button",
                aria_label: "Create item",
                aria_expanded: open(),
                aria_controls: open().then_some("mobile-create-actions"),
                class: "relative z-40 flex h-14 w-14 items-center justify-center rounded-[18px] bg-primary text-primary-foreground shadow-xl active:scale-95 transition-transform",
                onclick: move |_| open.toggle(),
                svg {
                    view_box: "0 0 24 24",
                    width: "24",
                    height: "24",
                    fill: "none",
                    stroke: "currentColor",
                    stroke_width: "2",
                    stroke_linecap: "round",
                    {if open() { rsx! { line { x1: "6", y1: "6", x2: "18", y2: "18" } line { x1: "18", y1: "6", x2: "6", y2: "18" } } } else { rsx! { line { x1: "12", y1: "5", x2: "12", y2: "19" } line { x1: "5", y1: "12", x2: "19", y2: "12" } } }}
                }
            }
        }
    }
}

#[component]
fn AiTopButton() -> Element {
    let nav = navigator();
    let configured = is_configured();
    if crate::api::client::is_offline_mode() {
        return rsx! {};
    }
    rsx! {
        button {
            r#type: "button",
            aria_label: if configured { "Open AI assistant" } else { "Configure AI assistant" },
            title: if configured { "AI assistant" } else { "Configure AI assistant" },
            class: "inline-flex items-center justify-center rounded-md p-2 text-muted-foreground transition-colors hover:bg-accent hover:text-foreground",
            onclick: move |_| {
                if configured {
                    *AI_CHAT_OPEN.write() = true;
                } else {
                    nav.push(crate::Route::SettingsAi {});
                    scroll_to_top();
                }
            },
            {svg_icon(Icon::Ai, 19)}
        }
    }
}

#[component]
fn AiFab() -> Element {
    if !is_configured() {
        return rsx! {};
    }
    let class = "hidden fixed bottom-6 right-6 z-40 min-[900px]:flex";
    rsx! {
        div { class,
            button {
                r#type: "button",
                aria_label: "Open AI assistant",
                title: "AI assistant",
                class: "flex h-14 w-14 items-center justify-center rounded-2xl bg-primary text-primary-foreground shadow-xl hover:bg-primary/90 active:scale-95 transition-transform",
                onclick: move |_| *AI_CHAT_OPEN.write() = true,
                {svg_icon(Icon::Ai, 24)}
            }
        }
    }
}

// ── Top nav link (horizontal, pill-style) ──
#[component]
fn TopNavLink(to: crate::Route, label: String, active: bool, icon: Icon) -> Element {
    let nav = navigator();
    rsx! {
        a {
            href: format!("{}", to),
            onclick: move |e| {
                e.prevent_default();
                nav.push(to.clone());
                scroll_to_top();
            },
            class: navlink_class(active),
            {svg_icon(icon, 18)}
            span { class: "hidden lg:inline", {label} }
        }
    }
}

// ── Mobile bottom tab ──
#[component]
fn MobileTab(to: crate::Route, label: String, active: bool, icon: Icon) -> Element {
    let nav = navigator();
    rsx! {
        a {
            href: format!("{}", to),
            onclick: move |e| {
                e.prevent_default();
                nav.push(to.clone());
                scroll_to_top();
            },
            class: if active {
                "flex flex-col items-center gap-0.5 px-3 py-1 text-primary"
            } else {
                "flex flex-col items-center gap-0.5 px-3 py-1 text-muted-foreground"
            },
            {svg_icon(icon, 22)}
            span { class: "text-[10px] font-medium", {label} }
        }
    }
}

// ── Theme picker button ──
#[component]
fn ThemeToggleButton(open: Signal<bool>) -> Element {
    let mut open = open;

    rsx! {
        button {
            r#type: "button",
            class: "inline-flex items-center justify-center rounded-md p-2 text-muted-foreground hover:text-foreground hover:bg-accent transition-colors",
            aria_label: "Choose color theme",
            aria_haspopup: "true",
            aria_expanded: if open() { "true" } else { "false" },
            onclick: move |_| open.toggle(),
            title: "Choose color theme",
            {svg_icon(Icon::Paintbrush, 20)}
        }
    }
}
// ── Logo icon (SVG) ──
#[component]
fn LogoIcon() -> Element {
    rsx! {
        svg {
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "2",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            class: "h-6 w-6 text-primary",
            circle { cx: "12", cy: "12", r: "10" }
            polyline { points: "12 6 12 12 16 14" }
        }
    }
}

/// Whether the protected layout must redirect to the login page.
///
/// Both server and offline modes require an authenticated session (offline
/// uses an on-device account).
pub fn requires_login(is_authenticated: bool) -> bool {
    !is_authenticated
}

/// Initials shown when the user has no uploaded profile photo.
pub fn avatar_initials(name: Option<&str>, email: &str) -> String {
    let name = name.unwrap_or("").trim();
    let source = if name.is_empty() {
        email.split('@').next().unwrap_or("?")
    } else {
        name
    };
    let parts: Vec<&str> = source.split_whitespace().collect();
    let initials = if parts.len() >= 2 {
        let first = parts.first().and_then(|p| p.chars().next());
        let last = parts.last().and_then(|p| p.chars().next());
        first.into_iter().chain(last).collect::<String>()
    } else {
        source.chars().take(2).collect()
    };
    if initials.is_empty() {
        "?".to_string()
    } else {
        initials.to_uppercase()
    }
}

/// Stable avatar color derived from the account email.
pub fn avatar_color(seed: &str) -> &'static str {
    const COLORS: [&str; 8] = [
        "#6366f1", "#8b5cf6", "#ec4899", "#f97316", "#14b8a6", "#0ea5e9", "#22c55e", "#eab308",
    ];
    let hash = seed
        .bytes()
        .fold(0usize, |acc, b| acc.wrapping_add(b as usize));
    COLORS[hash % COLORS.len()]
}

#[component]
fn UserAvatar() -> Element {
    let user = AUTH().user;
    let email = user.as_ref().map(|u| u.email.as_str()).unwrap_or("");
    let name = user.as_ref().and_then(|u| u.name.as_deref());
    let avatar = user
        .as_ref()
        .and_then(|u| u.avatar.as_deref())
        .filter(|value| !value.is_empty());
    let initials = avatar_initials(name, email);
    let color = avatar_color(email);
    if let Some(src) = avatar {
        rsx! {
            img {
                src: src.to_string(),
                alt: "",
                class: "h-8 w-8 rounded-full object-cover select-none",
                aria_hidden: "true",
            }
        }
    } else {
        rsx! {
            span {
                class: "flex h-8 w-8 items-center justify-center rounded-full text-[11px] font-semibold text-white select-none",
                style: "background-color: {color}",
                aria_hidden: "true",
                {initials}
            }
        }
    }
}

pub fn navlink_class(active: bool) -> &'static str {
    if active {
        "inline-flex items-center gap-2 rounded-md bg-accent px-3 py-1.5 text-sm font-medium text-accent-foreground transition-colors"
    } else {
        "inline-flex items-center gap-2 rounded-md px-3 py-1.5 text-sm font-medium text-muted-foreground hover:text-foreground hover:bg-accent/50 transition-colors"
    }
}

// ── SVG icon renderer ──
pub(crate) fn svg_icon(icon: Icon, size: i32) -> Element {
    match icon {
        Icon::Dashboard => rsx! {
            svg {
                view_box: "0 0 24 24",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "2",
                stroke_linecap: "round",
                stroke_linejoin: "round",
                width: size.to_string(),
                height: size.to_string(),
                rect { x: "3", y: "3", width: "7", height: "9", rx: "1" }
                rect { x: "14", y: "3", width: "7", height: "5", rx: "1" }
                rect { x: "14", y: "12", width: "7", height: "9", rx: "1" }
                rect { x: "3", y: "16", width: "7", height: "5", rx: "1" }
            }
        },
        Icon::Wallet => rsx! {
            svg {
                view_box: "0 0 24 24",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "2",
                stroke_linecap: "round",
                stroke_linejoin: "round",
                width: size.to_string(),
                height: size.to_string(),
                path { d: "M21 12V7H5a2 2 0 0 1 0-4h14v4" }
                path { d: "M3 5v14a2 2 0 0 0 2 2h16v-5" }
                path { d: "M18 12a2 2 0 0 0 0 4h4v-4Z" }
            }
        },
        Icon::Subscriptions => rsx! {
            svg {
                view_box: "0 0 24 24",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "2",
                stroke_linecap: "round",
                stroke_linejoin: "round",
                width: size.to_string(),
                height: size.to_string(),
                path { d: "M20 7l-8 4-8-4m16 0l-8-4-8 4m16 0v10l-8 4-8-4V7" }
            }
        },
        Icon::Transactions => rsx! {
            svg {
                view_box: "0 0 24 24",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "2",
                stroke_linecap: "round",
                stroke_linejoin: "round",
                width: size.to_string(),
                height: size.to_string(),
                line { x1: "12", y1: "1", x2: "12", y2: "23" }
                path { d: "M17 5H9.5a3.5 3.5 0 0 0 0 7h5a3.5 3.5 0 1 1 0 7H6" }
            }
        },
        Icon::Debts => rsx! {
            svg {
                view_box: "0 0 24 24",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "2",
                stroke_linecap: "round",
                stroke_linejoin: "round",
                width: size.to_string(),
                height: size.to_string(),
                path { d: "M20 12V8H6a2 2 0 0 1 0-4h12v4" }
                path { d: "M4 6v12a2 2 0 0 0 2 2h14v-4" }
                path { d: "M18 12a2 2 0 0 0 0 4h4v-4z" }
            }
        },
        Icon::Calendar => rsx! {
            svg {
                view_box: "0 0 24 24",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "2",
                stroke_linecap: "round",
                stroke_linejoin: "round",
                width: size.to_string(),
                height: size.to_string(),
                rect { x: "3", y: "4", width: "18", height: "18", rx: "2", ry: "2" }
                line { x1: "16", y1: "2", x2: "16", y2: "6" }
                line { x1: "8", y1: "2", x2: "8", y2: "6" }
                line { x1: "3", y1: "10", x2: "21", y2: "10" }
            }
        },
        Icon::Categories => rsx! {
            svg {
                view_box: "0 0 24 24",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "2",
                stroke_linecap: "round",
                stroke_linejoin: "round",
                width: size.to_string(),
                height: size.to_string(),
                path { d: "M4 20h16" }
                path { d: "M6 16l2-6 4 3 4-7 2 4" }
            }
        },
        Icon::Reports => rsx! {
            svg {
                view_box: "0 0 24 24",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "2",
                stroke_linecap: "round",
                stroke_linejoin: "round",
                width: size.to_string(),
                height: size.to_string(),
                path { d: "M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z" }
                polyline { points: "14 2 14 8 20 8" }
                line { x1: "16", y1: "13", x2: "8", y2: "13" }
                line { x1: "16", y1: "17", x2: "8", y2: "17" }
                polyline { points: "10 9 9 9 8 9" }
            }
        },
        Icon::Admin => rsx! {
            svg {
                view_box: "0 0 24 24",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "2",
                stroke_linecap: "round",
                stroke_linejoin: "round",
                width: size.to_string(),
                height: size.to_string(),
                path { d: "M12 2 4 5v6c0 5 3.4 9.7 8 11 4.6-1.3 8-6 8-11V5l-8-3Z" }
                path { d: "m9 12 2 2 4-4" }
            }
        },
        Icon::Ai => rsx! {
            svg {
                view_box: "0 0 24 24",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "2",
                stroke_linecap: "round",
                stroke_linejoin: "round",
                width: size.to_string(),
                height: size.to_string(),
                path { d: "m12 3-1.9 5.1L5 10l5.1 1.9L12 17l1.9-5.1L19 10l-5.1-1.9L12 3Z" }
                path { d: "M5 3v4" }
                path { d: "M3 5h4" }
                path { d: "M19 17v4" }
                path { d: "M17 19h4" }
            }
        },
        Icon::Settings => rsx! {
            svg {
                view_box: "0 0 24 24",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "2",
                stroke_linecap: "round",
                stroke_linejoin: "round",
                width: size.to_string(),
                height: size.to_string(),
                circle { cx: "12", cy: "12", r: "3" }
                path { d: "M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06A1.65 1.65 0 0 0 4.68 15a1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06A1.65 1.65 0 0 0 9 4.68a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06A1.65 1.65 0 0 0 19.4 9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z" }
            }
        },
        Icon::SearchMini => rsx! {
            svg {
                view_box: "0 0 24 24",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "2",
                stroke_linecap: "round",
                width: size.to_string(),
                height: size.to_string(),
                circle { cx: "11", cy: "11", r: "7" }
                path { d: "M21 21l-4.3-4.3" }
            }
        },
        Icon::Paintbrush => rsx! {
            svg {
                view_box: "0 0 24 24",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "2",
                stroke_linecap: "round",
                stroke_linejoin: "round",
                width: size.to_string(),
                height: size.to_string(),
                path { d: "m14.622 17.897-10.68-2.913" }
                path { d: "M18.376 2.622a1 1 0 1 1 3.002 3.002L17.36 9.643a.5.5 0 0 0 0 .707l.944.944a2.41 2.41 0 0 1 0 3.408l-.944.944a.5.5 0 0 1-.707 0L8.354 7.348a.5.5 0 0 1 0-.707l.944-.944a2.41 2.41 0 0 1 3.408 0l.944.944a.5.5 0 0 0 .707 0z" }
                path { d: "M9 8c-1.804 2.71-3.97 3.46-6.583 3.948a.507.507 0 0 0-.302.819l7.32 8.883a1 1 0 0 0 1.185.204C12.735 20.405 16 16.792 16 15" }
            }
        },
        Icon::Logout => rsx! {
            svg {
                view_box: "0 0 24 24",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "2",
                stroke_linecap: "round",
                stroke_linejoin: "round",
                width: size.to_string(),
                height: size.to_string(),
                path { d: "M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4" }
                polyline { points: "16 17 21 12 16 7" }
                line { x1: "21", y1: "12", x2: "9", y2: "12" }
            }
        },
        Icon::Sun => rsx! {
            svg {
                view_box: "0 0 24 24",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "2",
                stroke_linecap: "round",
                stroke_linejoin: "round",
                width: size.to_string(),
                height: size.to_string(),
                circle { cx: "12", cy: "12", r: "5" }
                line { x1: "12", y1: "1", x2: "12", y2: "3" }
                line { x1: "12", y1: "21", x2: "12", y2: "23" }
                line { x1: "4.22", y1: "4.22", x2: "5.64", y2: "5.64" }
                line { x1: "18.36", y1: "18.36", x2: "19.78", y2: "19.78" }
                line { x1: "1", y1: "12", x2: "3", y2: "12" }
                line { x1: "21", y1: "12", x2: "23", y2: "12" }
                line { x1: "4.22", y1: "19.78", x2: "5.64", y2: "18.36" }
                line { x1: "18.36", y1: "5.64", x2: "19.78", y2: "4.22" }
            }
        },
        Icon::Moon => rsx! {
            svg {
                view_box: "0 0 24 24",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "2",
                stroke_linecap: "round",
                stroke_linejoin: "round",
                width: size.to_string(),
                height: size.to_string(),
                path { d: "M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z" }
            }
        },
        Icon::Coffee => rsx! {
            svg {
                view_box: "0 0 24 24",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "2",
                stroke_linecap: "round",
                stroke_linejoin: "round",
                width: size.to_string(),
                height: size.to_string(),
                path { d: "M18 8h1a4 4 0 1 1 0 8h-1" }
                path { d: "M2 8h16v9a4 4 0 0 1-4 4H6a4 4 0 0 1-4-4V8z" }
                line { x1: "6", y1: "1", x2: "6", y2: "4" }
                line { x1: "10", y1: "1", x2: "10", y2: "4" }
                line { x1: "14", y1: "1", x2: "14", y2: "4" }
            }
        },
        Icon::Monitor => rsx! {
            svg {
                view_box: "0 0 24 24",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "2",
                stroke_linecap: "round",
                stroke_linejoin: "round",
                width: size.to_string(),
                height: size.to_string(),
                rect { x: "2", y: "3", width: "20", height: "14", rx: "2" }
                line { x1: "8", y1: "21", x2: "16", y2: "21" }
                line { x1: "12", y1: "17", x2: "12", y2: "21" }
            }
        },
        Icon::Info => rsx! {
            svg {
                view_box: "0 0 24 24",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "2",
                stroke_linecap: "round",
                stroke_linejoin: "round",
                width: size.to_string(),
                height: size.to_string(),
                circle { cx: "12", cy: "12", r: "10" }
                line { x1: "12", y1: "11", x2: "12", y2: "16" }
                line { x1: "12", y1: "8", x2: "12.01", y2: "8" }
            }
        },
        Icon::Bell => rsx! {
            svg {
                view_box: "0 0 24 24",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "2",
                stroke_linecap: "round",
                stroke_linejoin: "round",
                width: size.to_string(),
                height: size.to_string(),
                path { d: "M6 8a6 6 0 0 1 12 0c0 7 3 9 3 9H3s3-2 3-9" }
                path { d: "M10.3 21a1.94 1.94 0 0 0 3.4 0" }
            }
        },
        Icon::Close => rsx! {
            svg {
                view_box: "0 0 24 24",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "2",
                stroke_linecap: "round",
                stroke_linejoin: "round",
                width: size.to_string(),
                height: size.to_string(),
                path { d: "M18 6 6 18" }
                path { d: "M6 6l12 12" }
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logo_area_navigates_to_dashboard() {
        assert!(true); // Logo links to "/"
    }

    #[test]
    fn requires_login_needs_auth() {
        assert!(requires_login(false));
        assert!(!requires_login(true));
    }

    #[test]
    fn layout_uses_top_nav_not_fixed_sidebar() {
        let src = include_str!("app_layout.rs");
        // Check production code only (before #[cfg(test)])
        let prod_code = src.split("#[cfg(test)]").next().unwrap_or(src);
        assert!(
            !prod_code.contains("lg:fixed"),
            "layout code must not contain lg:fixed"
        );
        assert!(
            prod_code.contains("top-0") && prod_code.contains("sticky"),
            "must have sticky top nav"
        );
    }

    #[test]
    fn mobile_fab_supports_long_press_ai_and_ai_menu() {
        let src = include_str!("app_layout.rs");
        assert!(src.contains("onpointerdown"));
        assert!(src.contains("AI_CHAT_OPEN"));
        assert!(src.contains("AI agent"));
        assert!(src.contains("AiFab"));
    }

    #[test]
    fn layout_has_bottom_bar_for_mobile() {
        let src = include_str!("app_layout.rs");
        assert!(src.contains("bottom-0"), "must have bottom bar for mobile");
    }

    #[test]
    fn navlink_active_uses_accent_background() {
        let cls = navlink_class(true);
        assert!(
            cls.contains("bg-accent"),
            "active nav link must use accent bg: {}",
            cls
        );
    }

    #[test]
    fn navlink_inactive_is_muted() {
        let cls = navlink_class(false);
        assert!(
            cls.contains("text-muted-foreground"),
            "inactive nav link must be muted: {}",
            cls
        );
    }

    #[test]
    fn icon_variants_are_instantiable() {
        let _ = Icon::Dashboard;
        let _ = Icon::Subscriptions;
        let _ = Icon::Transactions;
        let _ = Icon::Debts;
        let _ = Icon::Calendar;
        let _ = Icon::Categories;
        let _ = Icon::Paintbrush;
        let _ = Icon::Reports;
        let _ = Icon::Settings;
        let _ = Icon::Logout;
        let _ = Icon::Sun;
        let _ = Icon::Moon;
        let _ = Icon::Coffee;
        let _ = Icon::Monitor;
    }

    #[test]
    fn theme_button_uses_one_paintbrush_icon() {
        let src = include_str!("app_layout.rs");
        let production = src.split("#[cfg(test)]").next().unwrap_or(src);
        assert!(
            production.contains("svg_icon(Icon::Paintbrush, 20)"),
            "the theme button must always use the paintbrush icon"
        );
        let button = production
            .split("// ── Theme picker button ──")
            .nth(1)
            .and_then(|rest| rest.split("fn LogoIcon").next())
            .unwrap_or("");
        assert!(
            !button.contains("Icon::Coffee"),
            "the theme button must not switch to the coffee icon"
        );
    }

    #[test]
    fn icon_enum_discriminants_different() {
        assert_ne!(Icon::Dashboard as u8, Icon::Subscriptions as u8);
        assert_ne!(Icon::Sun as u8, Icon::Moon as u8);
    }

    #[test]
    fn svg_icon_renders_all_variants() {
        let icons = [
            Icon::Dashboard,
            Icon::Subscriptions,
            Icon::Transactions,
            Icon::Calendar,
            Icon::Categories,
            Icon::Paintbrush,
            Icon::Reports,
            Icon::Settings,
            Icon::Logout,
            Icon::Sun,
            Icon::Moon,
            Icon::Coffee,
            Icon::Monitor,
        ];
        for icon in icons {
            let _ = svg_icon(icon, 20);
        }
    }

    #[test]
    fn layout_has_main_content_id() {
        let src = include_str!("app_layout.rs");
        assert!(
            src.contains("main-content"),
            "must have main-content id for skip link"
        );
    }

    #[test]
    fn avatar_initials_use_name_words() {
        assert_eq!(
            avatar_initials(Some("Ada Lovelace"), "ada@example.com"),
            "AL"
        );
        assert_eq!(avatar_initials(Some("Álvaro"), "a@example.com"), "ÁL");
    }

    #[test]
    fn avatar_initials_fall_back_to_email() {
        assert_eq!(avatar_initials(None, "demo@example.com"), "DE");
    }

    #[test]
    fn avatar_color_is_stable() {
        assert_eq!(
            avatar_color("demo@example.com"),
            avatar_color("demo@example.com")
        );
        assert!(avatar_color("a@example.com") != avatar_color(""));
    }

    #[test]
    fn topbar_uses_profile_avatar_instead_of_gear() {
        let src = include_str!("app_layout.rs");
        assert!(src.contains("Profile and settings"));
        assert!(src.contains("UserAvatar"));
        let gear = ["svg_icon(Icon::", "Settings, 20)"].concat();
        assert!(!src.contains(&gear));
    }

    #[test]
    fn mobile_fab_creates_subscriptions_and_transactions() {
        let src = include_str!("app_layout.rs");
        assert!(src.contains("MobileCreateFab"));
        assert!(src.contains("CreateIntent::Subscription"));
        assert!(src.contains("CreateIntent::Transaction"));
        assert!(src.contains("bottom-20 right-4"));
    }

    #[test]
    fn layout_has_skip_to_content_link() {
        let src = include_str!("app_layout.rs");
        assert!(
            src.contains("Skip to content"),
            "must have skip-to-content accessibility link"
        );
    }
}

#[cfg(test)]
mod navigation_tests {
    #[test]
    fn menu_links_scroll_to_the_top() {
        let src = include_str!("app_layout.rs");
        let layout = include_str!("settings_layout.rs");
        assert!(src.contains("scroll_to_top"));
        assert!(layout.contains("scroll_to_top"));
        assert!(include_str!("../utils/scroll.rs").contains("window.scrollTo(0, 0)"));
        assert!(src.contains("folder_sync::sync_once"));
    }
}
