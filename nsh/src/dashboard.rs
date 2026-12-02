//! Authenticated monthly plan: accounts, pending payments and the ledger.

use chrono::{Datelike, Local};
use nsh_base::{button, theme};
use nsh_core::prelude::*;
use uuid::Uuid;

use crate::Route;
use crate::api;
use crate::auth::AuthSession;
use crate::components::empty_state::empty_state;
use crate::dashboard_data::{
    AccountBudget, CategoryBudget, DashboardData, UpcomingPayment, pending_ratio, total_budget,
    total_pending,
};
use crate::format::{days_text, format_currency, month_label, short_date};
use crate::ui;

const PAGE_SUBTITLE: &str = "What to transfer into each account, and what is still left to pay.";

pub fn dashboard(
    auth: AuthSession,
    route: Signal<Route>,
    intent: Signal<Option<Route>>,
    compact: Signal<bool>,
    modal: ui::ModalHost,
) -> AnyElement {
    let server = crate::auth::stored_server();
    let token = auth.token.clone();
    let currency = if auth.user.currency.is_empty() {
        "EUR".to_string()
    } else {
        auth.user.currency.clone()
    };
    let user_name = auth
        .user
        .name
        .clone()
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| "there".to_string());
    let base_currency = currency.clone();
    // A screen drawn again shows what it had: no loading card in between.
    let data = api::dashboard_resource(server.clone(), token.clone(), base_currency.clone());

    let loading = move || data.loading() && data.get().is_none();
    let has_error = move || data.error().is_some();
    let render_currency = currency.clone();
    view()
        .w_full()
        .flex_col()
        .gap(move || if compact.get() { px(6.0) } else { px(21.0) })
        .child(header(
            &user_name,
            route,
            intent,
            compact,
            auth.clone(),
            modal,
        ))
        .child(when(loading, loading_card).otherwise(move || {
            let value = render_currency.clone();
            when(has_error, move || {
                error_screen(&data.error().unwrap_or_default(), data)
            })
            .otherwise(move || body(data, value.clone(), route, compact))
        }))
        .into_element()
}

fn body(
    data: Resource<DashboardData, String>,
    currency: String,
    route: Signal<Route>,
    compact: Signal<bool>,
) -> AnyElement {
    let today = Local::now().date_naive();
    let days_left =
        crate::recurrence::days_in_month(today.year(), today.month()).saturating_sub(today.day());
    let hovered = signal(None::<Uuid>);
    let hovered_category = signal(None::<Uuid>);
    let show_categories = signal(false);
    view()
        .w_full()
        .flex_col()
        .gap(move || if compact.get() { px(16.0) } else { px(26.0) })
        .child(hero(data, &currency, days_left, compact))
        .child(dashboard_cards(
            compact.get(),
            data,
            &currency,
            route,
            today,
            hovered,
            hovered_category,
            show_categories,
        ))
        .into_element()
}

fn dashboard_cards(
    compact: bool,
    data: Resource<DashboardData, String>,
    currency: &str,
    route: Signal<Route>,
    today: chrono::NaiveDate,
    hovered: Signal<Option<Uuid>>,
    hovered_category: Signal<Option<Uuid>>,
    show_categories: Signal<bool>,
) -> AnyElement {
    if compact {
        return view()
            .w_full()
            .flex_col()
            .gap(px(16.0))
            .child(ledger_card(
                data,
                currency,
                hovered,
                hovered_category,
                compact,
                show_categories,
            ))
            .child(upcoming_card(
                data,
                currency,
                route,
                today,
                hovered,
                hovered_category,
                compact,
                show_categories,
            ))
            .into_element();
    }
    view()
        .w_full()
        .flex_row()
        .flex_wrap()
        .gap(px(16.0))
        .items_start()
        .child(upcoming_card(
            data,
            currency,
            route,
            today,
            hovered,
            hovered_category,
            compact,
            show_categories,
        ))
        .child(ledger_card(
            data,
            currency,
            hovered,
            hovered_category,
            compact,
            show_categories,
        ))
        .into_element()
}

fn header(
    user_name: &str,
    route: Signal<Route>,
    intent: Signal<Option<Route>>,
    compact: Signal<bool>,
    auth: AuthSession,
    modal: ui::ModalHost,
) -> impl IntoElement {
    let name = user_name.to_string();
    let mobile_name = name.clone();
    view().w_full().pt(px(3.0)).child(
        when(
            move || compact.get(),
            move || {
                view()
                    .w_full()
                    .flex_col()
                    .gap(px(12.0))
                    .child(title_block(mobile_name.clone()))
                    .into_element()
            },
        )
        .otherwise(move || {
            view()
                .w_full()
                .flex_row()
                .items_end()
                .justify_between()
                .gap(px(24.0))
                .child(title_block(name.clone()))
                .child(actions(route, intent, auth.clone(), modal))
                .into_element()
        }),
    )
}

