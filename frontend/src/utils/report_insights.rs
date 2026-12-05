//! The three figures that sit next to Total Spending on a report: how the
//! month compares with the one before, what a day costs, and where most of the
//! money went. The screen, the PDF and the print view all read them from here.

use rust_decimal::Decimal;

use crate::models::report::{CategoryBreakdown, ReportResponse, SpendingTrend};

/// The month before `year`/`month`, crossing the year when needed.
pub fn previous_month(year: i32, month: u32) -> (i32, u32) {
    if month <= 1 {
        (year - 1, 12)
    } else {
        (year, month - 1)
    }
}

/// How many days the selected month has.
pub fn days_in_month(year: i32, month: u32) -> u32 {
    let first = chrono::NaiveDate::from_ymd_opt(year, month, 1);
    let (next_year, next_month) = if month >= 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    let next = chrono::NaiveDate::from_ymd_opt(next_year, next_month, 1);
    match (first, next) {
        (Some(first), Some(next)) => (next - first).num_days().max(0) as u32,
        _ => 30,
    }
}

/// The total the report carries for the month before the selected one.
pub fn previous_month_total(trends: &[SpendingTrend], year: i32, month: u32) -> Option<Decimal> {
    let (previous_year, previous_month) = previous_month(year, month);
    trends
        .iter()
        .find(|trend| {
            let period = trend.period.replace('-', "/");
            period == format!("{previous_month}/{previous_year}")
                || period == format!("{previous_month}/{:02}", previous_year % 100)
                || period == format!("{previous_year}-{previous_month:02}")
                || trend.period == format!("{previous_year}-{previous_month}")
        })
        .map(|trend| trend.total)
}

/// The category that took the largest share of the month.
pub fn top_category(breakdown: &[CategoryBreakdown]) -> Option<&CategoryBreakdown> {
    // The first of equal totals, so the card names the same category the donut
    // lists first.
    breakdown
        .iter()
        .reduce(|best, item| if item.total > best.total { item } else { best })
}

/// Everything the report's summary cards and their exported twins show.
#[derive(Debug, Clone, PartialEq)]
pub struct ReportInsights {
    pub previous_total: Option<Decimal>,
    pub difference: Option<Decimal>,
    /// Percentage change against the previous month, when it spent anything.
    pub percent: Option<Decimal>,
    pub previous_year: i32,
    pub previous_month: u32,
    pub days: u32,
    pub per_day: Decimal,
    pub top: Option<CategoryBreakdown>,
}

impl ReportInsights {
    pub fn new(report: &ReportResponse) -> Self {
        let summary = &report.monthly_summary;
        let (previous_year, previous_month) = previous_month(summary.year, summary.month);
        let previous_total =
            previous_month_total(&report.recent_trends, summary.year, summary.month);
        let difference = previous_total.map(|total| summary.overall_total - total);
        let percent = previous_total
            .filter(|total| *total > Decimal::ZERO)
            .map(|total| (summary.overall_total - total) / total * Decimal::from(100));
        let days = days_in_month(summary.year, summary.month);
        let per_day = if days > 0 {
            summary.overall_total / Decimal::from(days)
        } else {
            Decimal::ZERO
        };
        Self {
            previous_total,
            difference,
            percent,
            previous_year,
            previous_month,
            days,
            per_day,
            top: top_category(&report.category_breakdown).cloned(),
        }
    }
}

impl ReportInsights {
    /// Whether spending went up against the month before.
    pub fn is_rising(&self) -> bool {
        self.difference
            .map(|delta| delta > Decimal::ZERO)
            .unwrap_or(false)
    }

    /// `+€305.50`, `-€20.00`, or a dash when there is no month to compare.
    pub fn difference_label(&self, currency: &str) -> String {
        match self.difference {
            Some(delta) if delta >= Decimal::ZERO => {
                format!(
                    "+{}",
                    crate::utils::format::format_currency(delta, currency)
                )
            }
            Some(delta) => crate::utils::format::format_currency(delta, currency),
            None => "-".to_string(),
        }
    }

