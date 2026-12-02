//! Recurrency on Native Shell.
//!
//! The migration keeps the product surface and design tokens of the Dioxus
//! app while replacing the renderer. Screens are ported one at a time; this
//! first slice owns the app frame and the dashboard's visual shell.

mod ai_chat;
mod api;
mod auth;
mod calendar;
pub mod components;
mod currencies;
mod dashboard;
mod dashboard_data;
mod debts;
mod delivery;
mod folder_sync;
mod format;
mod local;
mod login;
mod mic;
mod models;
mod money;
mod notifications;
mod recurrence;
mod reports;
mod settings;
mod subscriptions;
mod theme;
mod transactions;
mod ui;
mod update_banner;
mod updater;
mod view_state;
mod voice;
#[cfg(target_arch = "wasm32")]
mod web_files;

use auth::Session;
use nsh_base::theme;
use nsh_core::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    Dashboard,
    Money,
    Calendar,
    Reports,
    Settings,
    /// Kept for the forms and requests shared with Money: no key, no nav entry,
    /// and nothing navigates to them.
    Subscriptions,
    Transactions,
    Debts,
}

impl Route {
    pub const NAV: [Route; 4] = [
        Route::Dashboard,
        Route::Money,
        Route::Calendar,
        Route::Reports,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Route::Dashboard => "dashboard",
            Route::Money => "money",
            Route::Calendar => "calendar",
            Route::Reports => "reports",
            Route::Settings => "settings",
            Route::Subscriptions | Route::Transactions | Route::Debts => "money",
        }
    }

    pub fn from_key(value: &str) -> Option<Self> {
        Some(match value.trim().trim_start_matches('#') {
            "dashboard" => Route::Dashboard,
            // The old screens live inside Money now.
            "money" | "subscriptions" | "transactions" | "debts" => Route::Money,
            "calendar" => Route::Calendar,
            "reports" => Route::Reports,
            "settings" => Route::Settings,
            _ => return None,
        })
    }

    pub fn label(self) -> &'static str {
        match self {
            Route::Dashboard => "Dashboard",
            Route::Money => "Money",
            Route::Calendar => "Calendar",
            Route::Reports => "Reports",
            Route::Settings => "Settings",
            Route::Subscriptions | Route::Transactions | Route::Debts => "Money",
        }
    }

    pub(crate) fn icon(self) -> crate::components::icons::Icon {
        match self {
            Route::Dashboard => crate::components::icons::Lucide::LayoutGrid,
            Route::Money => crate::components::icons::Lucide::Wallet,
            Route::Calendar => crate::components::icons::Lucide::CalendarDays,
            Route::Reports => crate::components::icons::Lucide::ChartColumn,
            Route::Settings => crate::components::icons::Lucide::ChartColumn,
            Route::Subscriptions => crate::components::icons::Lucide::Repeat,
            Route::Transactions => crate::components::icons::Lucide::ArrowLeftRight,
            Route::Debts => crate::components::icons::Lucide::HandCoins,
        }
    }
}

const LOGO: crate::components::icons::Icon = crate::components::icons::Lucide::Clock;

#[native_module("recurrency/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>().assets(assets!());
}