fn title_block(user_name: String) -> impl IntoElement {
    let month_title = month_label(Local::now().date_naive());
    view()
        .flex_1()
        .min_w(px(0.0))
        .pb(px(5.0))
        .flex_col()
        .gap(px(4.0))
        .child(
            text(format!("Welcome back, {user_name}"))
                .text_size(px(14.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || theme().muted_foreground)
                .line_height(px(20.0))
                .mt(px(-4.0)),
        )
        .child(
            // The month is the title: no second "plan for" line inside the
            // card, and nothing to repeat.
            text(month_title.clone())
                .text_size(px(36.0))
                .line_height(px(40.0))
                .letter_spacing(px(-1.8))
                .font_weight(FontWeight::BOLD)
                .mt(px(-1.0))
                .text_color(move || theme().foreground),
        )
        .child(
            text(PAGE_SUBTITLE)
                .text_size(px(14.0))
                .line_height(px(20.0))
                .text_color(move || theme().muted_foreground),
        )
}

fn actions(
    _route: Signal<Route>,
    _intent: Signal<Option<Route>>,
    auth: AuthSession,
    modal: ui::ModalHost,
) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .mb(px(-2.0))
        .child(
            button()
                .cursor_pointer()
                .items_center()
                .justify_center()
                .h(px(42.0))
                .px(px(18.0))
                .rounded(px(8.0))
                .border(px(1.0))
                .border_color(move || theme().primary)
                .bg(move || theme().primary)
                .active(|state| state.opacity(0.8))
                .flex_row()
                .gap(px(6.0))
                .on_press(move || crate::money::open_money_add(auth.clone(), modal))
                .child(
                    nsh_icon::icon(crate::components::icons::Lucide::Plus)
                        .size(px(14.0))
                        .text_color(move || theme().primary_foreground),
                )
                .child(
                    text("Add")
                        .text_size(px(14.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || theme().primary_foreground),
                ),
        )
}

fn hero(
    data: Resource<DashboardData, String>,
    currency: &str,
    days_left: u32,
    compact: Signal<bool>,
) -> impl IntoElement {
    let currency = currency.to_string();
    let budget = move || total_budget(&data.get().unwrap_or_default().accounts);
    let pending = move || total_pending(&data.get().unwrap_or_default().accounts);
    let ratio = move || pending_ratio(budget(), pending());
    let count = move || data.get().unwrap_or_default().accounts.len();
    let pending_count = move || {
        data.get()
            .unwrap_or_default()
            .accounts
            .iter()
            .map(|entry| entry.pending_count)
            .sum::<usize>()
    };
    let manual_count = move || {
        data.get()
            .unwrap_or_default()
            .accounts
            .iter()
            .map(|entry| entry.manual_count)
            .sum::<usize>()
    };
    let active = move || data.get().unwrap_or_default().active_subscriptions;
    let over_budget = move || pending() > budget();
    let currency_ratio = currency.clone();
    let currency_budget = currency.clone();
    let currency_pending = currency.clone();
    let ratio_label = move || {
        if budget() <= rust_decimal::Decimal::ZERO {
            "No budget this month.".to_string()
        } else if over_budget() {
            format!(
                "Over the plan by {}",
                format_currency(pending() - budget(), &currency_ratio)
            )
        } else {
            format!("{:.0}% of the budget pending", ratio())
        }
    };
    let pending_note = move || {
        let count = pending_count();
        if count == 0 {
            "All covered through today.".to_string()
        } else if days_left == 0 {
            format!(
                "{} · last day of the month",
                ui::count_label(count, "payment", "payments")
            )
        } else {
            format!(
                "{} · {days_left} days left",
                ui::count_label(count, "payment", "payments")
            )
        }
    };

    let card = view()
        .w_full()
        .mt(px(6.0))
        .rounded(px(16.0))
        .border(px(1.0))
        .border_color(move || theme().border.opacity(0.6))
        .bg(move || theme().card)
        .overflow_hidden();
    let card = if compact.get() {
        card.flex_col()
    } else {
        card.flex_row().flex_wrap()
    };
    card.child(
        view()
            .flex_grow(move || if compact.get() { 0.0 } else { 1.153_f32 })
            .basis(move || {
                if compact.get() {
                    nsh_core::geometry::Length::Auto
                } else {
                    nsh_core::geometry::Length::from(px(400.0))
                }
            })
            .w(move || {
                if compact.get() {
                    nsh_core::geometry::Length::from(nsh_core::geometry::Percentage(1.0))
                } else {
                    nsh_core::geometry::Length::Auto
                }
            })
            .p(move || if compact.get() { px(18.0) } else { px(32.0) })
            .child(
                text("Transfer this month")
                    .text_size(px(14.0))
                    .text_color(move || theme().muted_foreground)
                    .mt(if compact.get() { px(0.0) } else { px(4.0) }),
            )
            .child(
                text(move || format_currency(budget(), &currency_budget))
                    .text_size(move || if compact.get() { px(40.0) } else { px(60.0) })
                    .line_height(move || if compact.get() { px(44.0) } else { px(60.0) })
                    .letter_spacing(px(-1.5))
                    .font_family(crate::theme::MONO)
                    .font_weight(FontWeight::BOLD)
                    .text_color(move || theme().foreground)
                    .mt(px(4.0)),
            )
            .child(
                text("Actual charges this month + manual payments.")
                    .text_size(px(12.0))
                    .text_color(move || theme().muted_foreground)
                    .mt(px(12.0)),
            )
            .child(
                view()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(20.0))
                    .mt(move || if compact.get() { px(14.0) } else { px(26.0) })
                    .child(stat_dot(move || format!("{} accounts", count())))
                    .child(stat(move || format!("{} active subscriptions", active())))
                    .child(stat(move || format!("{} manual payments", manual_count()))),
            ),
    )
    .child(
        view()
            .flex_grow(move || if compact.get() { 0.0 } else { 0.847_f32 })
            .basis(move || {
                if compact.get() {
                    nsh_core::geometry::Length::Auto
                } else {
                    nsh_core::geometry::Length::from(px(300.0))
                }
            })
            .w(move || {
                if compact.get() {
                    nsh_core::geometry::Length::from(nsh_core::geometry::Percentage(1.0))
                } else {
                    nsh_core::geometry::Length::Auto
                }
            })
            .p(move || if compact.get() { px(18.0) } else { px(32.0) })
            .border_l(move || if compact.get() { px(0.0) } else { px(1.0) })
            .border_t(move || if compact.get() { px(1.0) } else { px(0.0) })
            .border_color(move || theme().border.opacity(0.6))
            .bg(move || theme().muted.opacity(0.2))
            .flex_col()
            .child(
                text("PENDING FROM TODAY")
                    .text_size(px(12.0))
                    .letter_spacing(px(2.16))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(move || theme().muted_foreground),
            )
            .child(
                text(move || format_currency(pending(), &currency_pending))
                    .text_size(move || if compact.get() { px(28.0) } else { px(36.0) })
                    .line_height(move || if compact.get() { px(32.0) } else { px(40.0) })
                    .letter_spacing(px(-0.9))
                    .font_family(crate::theme::MONO)
                    .font_weight(FontWeight::BOLD)
                    .text_color(move || theme().muted_foreground)
                    .mt(move || if compact.get() { px(12.0) } else { px(25.0) }),
            )
            .child(
                text(pending_note)
                    .text_size(px(12.0))
                    .line_height(px(16.0))
                    .text_color(move || theme().muted_foreground)
                    .mt(px(3.0)),
            )
            .child({
                // The bar itself is a sine wave: a wavy line for the whole
                // month, the part already pending drawn over it in the accent
                // colour. Both waves travel together, so they stay in phase.
                let track_width = signal(0.0_f32);
                let width = move || track_width.get().clamp(1.0, 4000.0);
                let fill = move || {
                    let part = (ratio() as f32 / 100.0).clamp(0.0, 1.0);
                    if part <= 0.001 {
                        0.0
                    } else {
                        (width() * part).max(WAVE_THICKNESS)
                    }
                };
                // The tokens come in pairs (light and dark): a canvas needs one.
                let pick = |color: nsh_core::element::AdaptiveColor| {
                    if dark() { color.dark } else { color.light }
                };
                let phase = wave_phase();
                view()
                    .relative()
                    .w_full()
                    .max_w(px(WAVE_MAX_WIDTH))
                    .h(px(WAVE_HEIGHT))
                    .mt(move || if compact.get() { px(10.0) } else { px(18.0) })
                    .on_layout(
                        move |bounds: &nsh_core::geometry::Bounds<nsh_core::geometry::Points>| {
                            track_width.set(bounds.size.width.0);
                        },
                    )
                    .child(
                        canvas(move || {
                            // The track is the part still ahead, so the bar
                            // always starts coloured.
                            wave_painter(
                                fill(),
                                width(),
                                phase.get(),
                                pick(theme().muted),
                                WAVE_THICKNESS,
                            )
                        })
                        .w_full()
                        .h(px(WAVE_HEIGHT)),
                    )
                    .child(
                        // The pending part: the same wave, laid over the track
                        // and ending where the ratio does with its own rounded
                        // tip — no cut edge, so it is already undulating there.
                        view()
                            .absolute()
                            .top(px(0.0))
                            .left(px(0.0))
                            .w_full()
                            .h(px(WAVE_HEIGHT))
                            .child(
                                canvas(move || {
                                    wave_painter(
                                        0.0,
                                        fill(),
                                        phase.get(),
                                        pick(theme().primary),
                                        WAVE_THICKNESS,
                                    )
                                })
                                .w_full()
                                .h(px(WAVE_HEIGHT)),
                            ),
                    )
            })
            .child(
                text(ratio_label)
                    .text_size(px(11.0))
                    .text_color(move || theme().muted_foreground)
                    .mt(px(12.0)),
            ),
    )
}