    /// `28% vs November 2026`, or why there is nothing to compare.
    pub fn difference_caption(&self) -> String {
        match (self.previous_total, self.percent) {
            (Some(total), _) if total <= Decimal::ZERO => {
                "Nothing was spent the month before".to_string()
            }
            (Some(_), Some(percent)) => format!(
                "{}% vs {} {}",
                percent.round_dp(0),
                crate::utils::pdf::month_name(self.previous_month),
                self.previous_year
            ),
            _ => "No report for the month before".to_string(),
        }
    }

    /// The name of the category that took the largest share.
    pub fn top_name(&self) -> &str {
        self.top
            .as_ref()
            .map(|top| top.category_name.as_str())
            .unwrap_or("No categories yet")
    }

    /// `€652.20 · 47% of spending`.
    pub fn top_caption(&self, currency: &str) -> String {
        match &self.top {
            Some(top) => format!(
                "{} · {:.0}% of spending",
                crate::utils::format::format_currency(top.total, currency),
                top.percentage
            ),
            None => "Add a category to see it here".to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::report::MonthlySummary;
    use rust_decimal_macros::dec;

    fn report() -> ReportResponse {
        ReportResponse {
            monthly_summary: MonthlySummary {
                year: 2026,
                month: 12,
                subscriptions_total: dec!(100),
                transactions_total: dec!(210),
                overall_total: dec!(310),
                subscriptions_count: 2,
                transactions_count: 3,
            },
            category_breakdown: vec![
                CategoryBreakdown {
                    category_id: None,
                    category_name: "Food".to_string(),
                    total: dec!(200),
                    count: 4,
                    percentage: 64.5,
                },
                CategoryBreakdown {
                    category_id: None,
                    category_name: "Music".to_string(),
                    total: dec!(110),
                    count: 1,
                    percentage: 35.5,
                },
            ],
            account_breakdown: vec![],
            type_breakdown: vec![],
            items: vec![],
            recent_trends: vec![
                SpendingTrend {
                    period: "10/26".to_string(),
                    total: dec!(10),
                },
                SpendingTrend {
                    period: "11/26".to_string(),
                    total: dec!(250),
                },
            ],
        }
    }

    #[test]
    fn previous_month_crosses_the_year() {
        assert_eq!(previous_month(2026, 12), (2026, 11));
        assert_eq!(previous_month(2026, 1), (2025, 12));
    }

    #[test]
    fn days_in_month_knows_february_and_december() {
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2026, 2), 28);
        assert_eq!(days_in_month(2026, 12), 31);
        assert_eq!(days_in_month(2026, 4), 30);
    }

    #[test]
    fn previous_month_total_reads_the_trend_period() {
        let trends = vec![
            SpendingTrend {
                period: "10/26".to_string(),
                total: dec!(10),
            },
            SpendingTrend {
                period: "11/26".to_string(),
                total: dec!(25),
            },
        ];
        assert_eq!(
            previous_month_total(&trends, 2026, 12),
            Some(dec!(25)),
            "December looks at November"
        );
        assert_eq!(
            previous_month_total(&trends, 2026, 10),
            None,
            "September is not in the window"
        );
    }

    #[test]
    fn a_tie_names_the_first_category() {
        let mut report = report();
        report.category_breakdown[1].total = dec!(200);
        assert_eq!(ReportInsights::new(&report).top_name(), "Food");
    }

    #[test]
    fn insights_describe_the_month() {
        let insights = ReportInsights::new(&report());
        assert_eq!(insights.previous_total, Some(dec!(250)));
        assert_eq!(insights.difference, Some(dec!(60)));
        assert_eq!(insights.percent, Some(dec!(24)));
        assert_eq!(insights.days, 31);
        assert_eq!(insights.per_day, dec!(10));
        assert_eq!(insights.top_name(), "Food");
        assert_eq!(insights.difference_label("EUR"), "+€60.00");
        assert_eq!(insights.difference_caption(), "24% vs November 2026");
        assert_eq!(insights.top_caption("EUR"), "€200.00 · 64% of spending");
        assert!(insights.is_rising());
    }
}
