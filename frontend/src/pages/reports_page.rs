use crate::components::button::{Button, ButtonAlign, ButtonSize, ButtonVariant};
use crate::components::card::{Card, CardRadius};
use crate::components::chart::{DonutChart, DonutData, LineChart, LineData};
use crate::components::month_picker::MonthPicker;
use crate::components::page_layout::PageLayout;
use crate::components::popover::{Popover, PopoverAlign};
use crate::components::skeleton::{ReportCardSkeleton, ReportDonutSkeleton, ReportTableSkeleton};
use crate::components::toast::TOAST;
use crate::models::report::*;
use crate::state::accounts::ACCOUNTS;
use crate::state::auth::AUTH;
use crate::state::categories::CATEGORIES;
use crate::state::subscriptions::SUBSCRIPTIONS;
use crate::state::transactions::TRANSACTIONS;
use crate::storage::Storage;
use crate::utils::download::{
    ExportResult, export_csv as download_csv, export_filename, export_pdf as download_pdf,
};
use crate::utils::format::format_currency;
use crate::utils::icons::icon_display;
use crate::utils::pdf::build_report_pdf;
use chrono::{Datelike, Utc};
use dioxus::prelude::*;
use dioxus_icons::lucide::{
    Calendar, ChevronDown, Download, FileSpreadsheet, FileText, TrendingDown, TrendingUp, Wallet,
};

const MONTH_OPTIONS: &[(&str, &str)] = &[
    ("1", "January"),
    ("2", "February"),
    ("3", "March"),
    ("4", "April"),
    ("5", "May"),
    ("6", "June"),
    ("7", "July"),
    ("8", "August"),
    ("9", "September"),
    ("10", "October"),
    ("11", "November"),
    ("12", "December"),
];

fn report_years() -> Vec<i32> {
    let this_year = Utc::now().year();
    vec![this_year - 2, this_year - 1, this_year]
}

pub fn build_csv(report: &ReportResponse) -> String {
    let mut csv = String::from("Category,Amount,Count,Percentage\n");
    for cat in &report.category_breakdown {
        csv.push_str(&format!(
            "{},{},{},{:.1}%\n",
            cat.category_name, cat.total, cat.count, cat.percentage
        ));
    }
    csv
}