/// One crest to the next, in points: the band moves by exactly this, so the
/// loop is seamless.
const WAVE_PERIOD: f32 = 26.0;
/// Room for a crest and its stroke.
const WAVE_HEIGHT: f32 = 20.0;
/// How thick the wavy line is.
const WAVE_THICKNESS: f32 = 4.5;
/// How far the wave reaches: a reading of the month, not a full-width rule.
const WAVE_MAX_WIDTH: f32 = 280.0;

/// A sine wave from `from` to `to` across the bar, drawn as one thick stroke.
/// `shift` moves the crests by that fraction of a period: the ends stay where
/// they are, so the wave undulates in place.
fn wave_painter(from: f32, to: f32, shift: f32, color: nsh_core::Hsla, thickness: f32) -> Painter {
    let tau = std::f32::consts::TAU;
    let amplitude = (WAVE_HEIGHT - thickness) * 0.5 - 1.0;
    let span = (to - from).max(0.0);
    // Nothing to draw (an empty part): a zero-length path would paint the
    // round cap as a lone dot.
    if span < thickness {
        return Painter::new();
    }
    let steps = ((span / (WAVE_PERIOD / 12.0)).ceil() as usize).max(2);
    let offset = shift * WAVE_PERIOD;
    let mut painter = Painter::new()
        .stroke_color(color)
        .line_width(thickness)
        .line_cap(nsh_core::canvas::LineCap::Round)
        .begin_path();
    for step in 0..=steps {
        let x = from + span * step as f32 / steps as f32;
        let angle = (x + offset) / WAVE_PERIOD * tau;
        let y = WAVE_HEIGHT * 0.5 + amplitude * angle.sin();
        painter = if step == 0 {
            painter.move_to(x, y)
        } else {
            painter.line_to(x, y)
        };
    }
    painter.stroke()
}

/// How far the crests have travelled (0..1, one crest), shared by both waves.
///
/// A signal the shell owns: created here it would die with the dashboard and
/// stop its clock. The painter reads it, so the canvas draws again on every
/// step — the wave travels while its two ends stay put.
fn wave_phase() -> Signal<f32> {
    thread_local! {
        static PHASE: std::cell::RefCell<Option<Signal<f32>>> =
            const { std::cell::RefCell::new(None) };
    }
    PHASE.with(|slot| {
        if let Some(phase) = *slot.borrow()
            && phase.try_get().is_some()
        {
            return phase;
        }
        let phase = crate::ui::run_in_shell_with(|| {
            let phase = signal(0.0_f32);
            set_interval(std::time::Duration::from_millis(33), move || {
                if let Some(value) = phase.try_get() {
                    let _ = phase.try_set((value + 0.02) % 1.0);
                }
            });
            phase
        });
        *slot.borrow_mut() = Some(phase);
        phase
    })
}

fn stat(label: impl Fn() -> String + 'static) -> impl IntoElement {
    text(label)
        .text_size(px(12.0))
        .text_color(move || theme().muted_foreground)
}

fn stat_dot(label: impl Fn() -> String + 'static) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap(px(6.0))
        .child(
            view()
                .w(px(6.0))
                .h(px(6.0))
                .rounded(px(999.0))
                .bg(move || theme().primary),
        )
        .child(stat(label))
}

