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
    Subscriptions,
    Transactions,
    Debts,
    Calendar,
    Reports,
    Settings,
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
            Route::Subscriptions => "subscriptions",
            Route::Transactions => "transactions",
            Route::Debts => "debts",
            Route::Calendar => "calendar",
            Route::Reports => "reports",
            Route::Settings => "settings",
        }
    }

    pub fn from_key(value: &str) -> Option<Self> {
        Some(match value.trim().trim_start_matches('#') {
            "dashboard" => Route::Dashboard,
            "money" => Route::Money,
            "subscriptions" => Route::Subscriptions,
            "transactions" => Route::Transactions,
            "debts" => Route::Debts,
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
            Route::Subscriptions => "Subscriptions",
            Route::Transactions => "Transactions",
            Route::Debts => "Debts",
            Route::Calendar => "Calendar",
            Route::Reports => "Reports",
            Route::Settings => "Settings",
        }
    }

    pub(crate) fn icon(self) -> crate::components::icons::Icon {
        match self {
            Route::Dashboard => crate::components::icons::Lucide::LayoutGrid,
            Route::Money => crate::components::icons::Lucide::Wallet,
            Route::Subscriptions => crate::components::icons::Lucide::Repeat,
            Route::Transactions => crate::components::icons::Lucide::ArrowLeftRight,
            Route::Debts => crate::components::icons::Lucide::HandCoins,
            Route::Calendar => crate::components::icons::Lucide::CalendarDays,
            Route::Reports => crate::components::icons::Lucide::ChartColumn,
            Route::Settings => crate::components::icons::Lucide::ChartColumn,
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
    crate::web_files::install_inline_select_dismiss();
    #[cfg(target_arch = "wasm32")]
    crate::web_files::install_dialog_scroll_memory();
    crate::theme::apply(&crate::theme::saved());
    crate::format::init_date_format();
    ui::init_privacy();
    let _ = ui::compact_signal();
    let _ = ui::dialog_version();
    let _ = ui::create_tick();
    ui::init_logo_modal();
    let route = signal(ui::stored_route());
    ui::init_route(route);
    effect(move || ui::persist_route(route.get()));
    let stored = auth::has_stored_session();
    let session = signal(if stored {
        Session::Loading
    } else {
        Session::SignedOut
    });
    if stored {
        spawn(async move { session.set(auth::restore_session().await) });
    }

    when(
        move || matches!(session.get(), Session::SignedIn(_)),
        move || app_shell(route, session),
    )
    .otherwise(move || match session.get() {
        Session::Loading => loading_screen(),
        _ => login::login_screen(session).into_element(),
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
    ui::init_shell_owner(nsh_core::element::Owner::current());
    ui::init_selects();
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
    let data_key = signal(0_u64);
    effect(move || data_key.set(ui::data_revision()));
    let fab_open = signal(false);
    let bottom_hidden = signal(false);
    let last_scroll = stored(0.0_f32);
    let page_scroll = element_ref();
    effect(move || {
        let _ = route.get();
        bottom_hidden.set(false);
        last_scroll.replace(0.0);
        page_scroll.scroll_to_offset(px(0.0), false);
    });
    view()
        .relative()
        .flex_1()
        .on_layout(
            move |bounds: &nsh_core::geometry::Bounds<nsh_core::geometry::Points>| {
                ui::set_compact(bounds.size.width.0 < ui::COMPACT_BELOW);
            },
        )
        .bg(move || theme().background)
        .font_family(theme::SANS)
        .text_color(move || theme().foreground)
        .child(ui::top_bar(route, auth_signal.get(), compact))
        .child(update_banner::update_banner())
        .child(
            scroll()
                .flex_1()
                .pr(move || if compact.get() { px(0.0) } else { px(10.0) })
                .element_ref(&page_scroll)
                .on_scroll(move |event: &ScrollEvent| {
                    let offset = event.offset.y.0;
                    let max = (event.content_size.height.0 - event.size.height.0).max(0.0);
                    let last = last_scroll.with(|value| *value);
                    if offset >= max - 8.0 {
                        bottom_hidden.set(false);
                    } else if offset > last + 6.0 {
                        bottom_hidden.set(true);
                    } else if offset < last - 6.0 {
                        bottom_hidden.set(false);
                    }
                    last_scroll.replace(offset);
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
                                    // Room for the floating button and the bar.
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
                            ),
                    ),
                ),
        )
        .child(
            when(
                move || compact.get() && route.get() != Route::Settings,
                move || {
                    let ai_route = route;
                    let ai_auth = auth_signal;
                    crate::components::fab_menu::fab_menu(
                        fab_open,
                        vec![
                            crate::components::fab_menu::FabAction::new(
                                "AI assistant",
                                crate::components::icons::Lucide::Sparkles,
                                move || ui::open_ai(ai_route, ai_auth.get()),
                            ),
                            crate::components::fab_menu::FabAction::new(
                                "New subscription",
                                crate::components::icons::Lucide::Receipt,
                                move || ui::create_subscription(None),
                            ),
                            crate::components::fab_menu::FabAction::new(
                                "New budget",
                                crate::components::icons::Lucide::Wallet,
                                move || {
                                    crate::subscriptions::open_create_dialog_kind(
                                        auth_signal.get(),
                                        modal,
                                        None,
                                        "budget",
                                    )
                                },
                            ),
                            crate::components::fab_menu::FabAction::new(
                                "New transaction",
                                crate::components::icons::Lucide::Wallet,
                                move || ui::create_transaction(None),
                            ),
                            crate::components::fab_menu::FabAction::new(
                                "New debt",
                                crate::components::icons::Lucide::NotebookPen,
                                move || ui::create_debt(None),
                            ),
                        ],
                    )
                    .into_element()
                },
            )
            .otherwise(|| view().h(px(0.0))),
        )
        .child(
            when(
                // A full-screen dialog covers the bar: it is its own screen.
                move || {
                    compact.get()
                        && !bottom_hidden.get()
                        && route.get() != Route::Settings
                        && !modal.active()
                },
                move || {
                    view()
                        .absolute()
                        .left(px(0.0))
                        .right(px(0.0))
                        .bottom(px(0.0))
                        .z_index(90)
                        .child(ui::bottom_bar(route))
                        .into_element()
                },
            )
            .otherwise(|| view().h(px(0.0))),
        )
        .child(
            when(move || modal.active(), move || ui::modal_overlay(modal))
                .otherwise(|| view().h(px(0.0))),
        )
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
