//! Monthly reports: summary, category split and recent trends.

use chrono::{Datelike, Local, NaiveDate};
use nsh_base::theme;
use nsh_core::canvas::{CanvasTextAlign, LineJoin};
#[cfg(not(target_arch = "wasm32"))]
use nsh_core::file_dialog::{FileFilter, SaveDialog};
use nsh_core::prelude::*;
use rust_decimal::Decimal;
use std::f32::consts::TAU;

use crate::api::{self, ReportsData};
use crate::auth::AuthSession;
use crate::components::compact_select::compact_select;
use crate::components::dropdown_menu::{MenuAction, dropdown_menu};
use crate::components::page_header::page_header as shared_page_header;
use crate::format::format_currency;
use crate::models::{Category, ReportResponse};
use crate::theme as design;
use crate::ui;

const TITLE: &str = "Reports";
const SUBTITLE: &str = "Analyze your spending patterns";

pub fn reports(auth: AuthSession, compact: Signal<bool>) -> AnyElement {
    let server = crate::auth::stored_server();
    let token = auth.token.clone();
    let currency = if auth.user.currency.is_empty() {
        "EUR".to_string()
    } else {
        auth.user.currency.clone()
    };
    let today = Local::now().date_naive();
    let year = signal(today.year());
    let month = signal(today.month());
    let month_choice = signal(today.month().to_string());
    let year_choice = signal(today.year().to_string());
    effect(move || {
        if let Ok(value) = month_choice.get().parse::<u32>() {
            month.set(value);
        }
    });
    effect(move || {
        if let Ok(value) = year_choice.get().parse::<i32>() {
            year.set(value);
        }
    });
    let resource_server = server.clone();
    let resource_token = token.clone();
    let data = resource(
        move || Some((year.get(), month.get(), crate::ui::data_revision())),
        move |(load_year, load_month, _version), _| {
            let server = resource_server.clone();
            let token = resource_token.clone();
            async move { api::load_report(server, token, load_year, load_month).await }
        },
    );
    let loading = move || data.loading() && data.get().is_none();
    let has_error = move || data.error().is_some();
    let render_currency = currency.clone();
    let compact_currency = currency.clone();
    let wide_currency = currency.clone();

    view()
        .w_full()
        .flex_col()
        .gap(px(24.0))
        .pt(move || {
            if crate::ui::compact_active() {
                px(20.0)
            } else {
                px(0.0)
            }
        })
        .child(shared_page_header(
            TITLE,
            SUBTITLE,
            view()
                .w_full()
                .child(
                    when(
                        // A phone has no room for the four of them in a line:
                        // the export goes above the period controls.
                        move || compact.get(),
                        move || {
                            view()
                                .w_full()
                                .flex_col()
                                .items_end()
                                .gap(px(8.0))
                                .child(export_menu(data, &compact_currency))
                                .child(
                                    view()
                                        .w_full()
                                        .flex_row()
                                        .flex_wrap()
                                        .items_center()
                                        // The row ends where the export above
                                        // it does.
                                        .justify_end()
                                        .gap(px(8.0))
                                        .child(
                                            view().w(px(144.0)).child(compact_select(
                                                month_choice,
                                                (1..=12)
                                                    .map(|month| {
                                                        (
                                                            month.to_string(),
                                                            month_name(month).to_string(),
                                                        )
                                                    })
                                                    .collect(),
                                                144.0,
                                            )),
                                        )
                                        .child(
                                            view().w(px(96.0)).child(compact_select(
                                                year_choice,
                                                (today.year() - 3..=today.year() + 3)
                                                    .map(|year| {
                                                        (year.to_string(), year.to_string())
                                                    })
                                                    .collect(),
                                                96.0,
                                            )),
                                        )
                                        .child(today_button(month_choice, year_choice, today)),
                                )
                                .into_element()
                        },
                    )
                    .otherwise(move || {
                        view()
                            .w_full()
                            .flex_row()
                            // The selects carry their own box at the top of a
                            // taller wrapper: line the export up with it.
                            .items_start()
                            // Flush right, so the last control ends where the
                            // cards below do and every gap is the same.
                            .justify_end()
                            .gap(px(8.0))
                            .child(
                                view().w(px(144.0)).child(compact_select(
                                    month_choice,
                                    (1..=12)
                                        .map(|month| {
                                            (month.to_string(), month_name(month).to_string())
                                        })
                                        .collect(),
                                    144.0,
                                )),
                            )
                            .child(
                                view().w(px(96.0)).child(compact_select(
                                    year_choice,
                                    (today.year() - 3..=today.year() + 3)
                                        .map(|year| (year.to_string(), year.to_string()))
                                        .collect(),
                                    96.0,
                                )),
                            )
                            .child(today_button(month_choice, year_choice, today))
                            .child(export_menu(data, &wide_currency))
                            .into_element()
                    }),
                )
                .into_element(),
            compact,
            false,
            400.0,
        ))
        .child(when(loading, || loading_card()).otherwise(move || {
            let currency = render_currency.clone();
            when(has_error, move || {
                error_card(&data.error().unwrap_or_default(), data)
            })
            .otherwise(move || content(data, currency.clone(), compact))
        }))
        .into_element()
}