fn upcoming_card(
    data: Resource<DashboardData, String>,
    currency: &str,
    _route: Signal<Route>,
    today: chrono::NaiveDate,
    hovered: Signal<Option<Uuid>>,
    hovered_category: Signal<Option<Uuid>>,
    compact: bool,
    show_categories: Signal<bool>,
) -> impl IntoElement {
    let currency = currency.to_string();
    let total = move || data.get().unwrap_or_default().upcoming.len();
    // How many of this month's rows the list shows: five, or all of them.
    let limit = signal(5_usize);
    let in_month = move || {
        data.get()
            .unwrap_or_default()
            .upcoming
            .iter()
            .filter(|payment| {
                payment.date.year() == today.year() && payment.date.month() == today.month()
            })
            .count()
    };
    view()
        .flex_grow(1.0)
        .basis(if compact { px(0.0) } else { px(500.0) })
        .rounded(px(12.0))
        .border(px(1.0))
        .border_color(move || theme().border.opacity(0.4))
        .bg(move || theme().card.opacity(0.8))
        .child(
            view()
                .p(if compact { px(20.0) } else { px(24.0) })
                .pt(px(22.0))
                .pb(px(20.0))
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    view()
                        .flex_col()
                        .gap(px(4.0))
                        .child(
                            text("UPCOMING PAYMENTS")
                                .text_size(px(14.0))
                                .line_height(px(20.0))
                                .letter_spacing(px(2.93))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(move || theme().muted_foreground),
                        )
                        .child(
                            text("Subscriptions and one-time payments.")
                                .text_size(px(12.0))
                                .line_height(px(16.0))
                                .letter_spacing(px(-0.1))
                                .text_color(move || theme().muted_foreground),
                        ),
                )
                .child(
                    button()
                        .cursor_pointer()
                        .items_center()
                        .justify_center()
                        .h(px(28.0))
                        .px(px(8.0))
                        .mt(px(-10.0))
                        .rounded(px(6.0))
                        .on_press(move || crate::ui::navigate(Route::Calendar))
                        .child(
                            text("View calendar")
                                .text_size(px(12.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(move || theme().primary),
                        ),
                ),
        )
        .when(total() == 0, |card| {
            card.child(
                view().p(px(16.0)).pb(px(8.0)).child(empty_state(
                    crate::components::icons::Lucide::Wallet,
                    "No money items yet",
                    "Add a subscription, budget, one-off payment or debt.",
                    crate::components::button::button(
                        crate::components::button::ButtonProps::new("Add")
                            .icon(crate::components::icons::Lucide::Plus)
                            .on_press(move || {
                                // The first kind a new account needs; the
                                // rest are a choice in Money.
                                crate::ui::request_create(crate::ui::Create::Subscription)
                            }),
                    )
                    .into_element(),
                )),
            )
        })
        .when(total() > 0, |card| {
            card.child(
                view()
                    .px(px(16.0))
                    .pb(px(24.0))
                    .child(each(
                        move || {
                            let upcoming = data.get().unwrap_or_default().upcoming;
                            // This month's rows only, and either the first five
                            // or the lot.
                            let month = upcoming
                                .iter()
                                .filter(|payment| {
                                    payment.date.year() == today.year()
                                        && payment.date.month() == today.month()
                                })
                                .cloned()
                                .collect::<Vec<_>>();
                            let shown = month.len().min(limit.get());
                            month
                                .into_iter()
                                .take(shown)
                                .enumerate()
                                .collect::<Vec<_>>()
                        },
                        |(_, payment)| payment.id,
                        move |item, _| {
                            let (index, payment) = item.get();
                            view()
                                .when(index > 0, |row| row.mt(px(4.0)))
                                .child(upcoming_row(
                                    payment,
                                    data,
                                    currency.clone(),
                                    today,
                                    hovered,
                                    hovered_category,
                                    show_categories,
                                    compact,
                                ))
                        },
                    ))
                    // One press shows the rest of the month; another folds it
                    // back to five. The arrow says which way it goes, so the
                    // two states are two buttons, not one whose icon is fixed.
                    .when(in_month() > 5, |column| {
                        column.child(
                            view()
                                .w_full()
                                .flex_row()
                                .justify_center()
                                .mt(px(6.0))
                                .child(
                                    when(
                                        move || limit.get() > 5,
                                        move || {
                                            crate::components::button::button(
                                            crate::components::button::ButtonProps::new("")
                                                .icon(crate::components::icons::Lucide::ChevronUp)
                                                .variant(
                                                    crate::components::button::ButtonVariant::Ghost,
                                                )
                                                .size(crate::components::button::ButtonSize::Sm)
                                                .on_press(move || limit.set(5)),
                                        )
                                        .into_element()
                                        },
                                    )
                                    .otherwise(move || {
                                        crate::components::button::button(
                                            crate::components::button::ButtonProps::new("")
                                                .icon(crate::components::icons::Lucide::ChevronDown)
                                                .variant(
                                                    crate::components::button::ButtonVariant::Ghost,
                                                )
                                                .size(crate::components::button::ButtonSize::Sm)
                                                .on_press(move || limit.set(usize::MAX)),
                                        )
                                        .into_element()
                                    }),
                                ),
                        )
                    }),
            )
        })
}

/// Opens the form that owns an upcoming payment: a one-off payment's or a
/// subscription's, wherever the user clicked from.
fn open_upcoming_edit(id: Uuid, is_transaction: bool) {
    let server = crate::auth::stored_server();
    let token = crate::auth::stored_token();
    let currency = crate::auth::stored_currency();
    crate::ui::run_in_shell(move || {
        let modal = crate::ui::modal_host();
        spawn(async move {
            if is_transaction {
                let data =
                    api::transactions_resource(server.clone(), token.clone(), currency.clone());
                let found = data.get().and_then(|snapshot| {
                    snapshot
                        .transactions
                        .into_iter()
                        .find(|transaction| transaction.id == id)
                });
                if let Some(transaction) = found {
                    crate::transactions::open_edit_dialog(
                        data,
                        transaction,
                        signal(server),
                        signal(token),
                        currency,
                        modal,
                    );
                }
            } else {
                let data = api::subscriptions_resource(server.clone(), token.clone(), currency);
                let found = data.get().and_then(|snapshot| {
                    snapshot
                        .subscriptions
                        .into_iter()
                        .find(|subscription| subscription.id == id)
                });
                if let Some(subscription) = found {
                    crate::subscriptions::open_edit_dialog(
                        data,
                        subscription,
                        signal(server),
                        signal(token),
                        modal,
                    );
                }
            }
        });
    });
}

fn upcoming_row(
    payment: UpcomingPayment,
    data: Resource<DashboardData, String>,
    currency: String,
    today: chrono::NaiveDate,
    hovered: Signal<Option<Uuid>>,
    hovered_category: Signal<Option<Uuid>>,
    show_categories: Signal<bool>,
    compact: bool,
) -> impl IntoElement {
    let converted = {
        let rates = data.get().unwrap_or_default().rates;
        rates.convert(payment.amount, &payment.currency)
    };
    let original = payment.currency != currency;
    let date = short_date(payment.date);
    let days = days_text(payment.date, today);
    let is_transaction = payment.is_transaction;
    let payment_kind = payment.kind;
    let payment_id = payment.id;
    let logo = payment.logo_url;
    let account_id = payment.account_id;
    let category_id = payment.category_id;
    let name = payment.name;
    let account = payment.account_name;
    let amount = format_currency(converted, &currency);
    let original = original.then(|| format_currency(payment.amount, &payment.currency));
    let original_display = original.clone();

    view()
        .w_full()
        .flex_row()
        .items_center()
        .justify_between()
        .py(px(10.0))
        .px(px(8.0))
        .gap(px(12.0))
        .rounded(px(8.0))
        .bg(move || {
            let linked = if show_categories.get() {
                hovered_category.get() == Some(category_id)
            } else {
                hovered.get() == Some(account_id)
            };
            if linked {
                theme().primary.opacity(0.05)
            } else {
                theme().card
            }
        })
        .cursor_pointer()
        .on_press(move |_event: &nsh_core::element::PressEvent| {
            open_upcoming_edit(payment_id, is_transaction);
        })
        .on_mouse_enter(move |_: &MouseEvent| {
            hovered.set(Some(account_id));
            hovered_category.set(Some(category_id));
        })
        .on_mouse_leave(move |_: &MouseEvent| {
            hovered.set(None);
            hovered_category.set(None);
        })
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(12.0))
                .min_w(px(0.0))
                .flex_1()
                .child(
                    view()
                        .h(px(36.0))
                        .w(px(36.0))
                        .flex_shrink_0()
                        .items_center()
                        .justify_center()
                        .rounded(px(8.0))
                        .overflow_hidden()
                        .bg(move || theme().muted.opacity(0.125))
                        .child(
                            when(logo.is_some(), move || {
                                image(logo.clone().unwrap_or_default())
                                    .size(px(24.0))
                                    .into_element()
                            })
                            .otherwise(|| {
                                nsh_icon::icon(crate::components::icons::Lucide::Receipt)
                                    .size(px(16.0))
                                    .text_color(move || theme().muted_foreground)
                                    .into_element()
                            }),
                        ),
                )
                .child(
                    view()
                        .flex_col()
                        .min_w(px(0.0))
                        .child(
                            text(name)
                                .text_size(px(14.0))
                                .line_height(px(20.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(move || theme().foreground),
                        )
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap(px(6.0))
                                .h(px(16.0))
                                .child(
                                    text(format!("{account} · {date}"))
                                        .text_size(px(12.0))
                                        .line_height(px(16.0))
                                        .text_color(move || theme().muted_foreground),
                                ),
                        ),
                ),
        )
        // Four columns: the icon and the title, the gap, the kind, the amount.
        // On a phone the title and the amount need the room, so the kind gives
        // way.
        .when(!compact, |row| {
            row.child(
                view()
                    .w(px(96.0))
                    .flex_shrink_0()
                    .flex_row()
                    .items_center()
                    .justify_end()
                    .child(crate::money::type_badge_label(payment_kind)),
            )
        })
        .child(
            view()
                .w(px(110.0))
                .flex_shrink_0()
                .flex_col()
                .items_end()
                .child(
                    text(move || {
                        if crate::ui::privacy_active() {
                            "••••".to_string()
                        } else {
                            amount.clone()
                        }
                    })
                    .text_size(px(14.0))
                    .line_height(px(20.0))
                    .font_family(crate::theme::MONO)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(move || theme().foreground),
                )
                .when(original.is_some(), |column| {
                    column.child(
                        text(move || {
                            if crate::ui::privacy_active() {
                                "••••".to_string()
                            } else {
                                original_display.clone().unwrap_or_default()
                            }
                        })
                        .text_size(px(10.0))
                        .text_color(move || theme().muted_foreground),
                    )
                })
                .child(
                    text(days)
                        .text_size(px(12.0))
                        .text_color(move || theme().muted_foreground),
                ),
        )
}