/// Recurrency root component.
#[component]
pub fn App() -> impl IntoElement {
    #[cfg(target_arch = "wasm32")]
    crate::web_files::install_layout_css();
    #[cfg(target_arch = "wasm32")]
    crate::web_files::install_search_escape();
    #[cfg(target_arch = "wasm32")]
    crate::web_files::install_search_shortcut();
    #[cfg(target_arch = "wasm32")]
    crate::web_files::install_resize_bridge();
    #[cfg(target_arch = "wasm32")]
    crate::web_files::install_inline_select_dismiss();
    #[cfg(target_arch = "wasm32")]
    crate::web_files::install_dialog_scroll_guard();
    #[cfg(target_arch = "wasm32")]
    crate::theme::apply(&crate::theme::saved());
    crate::format::init_date_format();
    ui::init_privacy();
    ui::init_shell_owner(nsh_core::element::Owner::current());
    // Android's back button: the app handles it while there is somewhere to go.
    nsh_core::element::on_back_press(ui::go_back);
    let _ = ui::compact_signal();

    let _ = ui::dialog_version();
    let _ = ui::create_tick();
    ui::init_logo_modal();
    let route = signal(ui::stored_route());
    ui::init_route(route);
    effect(move || ui::persist_route(route.get()));
    // What the device already knows: the app draws at once and asks the server
    // behind the screen, instead of holding a spinner until it answers.
    let remembered = auth::stored_session();
    let signed_in_already = remembered.is_some();
    let session = signal(match remembered {
        Some(auth) => Session::SignedIn(auth),
        None => Session::SignedOut,
    });
    if signed_in_already && let Some(auth) = auth::stored_session() {
        let currency = if auth.user.currency.is_empty() {
            "EUR".to_string()
        } else {
            auth.user.currency.clone()
        };
        // Every list is fetched once, so the first visit to a screen has
        // something to draw.
        api::prefetch(auth::stored_server(), auth.token.clone(), currency);
    }
    if signed_in_already {
        spawn(async move {
            // Only a server that rejects the token signs the user out; a
            // refresh in progress does not.
            if matches!(auth::restore_session().await, Session::SignedOut) {
                session.set(Session::SignedOut);
            }
        });
    }

    // Read here, in the shell's own scope: signing in must redraw the app, and
    // a condition read only inside a child can leave it on the login screen
    // until the page is reloaded.
    let current = session.get();
    // The bar lives at the root, after every screen: nothing the pages draw
    // can cover it.
    view()
        .relative()
        .flex_1()
        .w_full()
        .flex_col()
        .child(match current {
            Session::SignedIn(_) => app_shell(route, session),
            Session::Loading => loading_screen(),
            Session::SignedOut => login::login_screen(session).into_element(),
        })
        .into_element()
}

fn loading_screen() -> AnyElement {
    view()
        .flex_1()
        .w_full()
        .items_center()
        .justify_center()
        .bg(move || theme().background)
        .gap(px(12.0))
        .child(
            nsh_icon::icon(LOGO)
                .size(px(36.0))
                .text_color(move || theme().primary),
        )
        .child(
            text("Recurrency")
                .text_size(px(19.0))
                .font_weight(FontWeight::BOLD)
                .text_color(move || theme().foreground),
        )
        .into_element()
}