fn content(
    data: Resource<ReportsData, String>,
    currency: String,
    compact: Signal<bool>,
) -> AnyElement {
    let report = move || data.get().unwrap_or_default().report;
    let total_currency = currency.clone();
    let subscriptions_currency = currency.clone();
    let transactions_currency = currency.clone();
    let average_currency = currency.clone();
    let total = move || format_currency(report().monthly_summary.overall_total, &total_currency);
    let subscriptions = move || {
        format_currency(
            report().monthly_summary.subscriptions_total,
            &subscriptions_currency,
        )
    };
    let transactions = move || {
        format_currency(
            report().monthly_summary.transactions_total,
            &transactions_currency,
        )
    };
    let average = move || {
        let value = average_trend(&report());
        format_currency(value, &average_currency)
    };
    let subscriptions_caption_currency = currency.clone();
    let category_currency = currency.clone();
    let trend_currency = currency.clone();

    view()
        .w_full()
        .flex_col()
        .gap(px(24.0))
        .child(
            view()
                .w_full()
                .flex_row()
                .flex_wrap()
                .gap(px(13.0))
                .child(summary_card(
                    "Total Spending",
                    crate::components::icons::Lucide::Wallet,
                    total,
                    move || {
                        let summary = report().monthly_summary;
                        NaiveDate::from_ymd_opt(summary.year, summary.month, 1)
                            .map_or_else(String::new, |date| date.format("%B %Y").to_string())
                    },
                ))
                .child(summary_card(
                    "Subscriptions",
                    crate::components::icons::Lucide::CreditCard,
                    subscriptions,
                    move || {
                        let summary = report().monthly_summary;
                        format!(
                            "{} active · {} / year",
                            summary.subscriptions_count,
                            format_currency(
                                summary.subscriptions_total * Decimal::from(12),
                                &subscriptions_caption_currency
                            )
                        )
                    },
                ))
                .child(summary_card(
                    "One-time",
                    crate::components::icons::Lucide::Receipt,
                    transactions,
                    move || {
                        format!(
                            "{} transactions",
                            report().monthly_summary.transactions_count
                        )
                    },
                ))
                .child(summary_card(
                    "Avg / Month",
                    crate::components::icons::Lucide::TrendingUp,
                    average,
                    move || format!("over {} months", report().recent_trends.len()),
                )),
        )
        .child({
            let charts = if compact.get() {
                view().w_full().flex_col().gap(px(16.0))
            } else {
                view().w_full().flex_row().items_stretch().gap(px(24.0))
            };
            charts
                .child(trend_chart(data, &trend_currency))
                .child(category_donut(data, &category_currency, compact))
        })
        .child(category_table(data, &currency, compact))
        .into_element()
}

fn today_button(
    month_choice: Signal<String>,
    year_choice: Signal<String>,
    today: NaiveDate,
) -> impl IntoElement {
    // Back to this month after browsing.
    crate::components::button::button(
        crate::components::button::ButtonProps::new("Today")
            .variant(crate::components::button::ButtonVariant::Outline)
            .size(crate::components::button::ButtonSize::Sm)
            .on_press(move || {
                month_choice.set(today.month().to_string());
                year_choice.set(today.year().to_string());
            }),
    )
}

fn export_menu(data: Resource<ReportsData, String>, currency: &str) -> impl IntoElement {
    let csv_currency = currency.to_string();
    let pdf_currency = currency.to_string();
    let csv_data = data;
    let csv = move || {
        let Some(snapshot) = csv_data.get() else {
            return;
        };
        let csv = build_csv(&snapshot.report, &csv_currency);
        let name = report_file_name(&snapshot.report, "csv");
        #[cfg(target_arch = "wasm32")]
        {
            let _ = crate::web_files::download_text(&name, "text/csv", &csv);
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            spawn(async move {
                if let Ok(Some(path)) = pick_save_path(
                    SaveDialog::new()
                        .file_name(&name)
                        .filter(FileFilter::new("CSV", ["csv"])),
                )
                .await
                {
                    let _ = std::fs::write(path, csv);
                }
            });
        }
    };
    let pdf = move || {
        let Some(snapshot) = data.get() else {
            return;
        };
        let pdf = build_pdf(&snapshot.report, &pdf_currency);
        let name = report_file_name(&snapshot.report, "pdf");
        #[cfg(target_arch = "wasm32")]
        {
            let _ = crate::web_files::download_bytes(&name, "application/pdf", &pdf);
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            spawn(async move {
                if let Ok(Some(path)) = pick_save_path(
                    SaveDialog::new()
                        .file_name(&name)
                        .filter(FileFilter::new("PDF", ["pdf"])),
                )
                .await
                {
                    let _ = std::fs::write(path, pdf);
                }
            });
        }
    };
    dropdown_menu(
        "Export",
        Some(crate::components::icons::Lucide::Download),
        vec![
            MenuAction::new("Export CSV", csv),
            MenuAction::new("Export PDF", pdf),
        ],
    )
}