fn ledger_card(
    data: Resource<DashboardData, String>,
    currency: &str,
    hovered: Signal<Option<Uuid>>,
    hovered_category: Signal<Option<Uuid>>,
    compact: bool,
    show_categories: Signal<bool>,
) -> impl IntoElement {
    let currency = currency.to_string();
    let currency_accounts = currency.clone();
    let currency_categories = currency.clone();
    let account_count = move || data.get().unwrap_or_default().accounts.len();
    let category_count = move || data.get().unwrap_or_default().categories.len();
    view()
        .w(if compact {
            nsh_core::geometry::Length::from(nsh_core::geometry::Percentage(1.0))
        } else {
            nsh_core::geometry::Length::from(px(460.0))
        })
        .flex_shrink(0.0)
        .min_w(px(0.0))
        .rounded(px(12.0))
        .border(px(1.0))
        .border_color(move || theme().border.opacity(0.4))
        .bg(move || theme().card.opacity(0.8))
        .overflow_hidden()
        .child(
            view()
                .p(if compact { px(20.0) } else { px(24.0) })
                .pt(px(22.5))
                .pb(px(if compact { 20.0 } else { 28.0 }))
                .gap(px(10.0))
                .child(
                    view()
                        .w_full()
                        .flex_row()
                        .p(px(4.0))
                        .gap(px(4.0))
                        .rounded(px(8.0))
                        .border(px(1.0))
                        .border_color(move || theme().border.opacity(0.6))
                        .bg(move || theme().muted.opacity(0.4))
                        .child(tab_fill("Accounts", move || !show_categories.get(), {
                            let show_categories = show_categories;
                            move || show_categories.set(false)
                        }))
                        .child(tab_fill("Categories", move || show_categories.get(), {
                            let show_categories = show_categories;
                            move || show_categories.set(true)
                        })),
                )
                .child(
                    text(move || {
                        if show_categories.get() {
                            "This month's charges grouped by category.".to_string()
                        } else {
                            "Actual charges this month and pending from today.".to_string()
                        }
                    })
                    .text_size(px(14.0))
                    .text_color(move || theme().muted_foreground),
                )
                .child(
                    text(move || {
                        if show_categories.get() {
                            ui::count_label(
                                category_count(),
                                "category with activity",
                                "categories with activity",
                            )
                        } else {
                            let pending = data
                                .get()
                                .unwrap_or_default()
                                .accounts
                                .iter()
                                .filter(|account| account.pending_count > 0)
                                .count();
                            ui::count_label(
                                pending,
                                "account with pending payments",
                                "accounts with pending payments",
                            )
                        }
                    })
                    .text_size(px(12.0))
                    .text_color(move || theme().muted_foreground),
                ),
        )
        .child(
            when(!compact, move || {
                view()
                    .flex_row()
                    .px(px(24.0))
                    .py(px(8.0))
                    .gap(px(16.0))
                    .border_y(px(1.0))
                    .border_color(move || theme().border)
                    .bg(move || theme().muted.opacity(0.2))
                    .child(column_header(
                        move || {
                            if show_categories.get() {
                                "CATEGORY".to_string()
                            } else {
                                "ACCOUNT".to_string()
                            }
                        },
                        1.0,
                    ))
                    .child(column_header_fixed(
                        move || {
                            if show_categories.get() {
                                "AMOUNT".to_string()
                            } else {
                                "BUDGET".to_string()
                            }
                        },
                        96.0,
                    ))
                    .child(column_header_fixed(move || "PENDING".to_string(), 96.0))
                    .into_element()
            })
            .otherwise(|| view().h(px(0.0)).into_element()),
        )
        .child(
            when(
                move || show_categories.get(),
                move || {
                    view()
                        .w_full()
                        .flex_col()
                        .child(category_rows(
                            data,
                            &currency_categories,
                            hovered_category,
                            compact,
                        ))
                        .child(ledger_footer(
                            "THIS MONTH",
                            "AMOUNT",
                            move || ui::count_label(category_count(), "category", "categories"),
                            move || {
                                data.get()
                                    .unwrap_or_default()
                                    .categories
                                    .iter()
                                    .map(|entry| entry.amount)
                                    .sum()
                            },
                            move || {
                                data.get()
                                    .unwrap_or_default()
                                    .categories
                                    .iter()
                                    .map(|entry| entry.pending)
                                    .sum()
                            },
                            &currency_categories,
                            compact,
                        ))
                        .into_element()
                },
            )
            .otherwise(move || {
                view()
                    .w_full()
                    .flex_col()
                    .child(account_rows(data, &currency_accounts, hovered, compact))
                    .child(ledger_footer(
                        "MONTH TOTAL",
                        "BUDGET",
                        move || ui::count_label(account_count(), "account", "accounts"),
                        move || total_budget(&data.get().unwrap_or_default().accounts),
                        move || total_pending(&data.get().unwrap_or_default().accounts),
                        &currency_accounts,
                        compact,
                    ))
                    .into_element()
            }),
        )
}