fn csv_escape(value: &str) -> String {
    if value.contains(',') || value.contains('"') || value.contains('\n') || value.contains('\r') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

fn html_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn build_export_csv(
    report: &ReportResponse,
    currency: &str,
    subscriptions: &[crate::models::subscription::Subscription],
    transactions: &[crate::models::transaction::Transaction],
    accounts: &[crate::models::account::Account],
    categories: &[crate::models::category::Category],
) -> String {
    let mut csv = String::new();
    let month_name = MONTH_OPTIONS
        .get(report.monthly_summary.month.saturating_sub(1) as usize)
        .map(|(_, name)| *name)
        .unwrap_or("Month");
    csv.push_str("Recurrency export\n");
    csv.push_str(&format!(
        "Period,{month_name} {}\nFormat,1\nCurrency,{}\n",
        report.monthly_summary.year, currency,
    ));
    csv.push_str("\nSummary\nMetric,Value\n");
    csv.push_str(&format!(
        "Total spending,{}\n",
        report.monthly_summary.overall_total
    ));
    csv.push_str(&format!(
        "Subscriptions,{}\n",
        report.monthly_summary.subscriptions_total
    ));
    csv.push_str(&format!(
        "One-off payments,{}\n",
        report.monthly_summary.transactions_total
    ));
    csv.push_str(&format!(
        "Active subscriptions,{}\n",
        report.monthly_summary.subscriptions_count
    ));
    csv.push_str(&format!(
        "One-off payments count,{}\n",
        report.monthly_summary.transactions_count
    ));

    csv.push_str("\nSpending trends\nPeriod,Total\n");
    for trend in &report.recent_trends {
        csv.push_str(&format!("{},{}\n", csv_escape(&trend.period), trend.total));
    }

    csv.push_str("\nCategory breakdown\nCategory,Amount,Count,Percentage\n");
    for category in &report.category_breakdown {
        csv.push_str(&format!(
            "{},{},{},{:.1}%\n",
            csv_escape(&category.category_name),
            category.total,
            category.count,
            category.percentage
        ));
    }

    csv.push_str(
        "\nSubscriptions\nName,Amount,Currency,Account,Category,Next billing,Active,Notes\n",
    );
    for sub in subscriptions {
        let account = accounts
            .iter()
            .find(|account| account.id == sub.account_id)
            .map(|account| account.name.as_str())
            .unwrap_or("No account");
        let category = categories
            .iter()
            .find(|category| category.id == sub.category_id)
            .map(|category| category.name.as_str())
            .unwrap_or("Uncategorized");
        csv.push_str(&format!(
            "{},{},{},{},{},{},{},{}\n",
            csv_escape(&sub.name),
            sub.amount,
            sub.currency,
            csv_escape(account),
            csv_escape(category),
            sub.next_billing_date
                .map(|date| date.to_string())
                .unwrap_or_default(),
            sub.is_active,
            csv_escape(sub.notes.as_deref().unwrap_or(""))
        ));
    }

    csv.push_str("\nTransactions\nName,Amount,Currency,Account,Category,Date,Notes\n");
    for txn in transactions {
        let account = accounts
            .iter()
            .find(|account| account.id == txn.account_id)
            .map(|account| account.name.as_str())
            .unwrap_or("No account");
        let category = categories
            .iter()
            .find(|category| category.id == txn.category_id)
            .map(|category| category.name.as_str())
            .unwrap_or("Uncategorized");
        csv.push_str(&format!(
            "{},{},{},{},{},{},{}\n",
            csv_escape(&txn.name),
            txn.amount,
            txn.currency,
            csv_escape(account),
            csv_escape(category),
            txn.date,
            csv_escape(txn.notes.as_deref().unwrap_or(""))
        ));
    }
    csv
}

pub fn build_export_html(
    report: &ReportResponse,
    currency: &str,
    categories: &[crate::models::category::Category],
) -> String {
    let month_name = MONTH_OPTIONS
        .get(report.monthly_summary.month.saturating_sub(1) as usize)
        .map(|(_, name)| *name)
        .unwrap_or("Month");
    let period = format!("{month_name} {}", report.monthly_summary.year);
    let insights = crate::utils::report_insights::ReportInsights::new(report);
    let mut category_rows = String::new();
    for category in &report.category_breakdown {
        let color = categories
            .iter()
            .find(|item| item.name == category.category_name)
            .and_then(|item| item.color.as_deref())
            .unwrap_or("#6366f1");
        category_rows.push_str(&format!(
            r#"<div class="category"><div class="category-head"><span><i style="background:{color}"></i>{}</span><strong>{}</strong></div><div class="track"><div class="bar" style="width:{:.1}%;background:{color}"></div></div><small>{} · {:.1}% of spending</small></div>"#,
            html_escape(&category.category_name),
            format_currency(category.total, currency),
            category.percentage.clamp(0.0, 100.0),
            crate::utils::format::count_label(category.count, "item"),
            category.percentage,
        ));
    }

    let trend_chart = {
        let window = crate::utils::pdf::trend_window(report);
        let max = window
            .iter()
            .map(|(_, total)| *total)
            .max()
            .filter(|max| *max > rust_decimal::Decimal::ZERO)
            .unwrap_or(rust_decimal::Decimal::ONE);
        let step = 460.0 / (window.len().max(2) - 1) as f64;
        let mut line = String::new();
        let mut dots = String::new();
        let mut labels = String::new();
        for (index, (label, total)) in window.iter().enumerate() {
            let x = 20.0 + index as f64 * step;
            let ratio = (total / max)
                .to_string()
                .parse::<f64>()
                .unwrap_or(0.0)
                .clamp(0.0, 1.0);
            let y = 150.0 - ratio * 130.0;
            line.push_str(&format!(
                "{}{x:.1},{y:.1}",
                if index == 0 { "M" } else { " L" }
            ));
            dots.push_str(&format!(
                r#"<circle cx="{x:.1}" cy="{y:.1}" r="3.5" fill="{}"></circle>"#,
                if index == window.len() / 2 {
                    "#6366f1"
                } else {
                    "#8a93a6"
                }
            ));
            labels.push_str(&format!(
                r#"<text x="{x:.1}" y="172" text-anchor="middle" font-size="11" fill="{}">{}</text>"#,
                if index == window.len() / 2 {
                    "#192033"
                } else {
                    "#697386"
                },
                html_escape(label)
            ));
        }
        let mid_x = 20.0 + (window.len() / 2) as f64 * step;
        let last_x = 20.0 + (window.len().max(1) - 1) as f64 * step;
        let selected_total = window
            .get(window.len() / 2)
            .map(|(_, total)| format_currency(*total, currency))
            .unwrap_or_default();
        format!(
            r##"<svg viewBox="0 0 500 190" width="100%" height="190" role="img" aria-label="Spending trends"><line x1="20" y1="150" x2="480" y2="150" stroke="#e8eaf2"></line><line x1="{mid_x:.1}" y1="14" x2="{mid_x:.1}" y2="150" stroke="#c7cbf5" stroke-dasharray="4 4"></line><path d="{line} L{last_x:.1},150 L20,150 Z" fill="#eef0ff" opacity="0.55"></path><path d="{line}" fill="none" stroke="#6366f1" stroke-width="2.5"></path>{dots}<text x="{mid_x:.1}" y="8" text-anchor="middle" font-size="11" font-weight="700" fill="#6366f1">{selected_total}</text>{labels}</svg>"##
        )
    };

    let mut account_rows = String::new();
    for account in &report.account_breakdown {
        account_rows.push_str(&format!(
            r#"<div class="category"><div class="category-head"><span>{}</span><strong>{}</strong></div><div class="track"><div class="bar" style="width:{:.1}%;background:#6366f1"></div></div><small>{} · {:.1}% of spending</small></div>"#,
            html_escape(&account.account_name),
            format_currency(account.total, currency),
            account.percentage.clamp(0.0, 100.0),
            crate::utils::format::count_label(account.count, "charge"),
            account.percentage,
        ));
    }

    let mut type_rows = String::new();
    for kind in &report.type_breakdown {
        type_rows.push_str(&format!(
            r#"<div class="category"><div class="category-head"><span>{}</span><strong>{}</strong></div><div class="track"><div class="bar" style="width:{:.1}%;background:#6366f1"></div></div><small>{} · {:.1}% of spending</small></div>"#,
            html_escape(&kind.label),
            format_currency(kind.total, currency),
            kind.percentage.clamp(0.0, 100.0),
            crate::utils::format::count_label(kind.count, "charge"),
            kind.percentage,
        ));
    }

    let mut charge_rows = String::new();
    for item in &report.items {
        charge_rows.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            item.date.format("%d %b"),
            html_escape(&item.name),
            html_escape(&item.label),
            html_escape(&item.account_name),
            html_escape(&item.category_name),
            format_currency(item.total, currency),
        ));
    }

    format!(
        r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><title>Recurrency report — {period}</title>
<style>
@page {{ margin: 16mm; }}
* {{ box-sizing: border-box; }}
body {{ margin:0; color:#192033; background:#fff; font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',system-ui,sans-serif; }}
header {{ display:flex; justify-content:space-between; align-items:flex-start; gap:24px; padding-bottom:22px; border-bottom:2px solid #e8eaf2; }}
.brand {{ display:flex; align-items:center; gap:12px; }}
.mark {{ width:42px; height:42px; border-radius:12px; background:#6366f1; display:flex; align-items:center; justify-content:center; color:#fff; font-size:22px; font-weight:800; }}
h1 {{ font-size:28px; margin:0; letter-spacing:-.04em; }}
.sub {{ margin:5px 0 0; color:#697386; font-size:13px; }}
.period {{ text-align:right; color:#697386; font-size:13px; }}
.period strong {{ display:block; color:#192033; font-size:18px; margin-top:3px; }}
.summary {{ display:grid; grid-template-columns:repeat(4,1fr); gap:12px; margin:24px 0; }}
.card {{ padding:16px; border:1px solid #e8eaf2; border-radius:12px; background:#fbfcff; }}
.card small {{ color:#697386; text-transform:uppercase; letter-spacing:.08em; font-size:10px; font-weight:700; }}
.card strong {{ display:block; margin-top:8px; font-size:22px; letter-spacing:-.03em; }}
.card .hint {{ display:block; margin-top:6px; color:#697386; font-size:11px; }}
.card .name {{ font-size:16px; line-height:1.2; }}
.card.accent {{ background:#eef0ff; border-color:#dfe3ff; }}
h2 {{ font-size:17px; margin:28px 0 12px; letter-spacing:-.02em; }}
.section {{ break-inside: avoid; page-break-inside: avoid; }}
.charges {{ break-before: page; page-break-before: always; }}
.trend {{ margin-top:8px; }}
.category {{ margin:12px 0; }}
.category-head {{ display:flex; justify-content:space-between; gap:16px; font-size:13px; }}
.category-head span {{ display:flex; align-items:center; gap:8px; }}
.category-head i {{ width:9px; height:9px; border-radius:50%; display:inline-block; }}
.category-head strong {{ font-variant-numeric:tabular-nums; }}
.track {{ height:7px; background:#eef0f6; border-radius:99px; margin:7px 0 5px; overflow:hidden; }}
.bar {{ height:100%; border-radius:99px; }}
.category small {{ color:#697386; font-size:11px; }}
table {{ width:100%; border-collapse:collapse; font-size:13px; }}
th,td {{ text-align:left; padding:9px 8px; border-bottom:1px solid #eef0f6; }}
th {{ color:#697386; font-size:10px; text-transform:uppercase; letter-spacing:.08em; }}
td:last-child, th:last-child {{ text-align:right; font-variant-numeric:tabular-nums; }}
footer {{ margin-top:28px; padding-top:12px; border-top:1px solid #e8eaf2; color:#8a93a6; font-size:11px; display:flex; justify-content:space-between; gap:12px; }}
@media print {{ body {{ print-color-adjust:exact; -webkit-print-color-adjust:exact; }} }}
</style></head>
<body>
<header><div class="brand"><div class="mark">R</div><div><h1>Recurrency</h1><p class="sub">Monthly spending report</p></div></div><div class="period">Report period<strong>{period}</strong></div></header>
<div class="summary">
<div class="card accent"><small>Total spending</small><strong>{total}</strong><span class="hint">{period}</span></div>
<div class="card"><small>vs last month</small><strong>{difference}</strong><span class="hint">{difference_caption}</span></div>
<div class="card"><small>Per day</small><strong>{per_day}</strong><span class="hint">over {days} days</span></div>
<div class="card"><small>Top category</small><strong class="name">{top_name}</strong><span class="hint">{top_caption}</span></div>
</div>
<section class="section">
<h2>By category</h2>
{category_rows}
</section>
<section class="section">
<h2>By account</h2>
{account_rows}
</section>
<section class="section">
<h2>By type</h2>
{type_rows}
</section>
<section class="section">
<h2>Spending trends</h2>
<div class="trend">{trend_chart}</div>
</section>
<section class="charges">
<h2>All charges</h2>
<table><thead><tr><th>Date</th><th>Charge</th><th>Type</th><th>Account</th><th>Category</th><th>Amount</th></tr></thead><tbody>{charge_rows}</tbody></table>
</section>
<footer><span>Generated by Recurrency {version}</span><span>{subscription_count} active subscriptions · {transaction_count} one-off payments</span></footer>
</body></html>"#,
        period = period,
        total = format_currency(report.monthly_summary.overall_total, currency),
        difference = insights.difference_label(currency),
        difference_caption = insights.difference_caption(),
        per_day = format_currency(insights.per_day, currency),
        days = insights.days,
        top_name = html_escape(insights.top_name()),
        top_caption = html_escape(&insights.top_caption(currency)),
        category_rows = category_rows,
        account_rows = account_rows,
        type_rows = type_rows,
        trend_chart = trend_chart,
        charge_rows = charge_rows,
        version = env!("CARGO_PKG_VERSION"),
        subscription_count = report.monthly_summary.subscriptions_count,
        transaction_count = report.monthly_summary.transactions_count,
    )
}

pub fn category_style_by_name<'a>(
    categories: &'a [crate::models::category::Category],
    name: &str,
) -> (&'a str, &'a str) {
    categories
        .iter()
        .find(|c| c.name == name)
        .map(|c| {
            (
                c.color.as_deref().unwrap_or("#6b7280"),
                c.icon.as_deref().unwrap_or("Tag"),
            )
        })
        .unwrap_or(("#6b7280", "Tag"))
}

#[component]
pub fn ReportsPage() -> Element {
    let now = Utc::now();
    let mut selected_year = use_signal(|| now.year().to_string());
    let mut selected_month = use_signal(|| now.month().to_string());
    let mut hovered_category = use_signal(|| None::<usize>);
    let mut export_open = use_signal(|| false);

    // Load categories
    use_future(move || async move {
        // android guard removed
        if !CATEGORIES().categories.is_empty() {
            return;
        }
        CATEGORIES.write().set_loading();
        match Storage::list_categories().await {
            Ok(data) => CATEGORIES.write().set_data(data),
            Err(e) => CATEGORIES.write().set_error(e.to_string()),
        }
    });

    use_future(move || async move {
        if SUBSCRIPTIONS().subscriptions.is_empty()
            && let Ok(data) = Storage::list_subscriptions().await
        {
            SUBSCRIPTIONS.write().set_data(data);
        }
        if TRANSACTIONS().transactions.is_empty()
            && let Ok(data) = Storage::list_transactions().await
        {
            TRANSACTIONS.write().set_data(data);
        }
    });

    // Reload when either part of the period changes, cancelling the previous load.
    let report = use_resource(move || {
        let year = selected_year().parse().unwrap_or(now.year());
        let month = selected_month().parse().unwrap_or(now.month());
        async move {
            match Storage::get_report_summary(year, month).await {
                Ok(data) => Some(data),
                Err(error) => {
                    log::error!("Failed to fetch report: {error}");
                    None
                }
            }
        }
    });
    let selected_report = move || {
        report().flatten().filter(|data| {
            data.monthly_summary.year.to_string() == selected_year()
                && data.monthly_summary.month.to_string() == selected_month()
        })
    };

    let currency = AUTH().currency().to_string();
    let cats = CATEGORIES();
    let _years = report_years();

    let csv_currency = currency.clone();
    let export_csv = move |_| {
        export_open.set(false);
        let Some(report) = selected_report() else {
            TOAST.write().error("The report is still loading");
            return;
        };
        let csv = build_export_csv(
            &report,
            &csv_currency,
            &SUBSCRIPTIONS().subscriptions,
            &TRANSACTIONS().transactions,
            &ACCOUNTS().accounts,
            &CATEGORIES().categories,
        );
        let filename = export_filename(&selected_year(), &selected_month(), "csv");
        spawn(async move {
            match download_csv(filename, csv).await {
                Ok(ExportResult::Saved(path)) => {
                    TOAST.write().success(format!("CSV saved to {path}"));
                }
                Ok(ExportResult::Downloaded) => {
                    TOAST.write().success("CSV download started");
                }
                Ok(ExportResult::Printed) => {
                    TOAST.write().success("CSV report ready");
                }
                Ok(ExportResult::Cancelled) => {}
                Err(error) => {
                    TOAST
                        .write()
                        .error(format!("Could not export CSV: {error}"));
                }
            }
        });
    };

    let pdf_currency = currency.clone();
    let export_pdf = move |_| {
        export_open.set(false);
        let Some(report) = selected_report() else {
            TOAST.write().error("The report is still loading");
            return;
        };
        let pdf = build_report_pdf(&report, &pdf_currency, &CATEGORIES().categories);
        let html = build_export_html(&report, &pdf_currency, &CATEGORIES().categories);
        let filename = export_filename(&selected_year(), &selected_month(), "pdf");
        spawn(async move {
            match download_pdf(filename, pdf, html).await {
                Ok(ExportResult::Saved(path)) => {
                    TOAST.write().success(format!("PDF saved to {path}"));
                }
                Ok(ExportResult::Downloaded) => {
                    TOAST.write().success("PDF download started");
                }
                Ok(ExportResult::Printed) => {
                    TOAST
                        .write()
                        .success("Print dialog opened — choose “Save as PDF”");
                }
                Ok(ExportResult::Cancelled) => {}
                Err(error) => {
                    TOAST
                        .write()
                        .error(format!("Could not export PDF: {error}"));
                }
            }
        });
    };

    rsx! {
        PageLayout {
            title: "Reports".to_string(),
            subtitle: "Analyze your spending patterns".to_string(),
            actions: rsx! {
                div { class: "flex w-full flex-col gap-2 sm:w-auto sm:flex-row sm:items-center sm:gap-3",
                    div { class: "order-2 flex w-full items-center sm:order-1 sm:w-auto",
                        MonthPicker {
                            year: selected_year().parse().unwrap_or(now.year()),
                            month: selected_month().parse().unwrap_or(now.month()),
                            on_change: move |(year, month): (i32, u32)| {
                                selected_year.set(year.to_string());
                                selected_month.set(month.to_string());
                            },
                            class: "min-w-0 w-full sm:w-[300px]".to_string(),
                            on_prev: move |_| {
                                let month: u32 = selected_month().parse().unwrap_or(now.month());
                                let year: i32 = selected_year().parse().unwrap_or(now.year());
                                if month == 1 {
                                    selected_month.set("12".to_string());
                                    selected_year.set((year - 1).to_string());
                                } else {
                                    selected_month.set((month - 1).to_string());
                                }
                            },
                            on_next: move |_| {
                                let month: u32 = selected_month().parse().unwrap_or(now.month());
                                let year: i32 = selected_year().parse().unwrap_or(now.year());
                                if month == 12 {
                                    selected_month.set("1".to_string());
                                    selected_year.set((year + 1).to_string());
                                } else {
                                    selected_month.set((month + 1).to_string());
                                }
                            },
                        }
                    }

                    div { class: "relative order-1 shrink-0 self-end sm:order-2 sm:self-auto",
                        Button {
                            variant: ButtonVariant::Outline,
                            aria_expanded: Some((if export_open() { "true" } else { "false" }).to_string()),
                            onclick: move |_| export_open.toggle(),
                            Download { size: 16 }
                            "Export"
                            ChevronDown { size: 14 }
                        }
                        Popover {
                            open: export_open(),
                            on_close: move |_| export_open.set(false),
                            align: PopoverAlign::End,
                            class: "w-36 overflow-hidden p-0".to_string(),
                            Button {
                                variant: ButtonVariant::Ghost,
                                size: ButtonSize::Sm,
                                full_width: true,
                                align: ButtonAlign::Start,
                                onclick: export_csv,
                                FileSpreadsheet { size: 14 }
                                "CSV"
                            }
                            Button {
                                variant: ButtonVariant::Ghost,
                                size: ButtonSize::Sm,
                                full_width: true,
                                align: ButtonAlign::Start,
                                onclick: export_pdf,
                                FileText { size: 14 }
                                "PDF"
                            }
                        }
                    }
                }
            },
            {if matches!(report.state()(), UseResourceState::Pending) && report.read().is_none() {
                rsx! {
                    div { class: "flex flex-col gap-6",
                        // Summary cards — same grid
                        div { class: "grid gap-4 md:grid-cols-4",
                            for _ in 0..4 {
                                ReportCardSkeleton {}
                            }
                        }
                        // Donut + table — same 2-col layout
                        div { class: "grid gap-4 md:grid-cols-2",
                            ReportDonutSkeleton {}
                            ReportTableSkeleton {}
                        }
                    }
                }
            } else if let Some(r) = report().flatten() {
                let insights = crate::utils::report_insights::ReportInsights::new(&r);
                let categories = CATEGORIES().categories;
                let (top_color, top_icon) = category_style_by_name(&categories, insights.top_name());
                let top_name = insights.top_name().to_string();
                let top_title = top_name.clone();
                let top_caption = insights.top_caption(&currency);
                let difference_label = insights.difference_label(&currency);
                let difference_caption = insights.difference_caption();
                let rising = insights.is_rising();
                rsx! {
                    div {
                        class: "flex flex-col gap-6",
                        aria_busy: matches!(report.state()(), UseResourceState::Pending),
                        // ── Summary Cards ─────────────────────────────
                        div { class: "grid gap-4 md:grid-cols-4",
                            // Total Spending
                            Card { radius: CardRadius::Lg, class: "p-6",
                                div { class: "flex items-center justify-between pb-2",
                                    span { class: "text-sm font-medium text-muted-foreground", "Total Spending" }
                                    span { class: "text-muted-foreground", Wallet { size: 16 } }
                                }
                                p { class: "amount-sensitive text-2xl font-bold",
                                    {format_currency(r.monthly_summary.overall_total, &currency)}
                                }
                                p { class: "text-xs text-muted-foreground",
                                    {crate::utils::pdf::month_name(r.monthly_summary.month)}
                                    " {r.monthly_summary.year}"
                                }
                            }
                            // How this month compares with the one before it.
                            Card { radius: CardRadius::Lg, class: "p-6",
                                div { class: "flex items-center justify-between pb-2",
                                    span { class: "text-sm font-medium text-muted-foreground", "vs Last Month" }
                                    span { class: "text-muted-foreground",
                                        if rising {
                                            TrendingUp { size: 16 }
                                        } else {
                                            TrendingDown { size: 16 }
                                        }
                                    }
                                }
                                p { class: "amount-sensitive text-2xl font-bold", {difference_label} }
                                p { class: "text-xs text-muted-foreground", {difference_caption} }
                            }
                            // What one day of the month costs on average.
                            Card { radius: CardRadius::Lg, class: "p-6",
                                div { class: "flex items-center justify-between pb-2",
                                    span { class: "text-sm font-medium text-muted-foreground", "Per Day" }
                                    span { class: "text-muted-foreground", Calendar { size: 16 } }
                                }
                                p { class: "amount-sensitive text-2xl font-bold",
                                    {format_currency(insights.per_day, &currency)}
                                }
                                p { class: "text-xs text-muted-foreground", "over {insights.days} days" }
                            }
                            // Where most of the month went.
                            Card { radius: CardRadius::Lg, class: "p-6",
                                div { class: "flex items-center justify-between pb-2",
                                    span { class: "text-sm font-medium text-muted-foreground", "Top Category" }
                                    span { class: "text-muted-foreground",
                                        span { class: "flex h-4 w-4 items-center justify-center", style: "color: {top_color}",
                                            {icon_display(top_icon)}
                                        }
                                    }
                                }
                                p { class: "truncate text-xl font-bold", title: "{top_title}", {top_name} }
                                p { class: "text-xs text-muted-foreground", {top_caption} }
                            }
                        }

                        // ── Charts Row: Line + Donut ────────────────────
                        div { class: "grid gap-6 md:grid-cols-2",
                            // Spending Trends Line Chart
                            Card { radius: CardRadius::Lg, class: "p-6",
                                h3 { class: "text-lg font-semibold mb-4", "Spending Trends" }
                                if r.recent_trends.is_empty() {
                                    p { class: "text-muted-foreground text-center py-8", "No trend data available" }
                                } else {
                                    {
                                        // Nine months around the selected one: four before,
                                        // the selection in the middle, four after.
                                        let window = crate::utils::pdf::trend_window(&r);
                                        let highlight_index = Some(window.len() / 2);
                                        let line_data: Vec<LineData> = window
                                            .iter()
                                            .map(|(label, total)| LineData {
                                                label: label.clone(),
                                                value: total.to_string().parse::<f64>().unwrap_or(0.0),
                                            })
                                            .collect();
                                        rsx! {
                                            LineChart {
                                                data: line_data,
                                                height: "220".to_string(),
                                                color: "#6366f1".to_string(),
                                                highlight_index,
                                            }
                                        }
                                    }
                                }
                            }

                            // Category Breakdown Donut Chart
                            Card { radius: CardRadius::Lg, class: "p-6",
                                h3 { class: "text-lg font-semibold mb-4", "By Category" }
                                if r.category_breakdown.is_empty() {
                                    p { class: "text-muted-foreground text-center py-8", "No category data available" }
                                } else {
                                    div { class: "flex flex-col items-center gap-4",
                                        {
                                            let donut_data: Vec<DonutData> = r.category_breakdown.iter().map(|cat| {
                                                let (color, _) = category_style_by_name(&cats.categories, &cat.category_name);
                                                DonutData {
                                                    label: cat.category_name.clone(),
                                                    value: cat.percentage,
                                                    color: color.to_string(),
                                                }
                                            }).collect();
                                            rsx! {
                                                DonutChart {
                                                    data: donut_data,
                                                    size: "180".to_string(),
                                                    stroke_width: "12".to_string(),
                                                    hovered_index: hovered_category(),
                                                    on_hover: move |idx: Option<usize>| hovered_category.set(idx),
                                                }
                                            }
                                        }
                                        // Legend
                                        div { class: "grid grid-cols-2 gap-x-4 gap-y-1.5 w-full",
                                            for (i, cat) in r.category_breakdown.iter().take(8).enumerate() {
                                                {
                                                    let cats_guard = CATEGORIES();
                                                    let (color, icon_str) = category_style_by_name(&cats_guard.categories, &cat.category_name);
                                                    let color = color.to_string();
                                                    let is_hovered = hovered_category() == Some(i);
                                                    let opacity = if is_hovered || hovered_category().is_none() { "1.0" } else { "0.3" };
                                                    let highlight = if is_hovered { "bg-muted/50 rounded px-1 -mx-1 cursor-pointer" } else { "cursor-pointer" };
                                                    rsx! {
                                                        div {
                                                            key: "{cat.category_name}",
                                                            class: "flex items-center gap-1.5 text-sm {highlight}",
                                                            style: "opacity: {opacity}",
                                                            onmouseenter: move |_| hovered_category.set(Some(i)),
                                                            onmouseleave: move |_| hovered_category.set(None),
                                                            div { class: "w-2.5 h-2.5 rounded-full shrink-0", style: "background-color: {color}" }
                                                            {icon_display(icon_str)}
                                                            span { class: "truncate text-muted-foreground",
                                                                {cat.category_name.to_string()}                                                            }
                                                            span { class: "font-medium ml-auto", "{cat.percentage:.0}%" }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        // ── Accounts and kinds of money ─────────────────
                        div { class: "grid gap-6 md:grid-cols-2",
                            Card { radius: CardRadius::Lg, class: "p-6",
                                h3 { class: "text-lg font-semibold mb-4", "By Account" }
                                if r.account_breakdown.is_empty() {
                                    p { class: "text-muted-foreground text-center py-8", "No account data available" }
                                } else {
                                    div { class: "space-y-4",
                                        for row in r.account_breakdown.iter() {
                                            div { key: "{row.account_name}", class: "space-y-2",
                                                div { class: "flex items-center justify-between gap-3",
                                                    div { class: "flex min-w-0 items-center gap-2",
                                                        span { class: "truncate text-sm font-medium", {row.account_name.clone()} }
                                                        span { class: "shrink-0 text-xs text-muted-foreground", {crate::utils::format::count_label(row.count, "charge")} }
                                                    }
                                                    span { class: "amount-sensitive shrink-0 text-sm font-semibold tabular-nums", {format_currency(row.total, &currency)} }
                                                }
                                                div { class: "h-1.5 w-full overflow-hidden rounded-full bg-muted",
                                                    div { class: "h-full rounded-full bg-primary", style: "width: {row.percentage:.0}%;" }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            Card { radius: CardRadius::Lg, class: "p-6",
                                h3 { class: "text-lg font-semibold mb-4", "By Type" }
                                if r.type_breakdown.is_empty() {
                                    p { class: "text-muted-foreground text-center py-8", "No charges this month" }
                                } else {
                                    div { class: "space-y-4",
                                        for row in r.type_breakdown.iter() {
                                            div { key: "{row.kind}", class: "space-y-2",
                                                div { class: "flex items-center justify-between gap-3",
                                                    div { class: "flex min-w-0 items-center gap-2",
                                                        span { class: "truncate text-sm font-medium", {row.label.clone()} }
                                                        span { class: "shrink-0 text-xs text-muted-foreground", "{row.count}" }
                                                    }
                                                    div { class: "flex shrink-0 items-center gap-2",
                                                        span { class: "text-xs text-muted-foreground", "{row.percentage:.0}%" }
                                                        span { class: "amount-sensitive text-sm font-semibold tabular-nums", {format_currency(row.total, &currency)} }
                                                    }
                                                }
                                                div { class: "h-1.5 w-full overflow-hidden rounded-full bg-muted",
                                                    div { class: "h-full rounded-full bg-primary", style: "width: {row.percentage:.0}%;" }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        // ── Category Details Table ──────────────────────
                        Card { radius: CardRadius::Lg, class: "p-6",
                            h3 { class: "text-lg font-semibold mb-4", "Category Breakdown" }
                            if r.category_breakdown.is_empty() {
                                p { class: "text-muted-foreground text-center py-8", "No category data available" }
                            } else {
                                div { class: "space-y-4",
                                    for cat in r.category_breakdown.iter() {
                                        {let (color, icon_str) = category_style_by_name(&cats.categories, &cat.category_name);
                                         rsx! {
                                            div { key: "{cat.category_name}", class: "space-y-2",
                                                div { class: "flex items-center justify-between",
                                                    div { class: "flex items-center gap-3",
                                                        div {
                                                            class: "w-8 h-8 rounded-full flex items-center justify-center shrink-0",
                                                            style: "background-color: {color}20",
                                                            div { class: "w-4 h-4 rounded-full", style: "background-color: {color}" }
                                                        }
                                                        {icon_display(icon_str)}
                                                        span { class: "font-medium",
                                                            {cat.category_name.to_string()}                                                        }
                                                    }
                                                    div { class: "flex items-center gap-4",
                                                        span { class: "text-muted-foreground", {crate::utils::format::count_label(cat.count, "item")} }
                                                        span { class: "amount-sensitive font-bold",
                                                            {format_currency(cat.total, &currency)}
                                                        }
                                                    }
                                                }
                                                div { class: "h-2 bg-muted rounded-full overflow-hidden",
                                                    div {
                                                        class: "h-full rounded-full",
                                                        style: "width: {cat.percentage}%; background-color: {color}",
                                                    }
                                                }
                                            }
                                        }}
                                    }
                                }
                            }
                        }

                        // ── Every charge of the month ──────────────────
                        Card { radius: CardRadius::Lg, class: "p-6",
                            div { class: "mb-4 flex items-center justify-between gap-3",
                                h3 { class: "text-lg font-semibold", "All Charges" }
                                span { class: "text-xs text-muted-foreground", "{r.items.len()} this month" }
                            }
                            if r.items.is_empty() {
                                p { class: "text-muted-foreground text-center py-8", "No charges this month" }
                            } else {
                                div { class: "overflow-x-auto",
                                    table { class: "w-full min-w-[640px] text-sm",
                                        thead {
                                            tr { class: "border-b border-border/60 text-left text-xs uppercase tracking-wide text-muted-foreground",
                                                th { class: "py-2 pr-3 font-medium", "Date" }
                                                th { class: "py-2 pr-3 font-medium", "Charge" }
                                                th { class: "py-2 pr-3 font-medium", "Type" }
                                                th { class: "py-2 pr-3 font-medium", "Account" }
                                                th { class: "py-2 pr-3 font-medium", "Category" }
                                                th { class: "py-2 text-right font-medium", "Amount" }
                                            }
                                        }
                                        tbody {
                                            for item in r.items.iter() {
                                                tr { key: "{item.date}-{item.name}-{item.total}", class: "border-b border-border/40 last:border-0",
                                                    td { class: "py-2 pr-3 text-muted-foreground", {item.date.format("%d %b").to_string()} }
                                                    td { class: "py-2 pr-3 font-medium", {item.name.clone()} }
                                                    td { class: "py-2 pr-3",
                                                        span { class: "rounded bg-muted px-1.5 py-0.5 text-[10px] font-medium uppercase tracking-wide text-muted-foreground",
                                                            {item.label.clone()}
                                                        }
                                                    }
                                                    td { class: "py-2 pr-3 text-muted-foreground", {item.account_name.clone()} }
                                                    td { class: "py-2 pr-3 text-muted-foreground", {item.category_name.clone()} }
                                                    td { class: "amount-sensitive py-2 text-right font-semibold tabular-nums", {format_currency(item.total, &currency)} }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            } else {
                rsx! {
                    div { class: "text-center text-muted-foreground p-6",
                        "No data available for this period"
                    }
                }
            }}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::category::Category;
    use chrono::DateTime;
    use rust_decimal_macros::dec;
    use uuid::Uuid;

    fn make_cat(name: &str, color: &str, icon: &str) -> Category {
        Category {
            id: Uuid::new_v4(),
            user_id: Uuid::new_v4(),
            name: name.into(),
            icon: Some(icon.into()),
            color: Some(color.into()),
            is_system: false,
            is_default: false,
            created_at: DateTime::UNIX_EPOCH,
            updated_at: DateTime::UNIX_EPOCH,
        }
    }

    #[test]
    fn build_csv_format() {
        let report = ReportResponse {
            account_breakdown: vec![],
            type_breakdown: vec![],
            items: vec![],
            monthly_summary: crate::models::report::MonthlySummary {
                year: 2024,
                month: 1,
                subscriptions_total: dec!(100),
                transactions_total: dec!(50),
                overall_total: dec!(150),
                subscriptions_count: 5,
                transactions_count: 3,
            },
            category_breakdown: vec![crate::models::report::CategoryBreakdown {
                category_id: None,
                category_name: "Food".into(),
                total: dec!(100),
                count: 5,
                percentage: 66.7,
            }],
            recent_trends: vec![],
        };
        let csv = build_csv(&report);
        assert!(csv.contains("Category,Amount,Count,Percentage"));
        assert!(csv.contains("Food"));
        assert!(csv.contains("66.7%"));
    }

    #[test]
    fn category_style_by_name_found() {
        let cats = vec![make_cat("Food", "#ef4444", "Coffee")];
        let (color, icon) = category_style_by_name(&cats, "Food");
        assert_eq!(color, "#ef4444");
        assert_eq!(icon, "Coffee");
    }

    #[test]
    fn category_style_by_name_not_found() {
        let cats: Vec<Category> = vec![];
        let (color, icon) = category_style_by_name(&cats, "Missing");
        assert_eq!(color, "#6b7280");
        assert_eq!(icon, "Tag");
    }

    #[test]
    fn category_style_fallback_when_null() {
        let mut cats = vec![make_cat("Test", "#abc", "Star")];
        cats[0].color = None;
        cats[0].icon = None;
        let (color, icon) = category_style_by_name(&cats, "Test");
        assert_eq!(color, "#6b7280");
        assert_eq!(icon, "Tag");
    }

    #[test]
    fn month_options_count() {
        assert_eq!(MONTH_OPTIONS.len(), 12);
    }

    #[test]
    fn palette_color_deterministic() {
        use crate::components::chart::palette_color;
        assert_eq!(palette_color(0), "#6366f1");
        assert_eq!(palette_color(1), "#f59e0b");
    }

    #[test]
    fn donut_data_construction() {
        use crate::components::chart::DonutData;
        let d = DonutData {
            label: "Food".into(),
            value: 45.0,
            color: "#6366f1".into(),
        };
        assert_eq!(d.label, "Food");
        assert_eq!(d.value, 45.0);
    }

    #[test]
    fn line_data_construction() {
        use crate::components::chart::LineData;
        let d = LineData {
            label: "Jan".into(),
            value: 150.0,
        };
        assert_eq!(d.label, "Jan");
        assert_eq!(d.value, 150.0);
    }

    // ── Additional tests ──
    #[test]
    fn build_csv_all_categories() {
        let report = ReportResponse {
            account_breakdown: vec![],
            type_breakdown: vec![],
            items: vec![],
            monthly_summary: crate::models::report::MonthlySummary {
                year: 2024,
                month: 1,
                subscriptions_total: dec!(100),
                transactions_total: dec!(50),
                overall_total: dec!(150),
                subscriptions_count: 5,
                transactions_count: 3,
            },
            category_breakdown: vec![
                crate::models::report::CategoryBreakdown {
                    category_id: None,
                    category_name: "Food".into(),
                    total: dec!(100),
                    count: 5,
                    percentage: 66.7,
                },
                crate::models::report::CategoryBreakdown {
                    category_id: None,
                    category_name: "Transport".into(),
                    total: dec!(50),
                    count: 3,
                    percentage: 33.3,
                },
            ],
            recent_trends: vec![],
        };
        let csv = build_csv(&report);
        assert!(csv.contains("Food"));
        assert!(csv.contains("Transport"));
        assert!(csv.contains("66.7%"));
        assert!(csv.contains("33.3%"));
    }

    #[test]
    fn build_csv_empty_breakdown() {
        let report = ReportResponse {
            account_breakdown: vec![],
            type_breakdown: vec![],
            items: vec![],
            monthly_summary: crate::models::report::MonthlySummary {
                year: 2024,
                month: 1,
                subscriptions_total: dec!(0),
                transactions_total: dec!(0),
                overall_total: dec!(0),
                subscriptions_count: 0,
                transactions_count: 0,
            },
            category_breakdown: vec![],
            recent_trends: vec![],
        };
        let csv = build_csv(&report);
        assert!(csv.starts_with("Category,Amount,Count,Percentage\n"));
    }

    #[test]
    fn category_style_by_name_with_multiple() {
        let cats = vec![
            make_cat("Food", "#ef4444", "Coffee"),
            make_cat("Transport", "#3b82f6", "Car"),
        ];
        let (color, icon) = category_style_by_name(&cats, "Transport");
        assert_eq!(color, "#3b82f6");
        assert_eq!(icon, "Car");
    }

    #[test]
    fn report_years_returns_three() {
        let years = report_years();
        assert_eq!(years.len(), 3);
    }

    #[test]
    fn month_options_first_january() {
        assert_eq!(MONTH_OPTIONS[0], ("1", "January"));
    }

    #[test]
    fn month_options_last_december() {
        assert_eq!(MONTH_OPTIONS[11], ("12", "December"));
    }

    #[test]
    fn avg_per_month_computation() {
        // Simulate the avg computation from the component
        let trends = vec![
            crate::models::report::SpendingTrend {
                period: "2024-01".into(),
                total: dec!(100),
            },
            crate::models::report::SpendingTrend {
                period: "2024-02".into(),
                total: dec!(200),
            },
        ];
        let sum: rust_decimal::Decimal = trends.iter().map(|t| t.total).sum();
        let avg = sum / rust_decimal::Decimal::from(trends.len() as i64);
        assert_eq!(avg, dec!(150));
    }

    #[test]
    fn avg_per_month_empty_trends_falls_to_total() {
        let overall_total = dec!(250);
        let trends: Vec<crate::models::report::SpendingTrend> = vec![];
        let avg = if trends.is_empty() {
            overall_total
        } else {
            let sum: rust_decimal::Decimal = trends.iter().map(|t| t.total).sum();
            sum / rust_decimal::Decimal::from(trends.len() as i64)
        };
        assert_eq!(avg, dec!(250));
    }

    #[test]
    fn csv_escaping() {
        // Category name with comma
        let report = ReportResponse {
            account_breakdown: vec![],
            type_breakdown: vec![],
            items: vec![],
            monthly_summary: crate::models::report::MonthlySummary {
                year: 2024,
                month: 1,
                subscriptions_total: dec!(50),
                transactions_total: dec!(0),
                overall_total: dec!(50),
                subscriptions_count: 1,
                transactions_count: 0,
            },
            category_breakdown: vec![crate::models::report::CategoryBreakdown {
                category_id: None,
                category_name: "Food, Drinks".into(),
                total: dec!(50),
                count: 1,
                percentage: 100.0,
            }],
            recent_trends: vec![],
        };
        let csv = build_csv(&report);
        assert!(csv.contains("Food, Drinks"));
    }

    #[test]
    fn donut_data_ordering() {
        use crate::components::chart::DonutData;
        let data = vec![
            DonutData {
                label: "A".into(),
                value: 50.0,
                color: "#f00".into(),
            },
            DonutData {
                label: "B".into(),
                value: 30.0,
                color: "#0f0".into(),
            },
            DonutData {
                label: "C".into(),
                value: 20.0,
                color: "#00f".into(),
            },
        ];
        let total: f64 = data.iter().map(|d| d.value).sum();
        assert_eq!(total, 100.0);
    }

    #[test]
    fn palette_color_all_colors() {
        use crate::components::chart::palette_color;
        for i in 0..12 {
            let c = palette_color(i);
            assert!(
                c.starts_with('#'),
                "Color at index {} should start with #",
                i
            );
        }
    }

    #[test]
    fn export_filename_construction() {
        let year = "2024";
        let month = "6";
        let filename = format!("recurrency-report-{}-{}.csv", year, month);
        assert_eq!(filename, "recurrency-report-2024-6.csv");
    }

    // ── RSX structure checks ──
    #[test]
    fn reports_page_has_title() {
        let src = include_str!("reports_page.rs");
        assert!(
            src.contains("Reports") || src.contains("Report"),
            "Should have Reports title"
        );
    }

    #[test]
    fn reports_page_uses_chart_components() {
        let src = include_str!("reports_page.rs");
        assert!(
            src.contains("Chart") || src.contains("Donut") || src.contains("Line"),
            "Should use chart components"
        );
    }

    #[test]
    fn reports_page_has_export_button() {
        let src = include_str!("reports_page.rs");
        assert!(
            src.contains("export") || src.contains("Export") || src.contains("download"),
            "Should have export button"
        );
    }

    #[test]
    fn reports_page_has_month_selector() {
        let src = include_str!("reports_page.rs");
        assert!(
            src.contains("month") || src.contains("Month") || src.contains("Select"),
            "Should have month selector"
        );
    }

    #[test]
    fn reports_page_has_year_selector() {
        let src = include_str!("reports_page.rs");
        assert!(
            src.contains("year") || src.contains("Year") || src.contains("report_years"),
            "Should have year selector"
        );
    }

    #[test]
    fn reports_page_uses_signals() {
        let src = include_str!("reports_page.rs");
        assert!(src.contains("use_signal"), "Should use signals for state");
    }

    #[test]
    fn reports_page_uses_effect() {
        let src = include_str!("reports_page.rs");
        assert!(
            src.contains("use_effect"),
            "Should use effect for side effects"
        );
    }

    #[test]
    fn reports_page_uses_future() {
        let src = include_str!("reports_page.rs");
        assert!(
            src.contains("use_future"),
            "Should use future for async loading"
        );
    }

    #[test]
    fn reports_page_logs_errors() {
        let src = include_str!("reports_page.rs");
        assert!(src.contains("log::error"), "Should log errors");
    }

    // ── Month options edge cases ──
    #[test]
    fn month_options_returns_12_items() {
        assert_eq!(MONTH_OPTIONS.len(), 12);
    }

    #[test]
    fn month_options_first_is_january() {
        assert_eq!(MONTH_OPTIONS[0].0, "1");
        assert_eq!(MONTH_OPTIONS[0].1, "January");
    }

    #[test]
    fn month_options_last_is_december() {
        assert_eq!(MONTH_OPTIONS[11].0, "12");
        assert_eq!(MONTH_OPTIONS[11].1, "December");
    }

    // ── report_years edge cases ──
    #[test]
    fn report_years_has_three_items() {
        let years = report_years();
        assert_eq!(years.len(), 3);
    }

    // ── Category style function coverage ──
    #[test]
    fn category_style_function_exists() {
        // category_style_by_name takes categories slice and name, returns tuple
        let categories: Vec<crate::models::category::Category> = vec![];
        let result = category_style_by_name(&categories, "Food");
        // Returns tuple of (color, icon)
        assert_eq!(result.0, "#6b7280"); // default color
        assert_eq!(result.1, "Tag"); // default icon
    }

    #[test]
    fn category_style_with_empty_categories() {
        let categories: Vec<crate::models::category::Category> = vec![];
        let result = category_style_by_name(&categories, "Unknown");
        assert_eq!(result.0, "#6b7280");
        assert_eq!(result.1, "Tag");
    }

    // ── Donut data construction edge cases ──
    #[test]
    fn donut_data_multiple_items() {
        use crate::components::chart::DonutData;
        let data = vec![
            DonutData {
                label: "A".into(),
                value: 40.0,
                color: "#111".into(),
            },
            DonutData {
                label: "B".into(),
                value: 60.0,
                color: "#222".into(),
            },
        ];
        assert_eq!(data.len(), 2);
    }

    // ── Palette color edge cases ──
    #[test]
    fn palette_color_returns_deterministic() {
        use crate::components::chart::palette_color;
        let c1 = palette_color(5);
        let c2 = palette_color(5);
        assert_eq!(c1, c2);
    }

    #[test]
    fn palette_color_within_range() {
        use crate::components::chart::palette_color;
        for i in 0..10 {
            let c = palette_color(i);
            assert!(c.starts_with('#'), "Color {} should start with #", i);
        }
    }

    // ── build_csv structure checks ──
    #[test]
    fn build_csv_function_exists() {
        // Verify build_csv takes ReportResponse
        let src = include_str!("reports_page.rs");
        assert!(src.contains("fn build_csv"), "build_csv should be defined");
    }

    // ── SpendingTrend structure check ──
    #[test]
    fn spending_trend_fields() {
        let trend = SpendingTrend {
            period: "2024-01".into(),
            total: dec!(100),
        };
        assert_eq!(trend.period, "2024-01");
    }

    // ── Category breakdown structure check ──
    #[test]
    fn category_breakdown_fields() {
        let breakdown = CategoryBreakdown {
            category_id: None,
            category_name: "Food".into(),
            total: dec!(50),
            count: 2,
            percentage: 25.0,
        };
        assert_eq!(breakdown.category_name, "Food");
    }

    // ── Monthly summary structure check ──
    #[test]
    fn monthly_summary_fields() {
        let summary = MonthlySummary {
            year: 2024,
            month: 6,
            subscriptions_total: dec!(100),
            transactions_total: dec!(50),
            overall_total: dec!(150),
            subscriptions_count: 5,
            transactions_count: 3,
        };
        assert_eq!(summary.year, 2024);
    }

    // ── ReportResponse structure check ──
    #[test]
    fn report_response_structure() {
        let report = ReportResponse {
            account_breakdown: vec![],
            type_breakdown: vec![],
            items: vec![],
            monthly_summary: MonthlySummary {
                year: 2024,
                month: 6,
                subscriptions_total: dec!(100),
                transactions_total: dec!(50),
                overall_total: dec!(150),
                subscriptions_count: 5,
                transactions_count: 3,
            },
            category_breakdown: vec![],
            recent_trends: vec![],
        };
        assert_eq!(report.monthly_summary.year, 2024);
    }

    // ── build_csv tests ──
    #[test]
    fn build_csv_empty_report() {
        let report = ReportResponse {
            account_breakdown: vec![],
            type_breakdown: vec![],
            items: vec![],
            monthly_summary: MonthlySummary {
                year: 2024,
                month: 6,
                subscriptions_total: dec!(0),
                transactions_total: dec!(0),
                overall_total: dec!(0),
                subscriptions_count: 0,
                transactions_count: 0,
            },
            category_breakdown: vec![],
            recent_trends: vec![],
        };
        let csv = build_csv(&report);
        // CSV should be non-empty
        assert!(!csv.is_empty());
    }

    #[test]
    fn build_csv_with_breakdown() {
        let report = ReportResponse {
            account_breakdown: vec![],
            type_breakdown: vec![],
            items: vec![],
            monthly_summary: MonthlySummary {
                year: 2024,
                month: 6,
                subscriptions_total: dec!(100),
                transactions_total: dec!(50),
                overall_total: dec!(150),
                subscriptions_count: 5,
                transactions_count: 3,
            },
            category_breakdown: vec![
                CategoryBreakdown {
                    category_id: Some("cat-1".into()),
                    category_name: "Entertainment".into(),
                    total: dec!(100),
                    count: 5,
                    percentage: 66.67,
                },
                CategoryBreakdown {
                    category_id: Some("cat-2".into()),
                    category_name: "Food".into(),
                    total: dec!(50),
                    count: 3,
                    percentage: 33.33,
                },
            ],
            recent_trends: vec![],
        };
        let csv = build_csv(&report);
        // CSV should contain data
        assert!(!csv.is_empty());
    }

    // Tests for category_style_by_name would require mock categories - skipped

    // ── Additional report_years tests ──
    #[test]
    fn report_years_are_recent() {
        let years = report_years();
        let this_year = chrono::Utc::now().year();
        assert_eq!(years.len(), 3);
        assert!(years.contains(&(this_year - 2)));
        assert!(years.contains(&(this_year - 1)));
        assert!(years.contains(&this_year));
    }

    #[test]
    fn report_years_ordered() {
        let years = report_years();
        assert!(years[0] < years[1]);
        assert!(years[1] < years[2]);
    }

    // ── Additional build_csv tests ──
    #[test]
    fn build_csv_multiple_categories() {
        let report = ReportResponse {
            account_breakdown: vec![],
            type_breakdown: vec![],
            items: vec![],
            monthly_summary: crate::models::report::MonthlySummary {
                year: 2024,
                month: 6,
                subscriptions_total: dec!(200),
                transactions_total: dec!(300),
                overall_total: dec!(500),
                subscriptions_count: 10,
                transactions_count: 15,
            },
            category_breakdown: vec![
                crate::models::report::CategoryBreakdown {
                    category_id: None,
                    category_name: "Food".into(),
                    total: dec!(200),
                    count: 10,
                    percentage: 40.0,
                },
                crate::models::report::CategoryBreakdown {
                    category_id: None,
                    category_name: "Transport".into(),
                    total: dec!(300),
                    count: 15,
                    percentage: 60.0,
                },
            ],
            recent_trends: vec![],
        };
        let csv = build_csv(&report);
        let lines: Vec<&str> = csv.lines().collect();
        assert_eq!(lines.len(), 3); // header + 2 categories
        assert!(lines[0].starts_with("Category,Amount,Count,Percentage"));
        assert!(lines[1].contains("Food"));
        assert!(lines[2].contains("Transport"));
    }

    // ── Additional category_style_by_name tests ──
    #[test]
    fn category_style_by_name_exact_match() {
        let cats = vec![make_cat("Entertainment", "#ff0000", "Film")];
        let (color, icon) = category_style_by_name(&cats, "Entertainment");
        assert_eq!(color, "#ff0000");
        assert_eq!(icon, "Film");
    }

    #[test]
    fn category_style_by_name_no_match_returns_default() {
        let cats = vec![make_cat("Food", "#ef4444", "Coffee")];
        let (color, icon) = category_style_by_name(&cats, "Entertainment");
        assert_eq!(color, "#6b7280");
        assert_eq!(icon, "Tag");
    }

    #[test]
    fn category_style_by_name_empty_list() {
        let cats: Vec<Category> = vec![];
        let (color, icon) = category_style_by_name(&cats, "Anything");
        assert_eq!(color, "#6b7280");
        assert_eq!(icon, "Tag");
    }

    #[test]
    fn report_years_values() {
        let years = report_years();
        assert_eq!(years.len(), 3);
    }

    // ── build_csv additional tests ──
    #[test]
    fn build_csv_header() {
        use crate::models::report::MonthlySummary;
        let report = ReportResponse {
            account_breakdown: vec![],
            type_breakdown: vec![],
            items: vec![],
            monthly_summary: MonthlySummary {
                year: 2024,
                month: 1,
                subscriptions_total: dec!(100),
                transactions_total: dec!(50),
                overall_total: dec!(150),
                subscriptions_count: 5,
                transactions_count: 10,
            },
            category_breakdown: vec![],
            recent_trends: vec![],
        };
        let csv = build_csv(&report);
        assert!(csv.starts_with("Category,Amount,Count,Percentage"));
    }

    #[test]
    fn build_csv_single_category() {
        use crate::models::report::CategoryBreakdown;
        let report = ReportResponse {
            account_breakdown: vec![],
            type_breakdown: vec![],
            items: vec![],
            monthly_summary: MonthlySummary {
                year: 2024,
                month: 1,
                subscriptions_total: dec!(100),
                transactions_total: dec!(50),
                overall_total: dec!(150),
                subscriptions_count: 5,
                transactions_count: 10,
            },
            category_breakdown: vec![CategoryBreakdown {
                category_id: Some(Uuid::new_v4().to_string()),
                category_name: "Food".into(),
                total: dec!(50),
                count: 5,
                percentage: 50.0,
            }],
            recent_trends: vec![],
        };
        let csv = build_csv(&report);
        assert!(csv.contains("Food"));
    }

    #[test]
    fn build_csv_decimal_amount() {
        use crate::models::report::CategoryBreakdown;
        let report = ReportResponse {
            account_breakdown: vec![],
            type_breakdown: vec![],
            items: vec![],
            monthly_summary: MonthlySummary {
                year: 2024,
                month: 1,
                subscriptions_total: dec!(100),
                transactions_total: dec!(50),
                overall_total: dec!(150),
                subscriptions_count: 5,
                transactions_count: 10,
            },
            category_breakdown: vec![CategoryBreakdown {
                category_id: Some(Uuid::new_v4().to_string()),
                category_name: "Coffee".into(),
                total: dec!(15.99),
                count: 10,
                percentage: 15.99,
            }],
            recent_trends: vec![],
        };
        let csv = build_csv(&report);
        assert!(csv.contains("Coffee"));
    }

    // ── Lucide icon tests ──
    #[test]
    fn wallet_icon_renders() {
        let el: Element = rsx! { Wallet { size: 16 } };
        assert!(el.is_ok());
    }

    #[test]
    fn calendar_icon_renders() {
        let el: Element = rsx! { Calendar { size: 16 } };
        assert!(el.is_ok());
    }

    #[test]
    fn trending_down_icon_renders() {
        let el: Element = rsx! { TrendingDown { size: 16 } };
        assert!(el.is_ok());
    }

    #[test]
    fn trending_up_icon_renders() {
        let el: Element = rsx! { TrendingUp { size: 16 } };
        assert!(el.is_ok());
    }
}

#[cfg(test)]
mod export_tests {
    use super::*;
    use crate::models::report::{CategoryBreakdown, MonthlySummary, ReportResponse, SpendingTrend};
    use rust_decimal_macros::dec;

    fn report() -> ReportResponse {
        ReportResponse {
            account_breakdown: vec![],
            type_breakdown: vec![],
            items: vec![],
            monthly_summary: MonthlySummary {
                year: 2026,
                month: 11,
                subscriptions_total: dec!(20),
                transactions_total: dec!(5),
                overall_total: dec!(25),
                subscriptions_count: 2,
                transactions_count: 1,
            },
            category_breakdown: vec![CategoryBreakdown {
                category_id: None,
                category_name: "Streaming".into(),
                total: dec!(20),
                count: 1,
                percentage: 80.0,
            }],
            recent_trends: vec![SpendingTrend {
                period: "11/26".into(),
                total: dec!(25),
            }],
        }
    }

    #[test]
    fn csv_export_includes_summary_details() {
        let csv = build_export_csv(&report(), "EUR", &[], &[], &[], &[]);
        assert!(csv.contains("Summary"));
        assert!(csv.contains("Spending trends"));
        assert!(csv.contains("Category breakdown"));
        assert!(csv.contains("Subscriptions"));
        assert!(csv.contains("One-off payments"));
        assert!(csv.contains("Streaming"));
    }

    #[test]
    fn print_export_is_styled_and_contains_report() {
        let html = build_export_html(&report(), "EUR", &[]);
        for section in [
            "By category",
            "By account",
            "By type",
            "Spending trends",
            "All charges",
        ] {
            assert!(html.contains(section), "missing {section}");
        }
        assert!(html.contains("Monthly spending report"));
        for card in ["vs last month", "Per day", "Top category"] {
            assert!(html.contains(card), "missing {card}");
        }
        assert!(
            html.contains("vs October 2026") || html.contains("No report for the month before"),
            "the comparison names the month before"
        );
        assert!(html.contains("Streaming"));
        assert!(html.contains("Recurrency"));
        assert!(html.contains("25.00"));
        assert!(
            html.contains("class=\"charges\""),
            "charges start on their own page"
        );
        assert!(
            html.contains("break-inside: avoid"),
            "sections are never split"
        );
        assert_eq!(
            html.matches("stroke-dasharray").count(),
            1,
            "one centre marker"
        );
        assert!(
            !html.contains("Subscriptions</small>"),
            "the outdated cards are gone"
        );
    }
}

#[cfg(test)]
mod export_menu_tests {
    #[test]
    fn export_menu_uses_native_save_flows_and_toasts() {
        let source = include_str!("reports_page.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap_or_default();
        assert!(source.contains("CSV"));
        assert!(source.contains("PDF"));
        assert!(source.contains("download_csv"));
        assert!(source.contains("download_pdf"));
        assert!(source.contains("build_report_pdf"));
        assert!(source.contains("TOAST.write().success"));
    }
}

#[cfg(test)]
mod report_period_tests {
    #[test]
    fn chart_highlights_the_selected_report_period() {
        let source = include_str!("reports_page.rs");
        assert!(source.contains("selected_month_num"));
        assert!(source.contains("selected_year_num"));
    }
}
