// Many items are only referenced from `#[cfg(test)]` modules or only on the
// wasm target, so `dead_code` fires on the host library build even though the
// code is used. Keep a crate-level allow rather than annotating ~40 items.
#![allow(dead_code)]
// dioxus-router's `Routable` derive emits code that newer nightly compilers
// flag as `unreachable_code`; it is macro-generated, not ours.
#![allow(unreachable_code)]
#![forbid(unsafe_code)]

use crate::state::app_mode::APP_MODE;
use crate::state::auth::AUTH;
use crate::state::preferences::PREFERENCES;
use dioxus::prelude::*;

mod api;
mod auth;
mod components;
mod hooks;
mod layout;
mod models;
mod pages;
mod state;
mod storage;
#[cfg(test)]
mod tests;
mod theme;
mod utils;

#[derive(Routable, Clone, Debug, PartialEq)]
#[rustfmt::skip]
// Nested layouts end with consecutive `#[end_layout]` markers, which the
// `duplicated_attributes` lint cannot tell apart from a real duplicate.
#[allow(clippy::duplicated_attributes)]
pub enum Route {
    // Public
    #[route("/login")]
    Login {},
    #[route("/register")]
    Register {},
    #[route("/server")]
    ServerSettings {},

    // Protected (layout with sidebar)
    #[layout(layout::AppLayout)]
        #[route("/")]
        Dashboard {},
        #[route("/money")]
        Money {},
        #[route("/subscriptions")]
        Subscriptions {},
        #[route("/transactions")]
        Transactions {},
        #[route("/debts")]
        Debts {},
        #[route("/calendar")]
        Calendar {},
        #[route("/reports")]
        Reports {},

        #[layout(layout::SettingsLayout)]
            #[route("/settings")]
            Settings {},
            #[route("/settings/profile")]
            SettingsProfile {},
            #[route("/settings/appearance")]
            SettingsAppearance {},
            #[route("/settings/preferences")]
            SettingsPreferences {},
            #[route("/settings/ai")]
            SettingsAi {},
            #[route("/settings/money")]
            SettingsMoney {},
            #[route("/settings/notifications")]
            SettingsNotifications {},
            #[route("/settings/data")]
            SettingsData {},
            #[route("/settings/server")]
            SettingsServer {},
            #[route("/settings/about")]
            SettingsAboutPage {},
            #[route("/settings/admin")]
            SettingsAdmin {},
            #[route("/settings/accounts")]
            SettingsAccounts {},
            #[route("/settings/categories")]
            SettingsCategories {},
            #[route("/accounts")]
            Accounts {},
            #[route("/categories")]
            Categories {},
        #[end_layout]
    #[end_layout]

    // Catch all → redirect to /
    #[route("/:..path")]
    CatchAll { path: Vec<String> },
}

const TAILWIND_CSS: Asset = asset!("/assets/styles/tailwind.css");

// Self-hosted fonts — registered as Dioxus assets so they're bundled in APK
// Eliminates @import chain to Google Fonts CDN that caused FOUC on Android
const CABINET_GROTESK_400: Asset = asset!("/assets/fonts/cabinet-grotesk-400.woff2");
const CABINET_GROTESK_500: Asset = asset!("/assets/fonts/cabinet-grotesk-500.woff2");
const CABINET_GROTESK_700: Asset = asset!("/assets/fonts/cabinet-grotesk-700.woff2");
const CABINET_GROTESK_800: Asset = asset!("/assets/fonts/cabinet-grotesk-800.woff2");
const JETBRAINS_MONO: Asset = asset!("/assets/fonts/jetbrains-mono-latin.woff2");

// Favicons for the web build.
const FAVICON: Asset = asset!("/assets/icons/clock-32.png");
const APPLE_TOUCH_ICON: Asset = asset!("/assets/icons/clock-256.png");

/// Generate @font-face CSS using Dioxus-resolved asset URLs.
/// This avoids hardcoded paths that break in Android APK bundles.
fn font_face_css() -> String {
    format!(
        r#"
        @font-face {{ font-family: 'Cabinet Grotesk'; src: url({cg400}) format('woff2'); font-weight: 400; font-display: block; font-style: normal; }}
        @font-face {{ font-family: 'Cabinet Grotesk'; src: url({cg500}) format('woff2'); font-weight: 500; font-display: block; font-style: normal; }}
        @font-face {{ font-family: 'Cabinet Grotesk'; src: url({cg700}) format('woff2'); font-weight: 600; font-display: block; font-style: normal; }}
        @font-face {{ font-family: 'Cabinet Grotesk'; src: url({cg700}) format('woff2'); font-weight: 700; font-display: block; font-style: normal; }}
        @font-face {{ font-family: 'Cabinet Grotesk'; src: url({cg800}) format('woff2'); font-weight: 800; font-display: block; font-style: normal; }}
        @font-face {{ font-family: 'JetBrains Mono'; src: url({jm}) format('woff2'); font-weight: 400 700; font-display: block; font-style: normal; }}
        "#,
        cg400 = CABINET_GROTESK_400,
        cg500 = CABINET_GROTESK_500,
        cg700 = CABINET_GROTESK_700,
        cg800 = CABINET_GROTESK_800,
        jm = JETBRAINS_MONO,
    )
}