fn account_rows(
    data: Resource<DashboardData, String>,
    currency: &str,
    hovered: Signal<Option<Uuid>>,
    compact: bool,
) -> impl IntoElement {
    let currency = currency.to_string();
    view().flex_col().child(each(
        move || data.get().unwrap_or_default().accounts,
        |entry| {
            format!(
                "{}-{}-{}-{}-{}",
                entry.account_id, entry.budget, entry.pending, entry.subscriptions, entry.name
            )
        },
        move |entry, _| account_row(entry.get(), currency.clone(), hovered, compact),
    ))
}

fn account_row(
    entry: AccountBudget,
    currency: String,
    hovered: Signal<Option<Uuid>>,
    compact: bool,
) -> AnyElement {
    let name = entry.name;
    let color = entry.color;
    let color_bg = color.clone();
    let color_icon = color;
    let name_for_edit = name.clone();
    let color_for_edit = color_bg.clone();
    let counts = if entry.manual_count > 0 {
        format!(
            "{} subscriptions · {} manual",
            entry.subscription_count, entry.manual_count
        )
    } else {
        format!("{} subscriptions", entry.subscription_count)
    };
    let budget = format_currency(entry.budget, &currency);
    let pending = format_currency(entry.pending, &currency);
    let pending_count = entry.pending_count;
    let subscriptions = entry.subscriptions;
    let id = entry.account_id;
    let currency_recurring = currency.clone();
    let currency_compact = currency.clone();

    let identity = view()
        .flex_grow(if compact { 0.0 } else { 1.6 })
        .flex_row()
        .items_center()
        .gap(px(10.0))
        .min_w(px(0.0))
        .child(
            view()
                .h(px(40.0))
                .w(px(40.0))
                .items_center()
                .justify_center()
                .rounded(px(8.0))
                .bg(move || rgba((crate::theme::parse_hex(&color_bg) << 8) | 0x20))
                .child(
                    nsh_icon::icon(crate::components::icons::Lucide::CreditCard)
                        .size(px(16.0))
                        .text_color(move || rgb(crate::theme::parse_hex(&color_icon))),
                ),
        )
        .child(
            view()
                .flex_col()
                .min_w(px(0.0))
                .child(
                    text(name)
                        .text_size(px(14.0))
                        .line_height(px(20.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().foreground),
                )
                .child(
                    text(counts)
                        .text_size(px(12.0))
                        .line_height(px(16.0))
                        .text_color(move || theme().muted_foreground),
                ),
        );

    let mut row = view()
        .w_full()
        .px(if compact { px(20.0) } else { px(24.0) })
        .py(px(16.0))
        .cursor_pointer()
        .on_press(move |_event: &PressEvent| {
            // The account's own form, right here.
            let modal = crate::ui::modal_host();
            let server = crate::auth::stored_server();
            let token = crate::auth::stored_token();
            let name = name_for_edit.clone();
            let color = color_for_edit.clone();
            crate::ui::run_in_shell(move || {
                spawn(async move {
                    let icon = api::fetch_account(server.clone(), token.clone(), id)
                        .await
                        .ok()
                        .flatten()
                        .and_then(|account| account.icon)
                        .unwrap_or_else(|| "wallet".to_string());
                    crate::settings::open_account_editor(modal, id, name, icon, color);
                });
            });
        })
        .bg(move || {
            if hovered.get() == Some(id) {
                theme().primary.opacity(0.05)
            } else {
                theme().card
            }
        })
        .on_mouse_enter(move |_: &MouseEvent| hovered.set(Some(id)))
        .on_mouse_leave(move |_: &MouseEvent| hovered.set(None))
        .border_b(px(1.0))
        .border_color(move || theme().border);

    if compact {
        row = row.flex_col().child(identity).child(
            view()
                .w_full()
                .flex_row()
                .items_start()
                .gap(px(16.0))
                .mt(px(12.0))
                .child(
                    view()
                        .flex_grow(1.0)
                        .flex_col()
                        .items_start()
                        .child(compact_label("BUDGET"))
                        .child(amount_value(budget, 1.0))
                        .child(
                            text(move || {
                                if crate::ui::privacy_active() {
                                    "•••• recurring".to_string()
                                } else {
                                    format!(
                                        "{} recurring",
                                        format_currency(subscriptions, &currency_compact)
                                    )
                                }
                            })
                            .text_size(px(11.0))
                            .line_height(px(16.0))
                            .text_color(move || theme().muted_foreground),
                        ),
                )
                .child(
                    view()
                        .flex_grow(1.0)
                        .flex_col()
                        .items_start()
                        .child(compact_label("PENDING"))
                        .child(amount_value(pending, 1.0))
                        .child(
                            text(if pending_count == 0 {
                                "Up to date".to_string()
                            } else {
                                ui::count_label(pending_count, "payment", "payments")
                            })
                            .text_size(px(11.0))
                            .line_height(px(16.0))
                            .text_color(move || theme().muted_foreground),
                        ),
                ),
        );
        return row.into_element();
    }

    row.flex_row()
        .items_center()
        .gap(px(16.0))
        .child(identity)
        .child(
            view()
                .w(px(96.0))
                .items_start()
                .child(amount_value(budget, 1.0))
                .child(
                    text(move || {
                        if crate::ui::privacy_active() {
                            "•••• recurring".to_string()
                        } else {
                            format!(
                                "{} recurring",
                                format_currency(subscriptions, &currency_recurring)
                            )
                        }
                    })
                    .text_size(px(11.0))
                    .line_height(px(16.0))
                    .text_color(move || theme().muted_foreground),
                ),
        )
        .child(
            view()
                .w(px(96.0))
                .items_start()
                .child(amount_value(pending, 1.0))
                .child(
                    text(if pending_count == 0 {
                        "Up to date".to_string()
                    } else {
                        ui::count_label(pending_count, "payment", "payments")
                    })
                    .text_size(px(11.0))
                    .line_height(px(16.0))
                    .text_color(move || theme().muted_foreground),
                ),
        )
        .into_element()
}

fn compact_label(label: &'static str) -> impl IntoElement {
    text(label)
        .text_size(px(10.0))
        .line_height(px(15.0))
        .letter_spacing(px(0.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(move || theme().muted_foreground)
}

fn category_rows(
    data: Resource<DashboardData, String>,
    currency: &str,
    hovered: Signal<Option<Uuid>>,
    compact: bool,
) -> impl IntoElement {
    let currency = currency.to_string();
    view().flex_col().child(each(
        move || data.get().unwrap_or_default().categories,
        |entry| {
            format!(
                "{}-{}-{}-{}-{}-{}-{}",
                entry.category_id,
                entry.amount,
                entry.pending,
                entry.name,
                entry.charge_count,
                entry.color,
                entry.icon
            )
        },
        move |entry, _| category_row(entry.get(), currency.clone(), hovered, compact),
    ))
}

fn category_row(
    entry: CategoryBudget,
    currency: String,
    hovered: Signal<Option<Uuid>>,
    compact: bool,
) -> AnyElement {
    let id = entry.category_id;
    let name = entry.name;
    let name_for_edit = name.clone();
    let count = format!("{} charges", entry.charge_count);
    let amount = format_currency(entry.amount, &currency);
    let pending = format_currency(entry.pending, &currency);
    let icon = entry.icon;
    let icon_for_edit = icon.clone();
    let color = entry.color;
    let color_for_edit = color.clone();

    let identity = view()
        .flex_grow(if compact { 0.0 } else { 1.0 })
        .flex_row()
        .items_center()
        .gap(px(10.0))
        .min_w(px(0.0))
        .child({
            // The tile the Accounts list draws, with the category's own icon.
            let tint = crate::theme::parse_hex(&color);
            view()
                .h(px(40.0))
                .w(px(40.0))
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .rounded(px(8.0))
                .bg(move || rgba((tint << 8) | 0x20))
                .child(crate::components::entity_icon::entity_icon(
                    &icon,
                    (tint << 8) | 0xff,
                    16.0,
                ))
        })
        .child(
            view()
                .flex_col()
                .min_w(px(0.0))
                .child(
                    text(name)
                        .text_size(px(14.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().foreground),
                )
                .child(
                    text(count)
                        .text_size(px(10.0))
                        .text_color(move || theme().muted_foreground),
                ),
        );

    let is_system = entry.is_system;
    let mut row = view()
        .w_full()
        .px(if compact { px(20.0) } else { px(24.0) })
        .py(px(16.0))
        // The system category has nothing to open: the cursor says so.
        .when(is_system, |row| row.cursor(Cursor::NotAllowed))
        .when(!is_system, |row| row.cursor_pointer())
        .on_press(move |_event: &PressEvent| {
            // The system category has no form: it is what everything falls
            // back to.
            if is_system {
                return;
            }
            // The category's own form, right here.
            let modal = crate::ui::modal_host();
            let name = name_for_edit.clone();
            let icon = icon_for_edit.clone();
            let color = color_for_edit.clone();
            crate::ui::run_in_shell(move || {
                crate::settings::open_category_editor(modal, id, name, icon, color);
            });
        })
        .border_b(px(1.0))
        .border_color(move || {
            if hovered.get() == Some(id) {
                theme().primary.opacity(0.2)
            } else {
                theme().border
            }
        })
        .bg(move || {
            if hovered.get() == Some(id) {
                theme().primary.opacity(0.05)
            } else {
                theme().card
            }
        })
        .on_mouse_enter(move |_: &MouseEvent| hovered.set(Some(id)))
        .on_mouse_leave(move |_: &MouseEvent| hovered.set(None));

    if compact {
        row = row.flex_col().child(identity).child(
            view()
                .w_full()
                .flex_row()
                .items_start()
                .gap(px(16.0))
                .mt(px(12.0))
                .child(
                    view()
                        .flex_grow(1.0)
                        .flex_col()
                        .items_start()
                        .child(compact_label("AMOUNT"))
                        .child(amount_value(amount, 1.0)),
                )
                .child(
                    view()
                        .flex_grow(1.0)
                        .flex_col()
                        .items_start()
                        .child(compact_label("PENDING"))
                        .child(amount_value(pending, 1.0)),
                ),
        );
        return row.into_element();
    }

    row.flex_row()
        .items_center()
        .child(identity)
        .child(
            view()
                .w(px(96.0))
                .items_end()
                .child(amount_value(amount, 0.0)),
        )
        .child(
            view()
                .w(px(96.0))
                .items_end()
                .child(amount_value(pending, 0.0)),
        )
        .into_element()
}

fn ledger_footer(
    title: &'static str,
    amount_label: &'static str,
    label: impl Fn() -> String + 'static,
    budget: impl Fn() -> rust_decimal::Decimal + 'static,
    pending: impl Fn() -> rust_decimal::Decimal + 'static,
    currency: &str,
    compact: bool,
) -> AnyElement {
    let currency = currency.to_string();
    let pending_currency = currency.clone();
    let heading = view()
        .flex_grow(1.0)
        .flex_col()
        .child(
            text(title)
                .text_size(px(12.0))
                .line_height(px(16.0))
                .letter_spacing(px(1.6))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme().muted_foreground),
        )
        .child(
            text(label)
                .text_size(px(12.0))
                .line_height(px(16.0))
                .text_color(move || theme().muted_foreground),
        );
    let mut footer = view()
        .w_full()
        .px(if compact { px(20.0) } else { px(24.0) })
        .py(px(15.0))
        .bg(move || theme().muted.opacity(0.3))
        .border_t(px(1.0))
        .border_color(move || theme().border);

    if compact {
        footer = footer.flex_col().child(heading).child(
            view()
                .w_full()
                .flex_row()
                .items_center()
                .gap(px(32.0))
                .mt(px(12.0))
                .child(
                    view()
                        .flex_col()
                        .items_start()
                        .child(compact_label(amount_label))
                        .child(amount_cell(
                            move || format_currency(budget(), &currency),
                            0.0,
                        )),
                )
                .child(
                    view()
                        .flex_col()
                        .items_start()
                        .child(compact_label("PENDING"))
                        .child(amount_cell(
                            move || format_currency(pending(), &pending_currency),
                            0.0,
                        )),
                ),
        );
        return footer.into_element();
    }

    footer
        .flex_row()
        .items_center()
        .child(heading)
        .child(
            view()
                .w(px(112.0))
                .items_end()
                .child(compact_label(amount_label))
                .child(amount_cell(
                    move || format_currency(budget(), &currency),
                    0.0,
                )),
        )
        .child(
            view()
                .w(px(96.0))
                .items_end()
                .child(compact_label("PENDING"))
                .child(amount_cell(
                    move || format_currency(pending(), &pending_currency),
                    0.0,
                )),
        )
        .into_element()
}

fn amount_value(amount: String, grow: f32) -> impl IntoElement {
    view().flex_grow(grow).items_start().child(
        text(move || {
            if crate::ui::privacy_active() {
                "••••".to_string()
            } else {
                amount.clone()
            }
        })
        .text_size(px(14.0))
        .line_height(px(20.0))
        .font_family(crate::theme::MONO)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(move || theme().foreground),
    )
}

fn amount_cell(amount: impl Fn() -> String + 'static, grow: f32) -> impl IntoElement {
    view().flex_grow(grow).items_end().child(
        text(move || {
            if crate::ui::privacy_active() {
                "••••".to_string()
            } else {
                amount()
            }
        })
        .text_size(px(16.0))
        .line_height(px(24.0))
        .font_family(crate::theme::MONO)
        .font_weight(FontWeight::BOLD)
        .text_color(move || theme().foreground),
    )
}

fn tab_fill(
    label: &'static str,
    active: impl Fn() -> bool + 'static,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let active = std::rc::Rc::new(active);
    let active_bg = active.clone();
    let active_text = active;
    button()
        .cursor_pointer()
        .cursor_pointer()
        .flex_grow(1.0)
        .basis(px(0.0))
        .items_center()
        .justify_center()
        .h(px(32.0))
        .rounded(px(6.0))
        .bg(move || {
            if active_bg() {
                theme().background
            } else {
                theme().muted.opacity(0.0)
            }
        })
        .on_press(on_press)
        .child(
            text(label)
                .text_size(px(14.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || {
                    if active_text() {
                        theme().foreground
                    } else {
                        theme().muted_foreground
                    }
                }),
        )
}

fn column_header_fixed(label: impl Fn() -> String + 'static, width: f32) -> impl IntoElement {
    view().w(px(width)).items_start().child(
        text(move || label())
            .text_size(px(10.0))
            .line_height(px(16.0))
            .letter_spacing(px(1.6))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(move || theme().muted_foreground),
    )
}

fn column_header(label: impl Fn() -> String + 'static, grow: f32) -> impl IntoElement {
    view().flex_grow(grow).items_start().child(
        text(move || label())
            .text_size(px(10.0))
            .line_height(px(16.0))
            .letter_spacing(px(1.6))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(move || theme().muted_foreground),
    )
}

fn loading_card() -> AnyElement {
    ui::surface()
        .p(px(32.0))
        .child(
            text("Loading your plan…")
                .text_size(px(14.0))
                .text_color(move || theme().muted_foreground),
        )
        .into_element()
}

fn error_screen(message: &str, data: Resource<DashboardData, String>) -> AnyElement {
    let message = message.to_string();
    ui::surface()
        .p(px(24.0))
        .gap(px(12.0))
        .child(
            text("The dashboard could not be loaded.")
                .text_size(px(15.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme().foreground),
        )
        .child(
            text(message)
                .text_size(px(13.0))
                .text_color(move || theme().destructive),
        )
        .child(
            button()
                .cursor_pointer()
                .cursor_pointer()
                .items_center()
                .justify_center()
                .h(px(34.0))
                .px(px(14.0))
                .rounded(px(7.0))
                .bg(move || theme().primary)
                .on_press(move || data.refetch())
                .child(
                    text("Try again")
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().primary_foreground),
                ),
        )
        .into_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn count_labels_use_the_singular_for_one() {
        assert_eq!(ui::count_label(1, "account", "accounts"), "1 account");
        assert_eq!(ui::count_label(2, "account", "accounts"), "2 accounts");
        assert_eq!(ui::count_label(0, "payment", "payments"), "0 payments");
    }
}