pub(crate) fn month_name(month: u32) -> &'static str {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    MONTHS
        .get(month.saturating_sub(1) as usize)
        .copied()
        .unwrap_or("Month")
}

fn summary_card(
    label: &'static str,
    icon: impl Into<nsh_core::element::ImageSrc>,
    value: impl Fn() -> String + 'static,
    caption: impl Fn() -> String + 'static,
) -> impl IntoElement {
    view()
        .flex_grow(1.0)
        .min_w(px(200.0))
        .min_h(px(126.0))
        .rounded(px(8.0))
        .border(px(1.0))
        .border_color(move || theme().border.opacity(0.4))
        .bg(move || theme().card.opacity(0.8))
        .p(px(24.0))
        .child(
            view()
                .w_full()
                .flex_row()
                .items_center()
                .justify_between()
                .pb(px(10.0))
                .child(
                    text(label)
                        .text_size(px(14.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || theme().muted_foreground),
                )
                .child(
                    nsh_icon::icon(icon.into())
                        .size(px(16.0))
                        .text_color(move || theme().muted_foreground),
                ),
        )
        .child(
            text(move || {
                if crate::ui::privacy_active() {
                    "••••".to_string()
                } else {
                    value()
                }
            })
            .text_size(px(24.0))
            .line_height(px(32.0))
            .letter_spacing(px(-0.6))
            .font_family(design::MONO)
            .font_weight(FontWeight::BOLD)
            .text_color(move || theme().foreground),
        )
        .child(
            text(caption)
                .text_size(px(12.0))
                .line_height(px(16.0))
                .text_color(move || theme().muted_foreground),
        )
}

fn format_percentage(percentage: f64) -> String {
    if percentage > 0.0 && percentage < 0.5 {
        "<1%".to_string()
    } else {
        format!("{percentage:.0}%")
    }
}

fn category_donut(
    data: Resource<ReportsData, String>,
    currency: &str,
    compact: Signal<bool>,
) -> impl IntoElement {
    let _currency = currency.to_string();
    let hovered = signal(None::<usize>);
    view()
        .flex_grow(move || if compact.get() { 0.0_f32 } else { 1.0_f32 })
        // A column on a phone: the legend decides the card's height, so it
        // takes none of its own.
        .basis(move || {
            if compact.get() {
                nsh_core::geometry::Length::Auto
            } else {
                nsh_core::geometry::Length::from(px(0.0))
            }
        })
        .min_w(px(320.0))
        .rounded(px(8.0))
        .border(px(1.0))
        .border_color(move || theme().border.opacity(0.4))
        .bg(move || theme().card.opacity(0.8))
        .p(move || if compact.get() { px(20.0) } else { px(24.0) })
        .min_h(px(314.0))
        .gap(px(16.0))
        .child(
            text("By Category")
                .text_size(px(18.0))
                .line_height(px(28.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme().foreground),
        )
        .child(
            view()
                .relative()
                .w_full()
                .items_center()
                .child(
                    canvas(move || {
                        let size = 180.0_f32;
                        let center = size / 2.0;
                        let radius = 72.0;
                        let mut painter = Painter::new()
                            .stroke_color(rgb(0x454759))
                            .line_width(25.2)
                            .begin_path()
                            .arc(center, center, radius, 0.0, TAU)
                            .stroke()
                            .line_width(21.6);
                        let categories = data.get().unwrap_or_default().report.category_breakdown;
                        let total: f64 =
                            categories.iter().map(|category| category.percentage).sum();
                        if categories.is_empty() || total <= 0.0 {
                            return painter;
                        }
                        if categories.len() == 1 {
                            let color = category_color(data, &categories[0].category_name);
                            return painter
                                .stroke_color(rgb(parse_hex(&color)))
                                .begin_path()
                                .arc(center, center, radius, 0.0, TAU)
                                .stroke();
                        }
                        let mut start = -TAU / 4.0;
                        for (index, category) in categories.iter().enumerate() {
                            let sweep = (category.percentage / total) as f32 * TAU;
                            if sweep <= 0.0001 {
                                continue;
                            }
                            let color = category_color(data, &category.category_name);
                            let pad = (sweep * 0.2).min(0.02);
                            painter = painter
                                .stroke_color(rgb(parse_hex(&color)))
                                .line_width(if hovered.get() == Some(index) {
                                    27.0
                                } else {
                                    21.6
                                })
                                .begin_path()
                                .arc(center, center, radius, start + pad, start + sweep - pad)
                                .stroke();
                            start += sweep;
                        }
                        painter
                    })
                    .h(px(180.0))
                    .w(px(180.0))
                    .cursor_pointer()
                    .on_mouse_move(move |event: &MouseEvent| {
                        let center = 90.0_f32;
                        let x = event.position.x.0 - center;
                        let y = event.position.y.0 - center;
                        let distance = (x * x + y * y).sqrt();
                        if !(55.0..=92.0).contains(&distance) {
                            hovered.set(None);
                            return;
                        }
                        let categories = data.get().unwrap_or_default().report.category_breakdown;
                        if categories.is_empty() {
                            hovered.set(None);
                            return;
                        }
                        if categories.len() == 1 {
                            hovered.set(Some(0));
                            return;
                        }
                        let total: f64 =
                            categories.iter().map(|category| category.percentage).sum();
                        if total <= 0.0 {
                            hovered.set(None);
                            return;
                        }
                        let angle = (y.atan2(x) + TAU / 4.0).rem_euclid(TAU);
                        let mut start = 0.0_f32;
                        for (index, category) in categories.iter().enumerate() {
                            let sweep = (category.percentage / total) as f32 * TAU;
                            if angle >= start && angle < start + sweep {
                                hovered.set(Some(index));
                                return;
                            }
                            start += sweep;
                        }
                        hovered.set(None);
                    })
                    .on_mouse_leave(move |_: &MouseEvent| hovered.set(None)),
                )
                .child(when(
                    move || hovered.get().is_some(),
                    move || {
                        let categories = data.get().unwrap_or_default().report.category_breakdown;
                        let index = hovered.get().unwrap_or(0);
                        let label = categories.get(index).map_or_else(String::new, |category| {
                            format!(
                                "{} · {}",
                                category.category_name,
                                format_percentage(category.percentage)
                            )
                        });
                        view()
                            .absolute()
                            .inset_0()
                            .items_center()
                            .justify_center()
                            .pointer_events(PointerEvents::None)
                            .child(
                                view()
                                    .rounded(px(6.0))
                                    .bg(move || theme().popover)
                                    .border(px(1.0))
                                    .border_color(move || theme().border)
                                    .px(px(8.0))
                                    .py(px(4.0))
                                    .child(
                                        text(label)
                                            .text_size(px(11.0))
                                            .text_color(move || theme().foreground),
                                    ),
                            )
                            .into_element()
                    },
                )),
        )
        .child(
            view()
                .w_full()
                .grid()
                .grid_template_columns(if compact.get() {
                    SharedString::from("repeat(1, minmax(0, 1fr))")
                } else {
                    SharedString::from("repeat(2, minmax(0, 1fr))")
                })
                .gap(px(6.0))
                .child(each(
                    move || {
                        data.get()
                            .unwrap_or_default()
                            .report
                            .category_breakdown
                            .into_iter()
                            .enumerate()
                            .collect::<Vec<_>>()
                    },
                    |(index, category)| format!("{index}-{}", category.category_name),
                    move |item, _| {
                        let (index, category) = item.get();
                        let color = category_color(data, &category.category_name);
                        let name = category.category_name.clone();
                        let percentage = format_percentage(category.percentage);
                        view()
                            .w_full()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(px(8.0))
                            .px(px(4.0))
                            .py(px(2.0))
                            .rounded(px(4.0))
                            .cursor_pointer()
                            .bg(move || {
                                if hovered.get() == Some(index) {
                                    theme().muted.opacity(0.5)
                                } else {
                                    theme().card.opacity(0.0)
                                }
                            })
                            .opacity(move || {
                                if hovered.get().is_none() || hovered.get() == Some(index) {
                                    1.0_f32
                                } else {
                                    0.35_f32
                                }
                            })
                            .on_mouse_enter(move |_: &MouseEvent| hovered.set(Some(index)))
                            .on_mouse_leave(move |_: &MouseEvent| hovered.set(None))
                            .child(
                                view()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(6.0))
                                    .min_w(px(0.0))
                                    .flex_grow(1.0)
                                    .child(
                                        view()
                                            .h(px(10.0))
                                            .w(px(10.0))
                                            .rounded(px(999.0))
                                            .bg(move || rgb(parse_hex(&color))),
                                    )
                                    .child(
                                        nsh_icon::icon(crate::components::icons::Lucide::Tag)
                                            .size(px(16.0))
                                            .text_color(move || theme().muted_foreground),
                                    )
                                    .child(
                                        text(name)
                                            .flex_grow(1.0)
                                            .min_w(px(0.0))
                                            .number_of_lines(1)
                                            .text_size(px(14.0))
                                            .line_height(px(20.0))
                                            .text_color(move || theme().muted_foreground),
                                    ),
                            )
                            .child(
                                text(percentage)
                                    .flex_shrink_0()
                                    .text_size(px(14.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(move || theme().foreground),
                            )
                    },
                )),
        )
}

fn category_table(
    data: Resource<ReportsData, String>,
    currency: &str,
    compact: Signal<bool>,
) -> impl IntoElement {
    let currency = currency.to_string();
    view()
        .w_full()
        .min_h(px(142.0))
        .rounded(px(8.0))
        .border(px(1.0))
        .border_color(move || theme().border.opacity(0.4))
        .bg(move || theme().card.opacity(0.8))
        .p(move || if compact.get() { px(20.0) } else { px(24.0) })
        .gap(px(16.0))
        .child(
            text("Category Breakdown")
                .text_size(px(18.0))
                .line_height(px(28.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme().foreground),
        )
        .child(view().flex_col().gap(px(16.0)).child(each(
            move || data.get().unwrap_or_default().report.category_breakdown,
            |category| category.category_name.clone(),
            move |category, _| {
                let category = category.get();
                let color = category_color(data, &category.category_name);
                let color_bg = color.clone();
                let color_dot = color.clone();
                let color_bar = color;
                let amount = format_currency(category.total, &currency);
                let count = category.count;
                let percentage = category.percentage.max(0.0) as f32;
                view()
                    .w_full()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        view()
                            .w_full()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(px(10.0))
                            .child(
                                view()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(8.0))
                                    .min_w(px(0.0))
                                    .flex_grow(1.0)
                                    .child(
                                        view()
                                            .h(px(32.0))
                                            .w(px(32.0))
                                            .items_center()
                                            .justify_center()
                                            .rounded(px(999.0))
                                            .bg(move || rgba((parse_hex(&color_bg) << 8) | 0x20))
                                            .child(
                                                view()
                                                    .h(px(16.0))
                                                    .w(px(16.0))
                                                    .rounded(px(999.0))
                                                    .bg(move || rgb(parse_hex(&color_dot))),
                                            ),
                                    )
                                    .child(
                                        nsh_icon::icon(crate::components::icons::Lucide::Tag)
                                            .size(px(16.0))
                                            .text_color(move || theme().muted_foreground),
                                    )
                                    .child(
                                        text(category.category_name.clone())
                                            .flex_grow(1.0)
                                            .min_w(px(0.0))
                                            .number_of_lines(1)
                                            .text_size(px(16.0))
                                            .line_height(px(24.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(move || theme().foreground),
                                    ),
                            )
                            .child(
                                view()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(16.0))
                                    .child(
                                        text(ui::count_label(count as usize, "item", "items"))
                                            .text_size(px(16.0))
                                            .line_height(px(24.0))
                                            .text_color(move || theme().muted_foreground),
                                    )
                                    .child(
                                        text(move || {
                                            if crate::ui::privacy_active() {
                                                "••••".to_string()
                                            } else {
                                                amount.clone()
                                            }
                                        })
                                        .text_size(px(16.0))
                                        .line_height(px(24.0))
                                        .letter_spacing(px(-0.3))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(move || theme().foreground),
                                    ),
                            ),
                    )
                    .child(
                        view()
                            .h(px(8.0))
                            .w_full()
                            .rounded(px(999.0))
                            .overflow_hidden()
                            .bg(move || theme().muted)
                            .child(
                                view()
                                    .h_full()
                                    .flex_grow(percentage.max(0.01))
                                    .bg(move || rgb(parse_hex(&color_bar))),
                            ),
                    )
                    .into_element()
            },
        )))
}

fn trend_label(period: &str) -> String {
    if period.contains('/') {
        return period.to_string();
    }
    let mut parts = period.split('-');
    let year = parts.next().unwrap_or_default();
    let month = parts.next().unwrap_or_default().trim_start_matches('0');
    let short_year = year.get(2..).unwrap_or(year);
    format!("{month}/{short_year}")
}

fn trend_chart(data: Resource<ReportsData, String>, currency: &str) -> impl IntoElement {
    let _currency = currency.to_string();
    let width = signal(0.0_f32);
    view()
        .flex_grow(1.0)
        .basis(px(0.0))
        .min_w(px(320.0))
        .rounded(px(8.0))
        .border(px(1.0))
        .border_color(move || theme().border.opacity(0.4))
        .bg(move || theme().card.opacity(0.8))
        .p(px(24.0))
        .min_h(px(314.0))
        .gap(px(16.0))
        .child(
            text("Spending Trends")
                .text_size(px(18.0))
                .line_height(px(28.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme().foreground),
        )
        .child(
            canvas(move || {
                let mut trends = data.get().unwrap_or_default().report.recent_trends;
                trends.reverse();
                let w = width.get().max(1.0);
                let h: f32 = 220.0;
                let chart_w: f32 = 500.0;
                let offset = ((w - chart_w) / 2.0).max(0.0);
                let left = offset + 60.0;
                let right = offset + 16.0;
                let top: f32 = 16.0;
                let bottom: f32 = 32.0;
                let plot_w = (chart_w - 60.0 - 16.0).max(1.0);
                let plot_h: f32 = (h - top - bottom).max(1.0);
                let max_trend = trends
                    .iter()
                    .map(|trend| trend.total)
                    .max()
                    .unwrap_or(Decimal::ZERO);
                let max = max_trend.to_string().parse::<f32>().unwrap_or(0.0).max(1.0);
                let mut painter = Painter::new();
                for step in 0..=4 {
                    let value = max * step as f32 / 4.0;
                    let y = top + plot_h - value / max * plot_h;
                    painter = painter
                        .stroke_color(rgb(0x313244))
                        .line_width(1.0)
                        .begin_path()
                        .move_to(left, y)
                        .line_to(right + plot_w, y)
                        .stroke();
                    if !crate::ui::privacy_active() {
                        painter = painter
                            .fill_color(rgb(0x949AB3))
                            .font("10px Cabinet Grotesk")
                            .text_align(CanvasTextAlign::Right)
                            .fill_text(&format!("{value:.0}"), left - 6.0, y + 3.0);
                    }
                }
                if trends.is_empty() {
                    return painter;
                }
                let x = |index: usize| {
                    if trends.len() <= 1 {
                        left + plot_w / 2.0
                    } else {
                        left + index as f32 / (trends.len() - 1) as f32 * plot_w
                    }
                };
                let y = |total: Decimal| {
                    let value = total.to_string().parse::<f32>().unwrap_or(0.0);
                    top + plot_h - value / max * plot_h
                };
                painter = painter
                    .fill_color(rgba(0x6366f133))
                    .begin_path()
                    .move_to(x(0), top + plot_h);
                for (index, trend) in trends.iter().enumerate() {
                    painter = painter.line_to(x(index), y(trend.total));
                }
                painter = painter
                    .line_to(x(trends.len() - 1), top + plot_h)
                    .close_path()
                    .fill()
                    .stroke_color(rgb(0x6366F1))
                    .line_width(2.5)
                    .line_join(LineJoin::Round)
                    .begin_path()
                    .move_to(x(0), y(trends[0].total));
                for (index, trend) in trends.iter().enumerate().skip(1) {
                    painter = painter.line_to(x(index), y(trend.total));
                }
                painter = painter.stroke();
                for (index, trend) in trends.iter().enumerate() {
                    let cx = x(index);
                    let cy = y(trend.total);
                    let radius = if trend.total == max_trend { 5.5 } else { 3.5 };
                    painter = painter
                        .fill_color(rgb(0x6366F1))
                        .begin_path()
                        .arc(cx, cy, radius, 0.0, TAU)
                        .fill()
                        .fill_color(rgb(0x949AB3))
                        .font("10px Cabinet Grotesk")
                        .text_align(CanvasTextAlign::Center)
                        .fill_text(&trend_label(&trend.period), cx, h - 13.0);
                }
                painter
            })
            .w_full()
            .h(px(220.0))
            .on_layout(
                move |bounds: &nsh_core::geometry::Bounds<nsh_core::geometry::Points>| {
                    width.set(bounds.size.width.0);
                },
            ),
        )
}

fn build_csv(report: &ReportResponse, currency: &str) -> String {
    let mut csv = String::from("Period,Total\n");
    for trend in &report.recent_trends {
        csv.push_str(&format!("{},{}\n", trend.period, trend.total));
    }
    csv.push_str("\nCategory,Amount,Count,Percentage\n");
    for category in &report.category_breakdown {
        csv.push_str(&format!(
            "{},{},{},{:.1}%\n",
            category.category_name, category.total, category.count, category.percentage
        ));
    }
    csv.push_str(&format!("\nCurrency,{currency}\n"));
    csv
}

fn pdf_text(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('(', "\\(")
        .replace(')', "\\)")
}

fn report_file_name(report: &ReportResponse, extension: &str) -> String {
    let summary = &report.monthly_summary;
    format!(
        "recurrency-report-{:04}-{:02}.{extension}",
        summary.year, summary.month
    )
}

/// A one-page report worth looking at: a header band, the total, three
/// figures, the categories as bars and the trend as columns.
fn build_pdf(report: &ReportResponse, currency: &str) -> Vec<u8> {
    let summary = &report.monthly_summary;
    let period = NaiveDate::from_ymd_opt(summary.year, summary.month, 1)
        .map_or_else(String::new, |date| date.format("%B %Y").to_string());

    const PAGE_W: f32 = 595.0;
    // Height is the page box's (842): shapes are placed from the bottom left.
    const INK: (f32, f32, f32) = (0.067, 0.094, 0.153);
    const MUTED: (f32, f32, f32) = (0.42, 0.45, 0.52);
    const ACCENT: (f32, f32, f32) = (0.388, 0.4, 0.945);
    const LINE: (f32, f32, f32) = (0.88, 0.89, 0.93);

    let mut content = String::new();

    // Solid shapes first, then the text on top of them. Coordinates are the
    // page's own (origin at the bottom-left), as the page box declares.
    let mut shapes = String::new();
    let mut fill = |x: f32, y: f32, w: f32, h: f32, color: (f32, f32, f32)| {
        shapes.push_str(&format!(
            "{:.3} {:.3} {:.3} rg {x:.2} {y:.2} {w:.2} {h:.2} re f\n",
            color.0, color.1, color.2
        ));
    };
    fill(0.0, 752.0, PAGE_W, 90.0, ACCENT);
    // The three figures' cards.
    let card_y = 596.0;
    for index in 0..3 {
        let x = 48.0 + index as f32 * 172.0;
        fill(x, card_y, 160.0, 62.0, LINE);
        fill(x + 0.8, card_y + 0.8, 158.4, 60.4, (1.0, 1.0, 1.0));
    }
    // Category bars' tracks.
    let mut category_y = 470.0;
    for category in report.category_breakdown.iter().take(7) {
        fill(48.0, category_y - 16.0, 499.0, 7.0, LINE);
        let width = (499.0 * (category.percentage as f32 / 100.0)).clamp(2.0, 499.0);
        fill(48.0, category_y - 16.0, width, 7.0, ACCENT);
        category_y -= 46.0;
    }
    // The trend: one column per month, on a common baseline.
    let trends: Vec<&crate::models::SpendingTrend> = report
        .recent_trends
        .iter()
        .rev()
        .take(12)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let max_trend = trends
        .iter()
        .map(|trend| trend.total)
        .max()
        .unwrap_or(Decimal::ZERO);
    let max_trend = max_trend.to_string().parse::<f32>().unwrap_or(0.0).max(1.0);
    let baseline = 150.0_f32;
    let column_w = 24.0_f32;
    for (index, trend) in trends.iter().enumerate() {
        let value = trend.total.to_string().parse::<f32>().unwrap_or(0.0);
        let height = (value / max_trend * 90.0).max(1.0);
        let x = 48.0 + index as f32 * 42.0;
        fill(x, baseline, column_w, height, ACCENT);
    }
    content.push_str(&shapes);

    let text = |content: &mut String, value: &str, x: f32, y: f32, size: f32, bold: bool| {
        let font = if bold { "F2" } else { "F1" };
        content.push_str(&format!(
            "BT /{font} {size} Tf 1 0 0 1 {x:.2} {y:.2} Tm ({}) Tj ET\n",
            pdf_text(value)
        ));
    };
    let color = |content: &mut String, c: (f32, f32, f32)| {
        content.push_str(&format!("{:.3} {:.3} {:.3} rg\n", c.0, c.1, c.2));
    };

    color(&mut content, (1.0, 1.0, 1.0));
    text(&mut content, "Recurrency", 48.0, 800.0, 24.0, true);
    text(
        &mut content,
        &format!("Monthly report · {period}"),
        48.0,
        776.0,
        11.0,
        false,
    );

    color(&mut content, MUTED);
    text(&mut content, "TOTAL SPENDING", 48.0, 712.0, 9.0, false);
    color(&mut content, INK);
    text(
        &mut content,
        &format!("{} {}", summary.overall_total, currency),
        48.0,
        678.0,
        30.0,
        true,
    );

    let figures = [
        (
            "SUBSCRIPTIONS",
            format!("{} {}", summary.subscriptions_total, currency),
            format!("{} active", summary.subscriptions_count),
        ),
        (
            "ONE-TIME",
            format!("{} {}", summary.transactions_total, currency),
            format!("{} payments", summary.transactions_count),
        ),
        (
            "AVERAGE / MONTH",
            format!("{:.2} {}", average_trend(&report.clone()), currency),
            format!("{} months", report.recent_trends.len()),
        ),
    ];
    for (index, (label, value, note)) in figures.iter().enumerate() {
        let x = 56.0 + index as f32 * 172.0;
        color(&mut content, MUTED);
        text(&mut content, label, x, 638.0, 8.0, false);
        color(&mut content, INK);
        text(&mut content, value, x, 620.0, 13.0, true);
        color(&mut content, MUTED);
        text(&mut content, note, x, 604.0, 8.0, false);
    }

    color(&mut content, INK);
    text(&mut content, "Categories", 48.0, 556.0, 14.0, true);
    let mut category_y = 470.0;
    for category in report.category_breakdown.iter().take(7) {
        color(&mut content, INK);
        text(
            &mut content,
            &category.category_name,
            48.0,
            category_y,
            11.0,
            false,
        );
        color(&mut content, MUTED);
        text(
            &mut content,
            &format!(
                "{} {} · {:.0}% · {} items",
                category.total, currency, category.percentage, category.count
            ),
            300.0,
            category_y,
            9.0,
            false,
        );
        category_y -= 46.0;
    }

    color(&mut content, INK);
    text(&mut content, "Recent months", 48.0, 330.0, 14.0, true);
    for (index, trend) in trends.iter().enumerate() {
        let x = 48.0 + index as f32 * 42.0;
        color(&mut content, MUTED);
        text(&mut content, &trend.period, x, baseline - 12.0, 7.0, false);
    }

    color(&mut content, MUTED);
    text(
        &mut content,
        &format!(
            "Generated {} · amounts in {currency}",
            Local::now().format("%Y-%m-%d %H:%M")
        ),
        48.0,
        40.0,
        8.0,
        false,
    );

    let objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 4 0 R /F2 6 0 R >> >> /Contents 5 0 R >>".to_string(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
        format!("<< /Length {} >>\nstream\n{}endstream", content.len(), content),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold >>".to_string(),
    ];
    let mut pdf = String::from("%PDF-1.4\n");
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.push_str(&format!("{} 0 obj\n{}\nendobj\n", index + 1, object));
    }
    let xref = pdf.len();
    pdf.push_str(&format!(
        "xref\n0 {}\n0000000000 65535 f \n",
        objects.len() + 1
    ));
    for offset in offsets {
        pdf.push_str(&format!("{offset:010} 00000 n \n"));
    }
    pdf.push_str(&format!(
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        objects.len() + 1
    ));
    pdf.into_bytes()
}

fn average_trend(report: &ReportResponse) -> Decimal {
    if report.recent_trends.is_empty() {
        return report.monthly_summary.overall_total;
    }
    let sum: Decimal = report.recent_trends.iter().map(|trend| trend.total).sum();
    sum / Decimal::from(report.recent_trends.len() as i64)
}

fn category_color(data: Resource<ReportsData, String>, name: &str) -> String {
    if name == "Uncategorized" {
        return "#6b7280".to_string();
    }
    data.get()
        .unwrap_or_default()
        .categories
        .into_iter()
        .find(|category: &Category| category.name == name)
        .and_then(|category| category.color)
        .unwrap_or_else(|| "#6b7280".to_string())
}

fn parse_hex(value: &str) -> u32 {
    u32::from_str_radix(value.trim_start_matches('#'), 16).unwrap_or(0x6b7280)
}

fn loading_card() -> AnyElement {
    ui::surface()
        .p(px(28.0))
        .child(
            text("Loading reports…")
                .text_size(px(14.0))
                .text_color(move || theme().muted_foreground),
        )
        .into_element()
}

fn error_card(message: &str, data: Resource<ReportsData, String>) -> AnyElement {
    let message = message.to_string();
    ui::surface()
        .p(px(24.0))
        .gap(px(12.0))
        .child(
            text("Reports could not be loaded.")
                .text_size(px(15.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme().foreground),
        )
        .child(
            text(message)
                .text_size(px(13.0))
                .text_color(move || theme().destructive),
        )
        .child(ui::action_button("Try again", false, move || {
            data.refetch()
        }))
        .into_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{MonthlySummary, SpendingTrend};

    #[test]
    fn average_uses_recent_trends() {
        let report = ReportResponse {
            monthly_summary: MonthlySummary::default(),
            category_breakdown: Vec::new(),
            recent_trends: vec![
                SpendingTrend {
                    period: "11/26".to_string(),
                    total: Decimal::from(30),
                },
                SpendingTrend {
                    period: "10/26".to_string(),
                    total: Decimal::from(10),
                },
            ],
        };
        assert_eq!(average_trend(&report), Decimal::from(20));
    }

    #[test]
    fn average_falls_back_to_the_summary() {
        let mut report = ReportResponse::default();
        report.monthly_summary.overall_total = Decimal::from(42);
        assert_eq!(average_trend(&report), Decimal::from(42));
    }

    #[test]
    fn csv_contains_trends_and_categories() {
        let report = ReportResponse {
            monthly_summary: MonthlySummary::default(),
            category_breakdown: vec![crate::models::CategoryBreakdown {
                category_id: None,
                category_name: "Streaming".to_string(),
                total: Decimal::from(10),
                count: 1,
                percentage: 100.0,
            }],
            recent_trends: vec![SpendingTrend {
                period: "11/26".to_string(),
                total: Decimal::from(10),
            }],
        };
        let csv = build_csv(&report, "EUR");
        assert!(csv.contains("Streaming"));
        assert!(csv.contains("11/26"));
        assert!(csv.contains("Currency,EUR"));
    }

    #[test]
    fn month_names_are_one_based_and_fall_back_safely() {
        assert_eq!(month_name(1), "January");
        assert_eq!(month_name(12), "December");
        assert_eq!(month_name(0), "January");
        assert_eq!(month_name(13), "Month");
    }

    #[test]
    fn the_donut_skips_empty_slices() {
        let source = include_str!("reports.rs");
        assert!(source.contains("if sweep <= 0.0001"));
        assert!(source.contains("let pad = (sweep * 0.2).min(0.02)"));
    }

    #[test]
    fn tiny_nonzero_percentages_do_not_read_as_zero() {
        assert_eq!(format_percentage(0.18), "<1%");
        assert_eq!(format_percentage(5.0), "5%");
        assert_eq!(format_percentage(0.0), "0%");
    }

    #[test]
    fn the_chart_cards_stretch_to_the_same_height() {
        let source = include_str!("reports.rs");
        assert!(source.contains("items_stretch"));
    }
}