fn app_shell(route: Signal<Route>, session: Signal<Session>) -> AnyElement {
    let auth = match session.get() {
        Session::SignedIn(auth) => auth,
        _ => return loading_screen(),
    };
    let sync_server = auth::stored_server();
    let sync_token = auth.token.clone();
    spawn(async move {
        if let Ok(preferences) = api::load_preferences(sync_server, sync_token).await {
            if preferences.theme_is_set && theme::theme_by_id(&preferences.theme).is_some() {
                theme::apply(&preferences.theme);
                theme::save(&preferences.theme);
            }
            format::set_date_format(&preferences.date_format);
            format::set_first_day(&preferences.first_day_of_week);
        }
    });
    let chat_auth = auth.clone();
    let notification_auth = chat_auth.clone();
    let creator_auth = auth.clone();
    let auth_signal = signal(auth);
    let compact = ui::compact_signal();
    ui::init_selects();
    ui::init_search();
    ui::init_money_counts();
    let modal = ui::modal_host();
    ui::init_modal_host(modal);
    effect(move || {
        let _ = ui::create_tick().get();
        match ui::take_create() {
            Some(ui::Create::Subscription) => ui::create_subscription(None),
            Some(ui::Create::Budget) => ui::create_budget(None),
            Some(ui::Create::Transaction) => ui::create_transaction(None),
            Some(ui::Create::Debt) => ui::create_debt(None),
            None => {}
        }
    });
    ui::init_subscription_creator({
        let auth = creator_auth.clone();
        move |date| crate::subscriptions::open_create_dialog(auth.clone(), modal, date)
    });
    ui::init_budget_creator({
        let auth = creator_auth.clone();
        move |date| {
            crate::subscriptions::open_create_dialog_kind(auth.clone(), modal, date, "budget")
        }
    });
    ui::init_transaction_creator({
        let auth = creator_auth.clone();
        move |date| crate::transactions::open_create_dialog(auth.clone(), modal, date)
    });
    ui::init_debt_creator({
        let auth = creator_auth;
        move |date| crate::debts::open_create_dialog(auth.clone(), modal, date)
    });
    let create_intent = signal(None::<Route>);
    // A resize redraws every screen at the width the page now has, as a
    // reload would — dialogs included. The page's resize listener presses the
    // node below, so the update runs inside the reactive runtime.
    let _ = ui::viewport_epoch().get();
    let data_key = signal(0_u64);
    effect(move || data_key.set(ui::data_revision()));
    let page_scroll = element_ref();
    let bar_hidden = signal(false);
    ui::init_bar_hidden(bar_hidden);
    let last_scroll = stored(0.0_f64);
    effect(move || {
        let _ = route.get();
        page_scroll.scroll_to_offset(px(0.0), false);
    });
    view()
        .relative()
        .flex_1()
        .on_layout(
            move |bounds: &nsh_core::geometry::Bounds<nsh_core::geometry::Points>| {
                // A resize lands here on the desktop and in the web host: the
                // shell answers with the new width, and every screen redraws.
                crate::ui::sync_viewport(bounds.size.width.0);
            },
        )
        .bg(move || theme().background)
        .font_family(theme::SANS)
        .text_color(move || theme().foreground)
        .child(
            // Invisible: the page presses it when the window changes size.
            view()
                .test_id("nsh-viewport-sync")
                .h(px(0.0))
                .w(px(0.0))
                .on_press(move || {
                    if let Some(width) = ui::page_width() {
                        ui::sync_viewport(width);
                    }
                }),
        )
        .child(ui::top_bar(route, auth_signal.get(), compact))
        .child(ui::search_overlay(compact))
        .child(update_banner::update_banner())
        .child(
            scroll()
                .flex_1()
                .pr(move || if compact.get() { px(0.0) } else { px(10.0) })
                .element_ref(&page_scroll)
                .on_scroll(move |event: &ScrollEvent| {
                    // Away while the page goes down, back at the top, at the
                    // bottom and as soon as the user scrolls up.
                    let offset = event.offset.y.0 as f64;
                    let max = (event.content_size.height.0 - event.size.height.0) as f64;
                    let previous = last_scroll.get();
                    last_scroll.replace(offset);
                    if max <= crate::ui::BAR_EDGE
                        || offset <= crate::ui::BAR_EDGE
                        || offset >= max - crate::ui::BAR_EDGE
                        || offset < previous - crate::ui::BAR_STEP
                    {
                        ui::set_bar_hidden(false);
                    } else if offset > previous + crate::ui::BAR_STEP {
                        ui::set_bar_hidden(true);
                    }
                })
                .child(
                    view().w_full().items_center().child(
                        view()
                            .w_full()
                            .key(format!(
                                "{}-{}-{}",
                                if compact.get() { "compact" } else { "wide" },
                                if ui::privacy_active() {
                                    "private"
                                } else {
                                    "public"
                                },
                                data_key.get()
                            ))
                            .max_w(px(1242.0))
                            .pl(move || {
                                if compact.get() {
                                    if route.get() == Route::Dashboard {
                                        px(16.0)
                                    } else {
                                        px(24.0)
                                    }
                                } else if route.get() == Route::Dashboard {
                                    px(13.0)
                                } else {
                                    px(5.0)
                                }
                            })
                            .pr(move || {
                                if compact.get() {
                                    if route.get() == Route::Dashboard {
                                        px(16.0)
                                    } else {
                                        px(24.0)
                                    }
                                } else if route.get() == Route::Dashboard {
                                    px(13.0)
                                } else {
                                    px(5.0)
                                }
                            })
                            .py(move || {
                                if compact.get() {
                                    px(16.0)
                                } else if route.get() == Route::Dashboard {
                                    px(31.0)
                                } else if route.get() == Route::Settings {
                                    px(24.0)
                                } else {
                                    px(29.0)
                                }
                            })
                            .pb(move || {
                                if compact.get() && route.get() != Route::Settings {
                                    // Room for the floating row.
                                    px(120.0)
                                } else {
                                    px(16.0)
                                }
                            })
                            .child(
                                when(
                                    move || route.get() == Route::Dashboard,
                                    move || {
                                        dashboard::dashboard(
                                            auth_signal.get(),
                                            route,
                                            create_intent,
                                            compact,
                                            modal,
                                        )
                                    },
                                )
                                .otherwise(move || {
                                    when(
                                        move || route.get() == Route::Money,
                                        move || money::money(auth_signal.get(), modal, compact),
                                    )
                                    .otherwise(move || {
                                        // Nothing navigates to these three:
                                        // their screens live in Money. Their
                                        // forms are still shared, so they stay
                                        // wired.
                                        when(
                                            move || route.get() == Route::Subscriptions,
                                            move || {
                                                subscriptions::subscriptions(
                                                    auth_signal.get(),
                                                    modal,
                                                    create_intent,
                                                    compact,
                                                )
                                            },
                                        )
                                        .otherwise(
                                            move || {
                                                when(
                                                    move || route.get() == Route::Transactions,
                                                    move || {
                                                        transactions::transactions(
                                                            auth_signal.get(),
                                                            modal,
                                                            create_intent,
                                                            compact,
                                                        )
                                                    },
                                                )
                                                .otherwise(move || {
                                                    when(
                                                        move || route.get() == Route::Debts,
                                                        move || {
                                                            debts::debts(
                                                                auth_signal.get(),
                                                                modal,
                                                                create_intent,
                                                                compact,
                                                            )
                                                        },
                                                    )
                                                    .otherwise(move || {
                                                        when(
                                                            move || route.get() == Route::Calendar,
                                                            move || {
                                                                calendar::calendar(
                                                                    auth_signal.get(),
                                                                    compact,
                                                                )
                                                            },
                                                        )
                                                        .otherwise(move || {
                                                            when(
                                                                move || {
                                                                    route.get() == Route::Reports
                                                                },
                                                                move || {
                                                                    reports::reports(
                                                                        auth_signal.get(),
                                                                        compact,
                                                                    )
                                                                },
                                                            )
                                                            .otherwise(move || {
                                                                when(
                                                                    move || {
                                                                        route.get()
                                                                            == Route::Settings
                                                                    },
                                                                    move || {
                                                                        settings::settings(
                                                                            auth_signal.get(),
                                                                            session,
                                                                        )
                                                                    },
                                                                )
                                                                .otherwise(move || {
                                                                    ui::pending_screen(
                                                                        route.get().label(),
                                                                    )
                                                                })
                                                            })
                                                        })
                                                    })
                                                })
                                            },
                                        )
                                    })
                                }),
                            )
                            // The gesture bar owns the last strip of a phone:
                            // every page ends above it.
                            .child(view().w_full().h(move || px(safe_area().bottom.0))),
                    ),
                ),
        )
        .child(
            when(move || modal.active(), move || ui::modal_overlay(modal))
                .otherwise(|| view().h(px(0.0))),
        )
        .child(ui::bottom_bar_host(
            route,
            vec![
                crate::components::fab_menu::FabAction::new(
                    "Debt",
                    crate::components::icons::Lucide::NotebookPen,
                    move || ui::create_debt(None),
                ),
                crate::components::fab_menu::FabAction::new(
                    "Budget",
                    crate::components::icons::Lucide::Wallet,
                    move || ui::create_budget(None),
                ),
                crate::components::fab_menu::FabAction::new(
                    "One-off Payment",
                    crate::components::icons::Lucide::Receipt,
                    move || ui::create_transaction(None),
                ),
                crate::components::fab_menu::FabAction::new(
                    "Subscription",
                    crate::components::icons::Lucide::Repeat,
                    move || ui::create_subscription(None),
                ),
            ],
            vec![
                crate::components::fab_menu::FabShortcut::new(
                    "Search",
                    crate::components::icons::Lucide::Search,
                    ui::open_search,
                ),
                crate::components::fab_menu::FabShortcut::new(
                    "AI Assistant",
                    crate::components::icons::Lucide::Sparkles,
                    move || ui::open_ai(route, auth_signal.get()),
                ),
            ],
        ))
        .child(
            when(
                move || ui::ai_chat_open(),
                move || ai_chat::ai_chat(chat_auth.clone()),
            )
            .otherwise(|| view().h(px(0.0))),
        )
        .child(
            when(
                move || ui::notifications_open(),
                move || {
                    view()
                        .absolute()
                        .inset_0()
                        .z_index(100)
                        .items_center()
                        .justify_center()
                        .p(px(16.0))
                        .bg(rgba(0x000000cc))
                        .child(notifications::notifications_modal(
                            notification_auth.clone(),
                        ))
                        .into_element()
                },
            )
            .otherwise(|| view().h(px(0.0))),
        )
        .child(
            when(
                move || ui::logo_modal_active(),
                move || {
                    view()
                        .absolute()
                        .inset_0()
                        .z_index(110)
                        .child(ui::logo_modal_overlay())
                        .into_element()
                },
            )
            .otherwise(|| view().h(px(0.0))),
        )
        .child(ui::menu_overlay())
        .child(crate::components::toast::toast_overlay())
        .into_element()
}