/// Application entry point. Called by the thin `main.rs` binary and by `dx`
/// for every platform (web, desktop, Android cdylib).
pub fn launch() {
    #[cfg(feature = "desktop")]
    {
        use dioxus::desktop::{Config, WindowBuilder};
        #[cfg(target_os = "linux")]
        dioxus::desktop::FRAMELESS_ENABLED.store(
            crate::state::window::stored(),
            std::sync::atomic::Ordering::Relaxed,
        );
        let stored_theme =
            crate::state::persistence::read("theme.txt").unwrap_or_else(|| "mocha".to_string());
        let (red, green, blue) = crate::theme::hooks::theme_rgb(stored_theme.trim());
        let mut window = WindowBuilder::new()
            .with_title("Recurrency")
            .with_background_color((red, green, blue, 255));
        if crate::state::window::enabled() {
            window = window.with_decorations(false);
        }
        dioxus::LaunchBuilder::desktop()
            .with_cfg(
                Config::new()
                    .with_window(window)
                    .with_background_color((red, green, blue, 255)),
            )
            .launch(App);
        return;
    }
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    // Restore the session synchronously during the first render. The layout
    // waits for `initialized`; doing this in a hook avoids a frame where the
    // router could redirect to Login before the persisted session is read.
    use_hook(|| {
        if !AUTH().initialized {
            AUTH.write().hydrate_from_storage();
            AUTH.write().initialized = true;
        }
        PREFERENCES.write().hydrate_from_storage();
    });

    use_future(move || async move {
        // Hydrate app mode from persistent storage
        // APP_MODE hydrates on first read via Default impl, but signal needs explicit write
        let mode_state = APP_MODE();
        if mode_state.initialized {
            // Sync base URL with app mode
            if let Some(url) = mode_state.mode.server_url() {
                crate::api::client::set_base_url(url);
            }
        }

        // A persisted session is kept across launches until the user logs out.
        // Switching mode already calls logout explicitly, so startup never
        // discards a valid session.

        // Restore saved server URL from persistent storage.
        // On WASM: localStorage handled by get_base_url_impl()
        // On Android/desktop: read from app data file
        #[cfg(target_arch = "wasm32")]
        {
            // WASM: localStorage handled at call time
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            // Desktop/Android: try env var first, then app data file
            if let Ok(url) = std::env::var("RECURRENCY_API_URL") {
                if !url.is_empty() {
                    crate::api::client::set_base_url(&url);
                    eprintln!("[App] Server URL from env: {}", url);
                }
            } else {
                // Try reading from app data file
                let data_dir: std::path::PathBuf = crate::state::auth::get_app_data_dir()
                    .unwrap_or_else(|| std::path::PathBuf::from("."));
                let url_file: std::path::PathBuf =
                    data_dir.join("recurrency").join("server_url.txt");
                if url_file.exists()
                    && let Ok(url) = std::fs::read_to_string(&url_file)
                {
                    let url = url.trim().to_string();
                    if !url.is_empty() {
                        crate::api::client::set_base_url(&url);
                        eprintln!("[App] Server URL from file: {}", url);
                    }
                }
            }
        }

        // If the first read happened before the data directory was ready,
        // recover the durable mode/theme now instead of silently staying local.
        if APP_MODE.write().reload_from_storage() {
            eprintln!("[App] Recovered server mode from persistent storage");
        }
        PREFERENCES.write().rehydrate_local_theme();

        let offline = APP_MODE().mode.is_offline();

        // Refresh the cached profile so avatar/name changes made on another
        // device appear without requiring a new login.
        if !offline && AUTH().is_authenticated {
            spawn(async move {
                if let Ok(user) = crate::api::settings::get_user().await {
                    AUTH.write().user = Some(user);
                    AUTH.write().persist_to_storage();
                }
            });
        }
    });

    // Load exchange rates when the session or the main currency changes.
    use_effect(move || {
        let auth = AUTH();
        if auth.is_authenticated && !crate::api::client::is_offline_mode() {
            let base = auth.currency().to_string();
            if crate::state::rates::RATES().base != base {
                spawn(async move {
                    if let Ok(rates) = crate::api::currency::get_rates(&base).await {
                        crate::state::rates::RATES.write().set_data(rates);
                    }
                });
            }
        }
    });

    // A small console Easter egg, visible only in web builds.
    use_future(move || async move {
        #[cfg(target_arch = "wasm32")]
        {
            let version = env!("CARGO_PKG_VERSION");
            dioxus::document::eval(&format!(
                r#"
                console.log(`%c
   ____
  |  _ \ ___  ___ _   _ _ __ ___ _ __ _   _
  | |_) / _ \/ __| | | | '__/ _ \ '_ \| | | |
  |  _ <  __/ (__| |_| | | |  __/ | | | |_| |
  |_| \_\___|\___|\__,_|_|  \___|_| |_|\__, |
                                       |___/
Recurrency v{version}
Thanks for using Recurrency. If it saves you money, consider starring the project on GitHub.
`, "color:#8b9cff;font-family:monospace;font-size:12px;");
            "#
            ));
        }
    });

    // Reveal the app only after the static stylesheet and fonts are ready.
    // The loader is plain HTML/CSS, so it is painted before WASM and Tailwind.
    use_effect(move || {
        let _ = dioxus::document::eval(
            r#"
            (function () {
                var done = false;
                function removeLoaders() {
                    ['recurrency-loader', 'pre-wasm-loader', 'dxloader'].forEach(function (id) {
                        var el = document.getElementById(id);
                        if (el) el.remove();
                    });
                }
                function cssApplied() {
                    try {
                        return getComputedStyle(document.documentElement)
                            .getPropertyValue('--recurrency-css-ready')
                            .trim() === '1';
                    } catch (_) {
                        return false;
                    }
                }
                function reveal(force) {
                    if (done) return;
                    var main = document.getElementById('main');
                    // The CSS link is loaded asynchronously. Keep the loader
                    // until both the stylesheet and the first Dioxus element
                    // exist: revealing earlier causes the exact FOUC we saw.
                    if (!force && (!cssApplied() || !main || main.childElementCount === 0)) {
                        setTimeout(function () { reveal(false); }, 50);
                        return;
                    }
                    done = true;
                    if (main) main.style.visibility = 'visible';
                    requestAnimationFrame(function () {
                        requestAnimationFrame(removeLoaders);
                    });
                }
                function loadFonts() {
                    // Loading the weights explicitly avoids revealing the app
                    // before a weight used only by the header has been fetched.
                    // A late swap would reflow every text node after the loader
                    // is gone.
                    if (!document.fonts || !document.fonts.load) {
                        return Promise.resolve();
                    }
                    var faces = [
                        '400 1em "Cabinet Grotesk"',
                        '500 1em "Cabinet Grotesk"',
                        '600 1em "Cabinet Grotesk"',
                        '700 1em "Cabinet Grotesk"',
                        '800 1em "Cabinet Grotesk"',
                        '400 1em "JetBrains Mono"'
                    ];
                    return Promise.all(faces.map(function (face) {
                        return document.fonts.load(face).catch(function () {});
                    })).then(function () {
                        return document.fonts.ready;
                    });
                }
                function afterWindowLoad() {
                    var fonts = document.fonts
                        ? Promise.race([
                            loadFonts(),
                            new Promise(function (resolve) { setTimeout(resolve, 1500); })
                          ])
                        : Promise.resolve();
                    fonts.then(function () {
                        requestAnimationFrame(function () {
                            requestAnimationFrame(function () { reveal(false); });
                        });
                    });
                }

                if (document.readyState === 'complete') {
                    afterWindowLoad();
                } else {
                    window.addEventListener('load', afterWindowLoad, { once: true });
                }
                setTimeout(function () { reveal(false); }, 6000);
            })();
            "#,
        );
    });

    rsx! {
        // Inject @font-face with Dioxus-resolved URLs — ensures fonts are bundled in APK.
        // A plain style element avoids document::Style's "props changed" diagnostic
        // when the app re-renders.
        style { dangerous_inner_html: font_face_css() }
        document::Link { rel: "icon", r#type: "image/png", href: FAVICON.to_string() }
        document::Link { rel: "apple-touch-icon", href: APPLE_TOUCH_ICON.to_string() }
        // Load CSS without blocking the first paint. The inline loader in
        // index.html paints immediately; #main stays hidden until this link
        // has loaded and switched from print to all.
        document::Stylesheet {
            href: TAILWIND_CSS.to_string(),
            media: "print",
            onload: "this.media='all';window.__recurrencyCssReady=true;",
        }
        // Wrapper div uses CSS variables for theme-aware background/text.
        div {
            class: "min-h-dvh bg-background text-foreground",
            style: "font-family:'Cabinet Grotesk',system-ui,-apple-system,sans-serif;",
            Router::<Route> {}
        }
    }
}

#[component]
fn Login() -> Element {
    rsx! { crate::auth::LoginPage {} }
}

#[component]
fn Register() -> Element {
    rsx! { crate::auth::RegisterPage {} }
}

#[component]
fn ServerSettings() -> Element {
    rsx! { crate::auth::server_settings::ServerSettingsPage {} }
}

#[component]
fn Dashboard() -> Element {
    rsx! { crate::pages::Dashboard {} }
}

#[component]
fn Money() -> Element {
    rsx! { crate::pages::money_page::MoneyPage {} }
}

#[component]
fn Subscriptions() -> Element {
    navigator().replace(crate::Route::Money {});
    crate::pages::money_page::MoneyPage()
}

#[component]
fn Transactions() -> Element {
    navigator().replace(crate::Route::Money {});
    crate::pages::money_page::MoneyPage()
}

#[component]
fn Calendar() -> Element {
    rsx! { crate::pages::CalendarPage {} }
}

#[component]
#[allow(non_snake_case)]
fn Accounts() -> Element {
    rsx! { SettingsAccounts {} }
}

#[allow(non_snake_case)]
fn Categories() -> Element {
    rsx! { SettingsCategories {} }
}

#[component]
fn Debts() -> Element {
    navigator().replace(crate::Route::Money {});
    crate::pages::money_page::MoneyPage()
}

#[component]
fn Reports() -> Element {
    rsx! { crate::pages::ReportsPage {} }
}

#[component]
fn Settings() -> Element {
    rsx! { crate::pages::SettingsProfilePage {} }
}

#[component]
fn SettingsProfile() -> Element {
    rsx! { crate::pages::SettingsProfilePage {} }
}

#[component]
fn SettingsAppearance() -> Element {
    rsx! { crate::pages::SettingsAppearancePage {} }
}

#[component]
fn SettingsPreferences() -> Element {
    rsx! { crate::pages::SettingsPreferencesPage {} }
}

#[component]
fn SettingsAi() -> Element {
    rsx! { crate::pages::SettingsAiPage {} }
}

#[component]
fn SettingsMoney() -> Element {
    rsx! { crate::pages::SettingsMoneyPage {} }
}

#[component]
fn SettingsNotifications() -> Element {
    rsx! { crate::pages::SettingsNotificationsPage {} }
}

#[component]
fn SettingsData() -> Element {
    rsx! { crate::pages::SettingsDataPage {} }
}

#[component]
fn SettingsServer() -> Element {
    rsx! { crate::pages::SettingsServerPage {} }
}

#[component]
fn SettingsAboutPage() -> Element {
    rsx! { crate::pages::SettingsAboutPage {} }
}

#[component]
fn SettingsAdmin() -> Element {
    rsx! { crate::pages::SettingsAdminPage {} }
}

#[component]
fn SettingsAccounts() -> Element {
    rsx! { crate::pages::AccountsPage {} }
}

#[component]
fn SettingsCategories() -> Element {
    rsx! { crate::pages::CategoriesPage {} }
}

#[component]
fn CatchAll(path: Vec<String>) -> Element {
    rsx! {
        div { class: "flex flex-col items-center justify-center min-h-dvh gap-6 px-4 bg-background",
            div { class: "flex flex-col items-center gap-2",
                h1 { class: "text-7xl font-bold tracking-tighter text-muted-foreground/40", "404" }
                p { class: "text-lg text-muted-foreground", "Page not found" }
                p { class: "text-sm text-muted-foreground/60 max-w-md text-center text-balance",
                    "The page you're looking for doesn't exist or was moved."
                }
            }
            a {
                href: "/",
                class: "inline-flex items-center justify-center rounded-md text-sm font-medium transition-all duration-200 bg-primary text-primary-foreground hover:bg-primary/90 active:scale-[0.97] px-6 py-2.5",
                "Back to dashboard"
            }
        }
    }
}

#[cfg(test)]
mod startup_session_tests {
    #[test]
    fn startup_hydrates_before_rendering_and_keeps_the_session() {
        let source = include_str!("lib.rs")
            .split("mod startup_session_tests")
            .next()
            .unwrap_or_default();
        assert!(source.contains("use_hook"));
        assert!(source.contains("hydrate_from_storage"));
        assert!(!source.contains("AUTH.write().logout()"));
        assert!(!source.contains("(token == \"offline\") != offline"));
    }
}
