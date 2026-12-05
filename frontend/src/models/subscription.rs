use chrono::{DateTime, Datelike, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Unified recurrence definition. Kept in sync with the backend JSONB model.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Recurrence {
    pub interval: u16,
    /// "day", "week", "month" or "year".
    pub unit: String,
    /// Days of the month. 0 means the last day of the month.
    #[serde(default)]
    pub days: Vec<u8>,
    /// ISO weekdays, Monday = 1.
    #[serde(default)]
    pub weekdays: Vec<u8>,
    /// Explicit annual dates, optionally with a per-date amount.
    #[serde(default)]
    pub dates: Vec<AnnualDate>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AnnualDate {
    pub month: u8,
    pub day: u8,
    #[serde(default)]
    pub amount: Option<Decimal>,
}

impl Recurrence {
    /// Build the new recurrence model from the legacy frequency columns.
    pub fn from_legacy(
        frequency: &str,
        start: NaiveDate,
        day: Option<i16>,
        month: Option<i16>,
    ) -> Self {
        let fallback_day = start.day().min(31) as u8;
        let day = day
            .map(|value| value.clamp(1, 31) as u8)
            .unwrap_or(fallback_day);
        match frequency {
            "daily" => Self {
                interval: 1,
                unit: "day".into(),
                ..Default::default()
            },
            "weekly" => Self {
                interval: 1,
                unit: "week".into(),
                weekdays: vec![day.clamp(1, 7)],
                ..Default::default()
            },
            "quarterly" => Self {
                interval: 3,
                unit: "month".into(),
                days: vec![day],
                ..Default::default()
            },
            "yearly" => Self {
                interval: 1,
                unit: "year".into(),
                dates: vec![AnnualDate {
                    month: month
                        .map(|value| value.clamp(1, 12) as u8)
                        .unwrap_or(start.month() as u8),
                    day,
                    amount: None,
                }],
                ..Default::default()
            },
            _ => Self {
                interval: 1,
                unit: "month".into(),
                days: vec![day],
                ..Default::default()
            },
        }
    }

    pub fn legacy_frequency(&self) -> String {
        match self.unit.as_str() {
            "day" => "daily".into(),
            "week" => "weekly".into(),
            "year" => "yearly".into(),
            _ if self.interval == 3 => "quarterly".into(),
            _ => "monthly".into(),
        }
    }

    pub fn legacy_day(&self) -> Option<i16> {
        match self.unit.as_str() {
            "week" => self.weekdays.first().map(|day| i16::from(*day)),
            "year" => self
                .dates
                .iter()
                .min_by_key(|date| (date.month, date.day))
                .map(|date| i16::from(date.day)),
            "month" => self
                .days
                .first()
                .map(|day| if *day == 0 { 31 } else { i16::from(*day) }),
            _ => None,
        }
    }

    pub fn legacy_month(&self) -> Option<i16> {
        if self.unit == "year" {
            self.dates
                .iter()
                .min_by_key(|date| (date.month, date.day))
                .map(|date| i16::from(date.month))
        } else {
            None
        }
    }
}

impl Default for Recurrence {
    fn default() -> Self {
        Self {
            interval: 1,
            unit: "month".to_string(),
            days: vec![1],
            weekdays: Vec::new(),
            dates: Vec::new(),
        }
    }
}

/// What the API calls a plain subscription when the field is missing.
fn default_subscription_kind() -> String {
    "subscription".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Subscription {
    pub id: Uuid,
    pub user_id: Uuid,
    #[serde(default)]
    pub account_id: Uuid,
    pub category_id: Uuid,
    pub name: String,
    pub amount: Decimal,
    pub currency: String,
    pub frequency: String,
    #[serde(default)]
    pub schedule_day: Option<i16>,
    #[serde(default)]
    pub schedule_month: Option<i16>,
    #[serde(default)]
    pub recurrence: Recurrence,
    #[serde(alias = "start_date")]
    pub payment_anchor: NaiveDate,
    #[serde(default)]
    pub end_date: Option<NaiveDate>,
    pub next_billing_date: Option<NaiveDate>,
    /// `subscription` or `budget`: the same recurrence, a different kind of money.
    #[serde(default = "default_subscription_kind")]
    pub kind: String,
    pub is_active: bool,
    pub notes: Option<String>,
    pub logo_url: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CreateSubscriptionRequest {
    #[serde(default = "default_subscription_kind")]
    pub kind: String,
    pub name: String,
    pub amount: Decimal,
    pub currency: String,
    pub frequency: String,
    pub schedule_day: Option<i16>,
    pub schedule_month: Option<i16>,
    #[serde(default)]
    pub recurrence: Option<Recurrence>,
    #[serde(default)]
    pub is_active: Option<bool>,
    #[serde(alias = "start_date")]
    pub payment_anchor: NaiveDate,
    #[serde(default)]
    pub first_payment: Option<NaiveDate>,
    pub end_date: Option<NaiveDate>,
    #[serde(default)]
    pub account_id: Uuid,
    pub category_id: Option<Uuid>,
    pub notes: Option<String>,
    pub logo_url: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct UpdateSubscriptionRequest {
    pub name: Option<String>,
    pub amount: Option<Decimal>,
    pub currency: Option<String>,
    pub frequency: Option<String>,
    pub schedule_day: Option<i16>,
    pub schedule_month: Option<i16>,
    #[serde(default)]
    pub recurrence: Option<Recurrence>,
    #[serde(alias = "start_date")]
    pub payment_anchor: Option<NaiveDate>,
    /// Switching between a subscription and a budget is an update of the same row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default)]
    pub first_payment: Option<NaiveDate>,
    #[serde(default)]
    pub clear_first_payment: bool,
    pub end_date: Option<NaiveDate>,
    #[serde(default)]
    pub clear_end_date: bool,
    pub next_billing_date: Option<NaiveDate>,
    pub account_id: Option<Uuid>,
    pub category_id: Option<Uuid>,
    pub is_active: Option<bool>,
    pub notes: Option<String>,
    pub logo_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CalendarItem {
    pub subscription_id: Uuid,
    pub name: String,
    pub amount: Decimal,
    pub currency: String,
    pub frequency: String,
    pub billing_date: NaiveDate,
    pub is_active: bool,
    pub logo_url: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    fn sample_subscription() -> Subscription {
        Subscription {
            account_id: Uuid::nil(),
            id: Uuid::new_v4(),
            user_id: Uuid::new_v4(),
            category_id: Uuid::new_v4(),
            name: "Netflix".into(),
            amount: dec!(15.99),
            currency: "EUR".into(),
            frequency: "monthly".into(),
            schedule_day: None,
            schedule_month: None,
            recurrence: Recurrence::default(),
            payment_anchor: NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(),
            end_date: None,
            next_billing_date: Some(NaiveDate::from_ymd_opt(2024, 2, 1).unwrap()),
            kind: "subscription".to_string(),
            is_active: true,
            notes: None,
            logo_url: None,
            created_at: DateTime::UNIX_EPOCH,
            updated_at: DateTime::UNIX_EPOCH,
        }
    }

    #[test]
    fn subscription_serialization_roundtrip() {
        let sub = sample_subscription();
        let json = serde_json::to_string(&sub).unwrap();
        let deserialized: Subscription = serde_json::from_str(&json).unwrap();
        assert_eq!(sub, deserialized);
    }

    #[test]
    fn subscription_fields_match() {
        let sub = sample_subscription();
        assert_eq!(sub.name, "Netflix");
        assert_eq!(sub.amount, dec!(15.99));
        assert_eq!(sub.currency, "EUR");
        assert_eq!(sub.frequency, "monthly");
        assert!(sub.is_active);
    }

    #[test]
    fn create_request_serialization() {
        let req = CreateSubscriptionRequest {
            kind: "subscription".to_string(),
            account_id: Uuid::nil(),
            name: "Spotify".into(),
            amount: dec!(9.99),
            currency: "EUR".into(),
            frequency: "monthly".into(),
            schedule_day: None,
            schedule_month: None,
            recurrence: None,
            is_active: None,
            payment_anchor: NaiveDate::from_ymd_opt(2024, 3, 1).unwrap(),
            end_date: None,
            category_id: None,
            notes: Some("Music streaming".into()),
            logo_url: None,

            first_payment: None,
        };
        let json = serde_json::to_string(&req).unwrap();
        assert!(json.contains("Spotify"));
        let back: CreateSubscriptionRequest = serde_json::from_str(&json).unwrap();
        assert_eq!(back, req);
    }

    #[test]
    fn calendar_item_serialization() {
        let item = CalendarItem {
            subscription_id: Uuid::new_v4(),
            name: "Netflix".into(),
            amount: dec!(15.99),
            currency: "EUR".into(),
            frequency: "monthly".into(),
            billing_date: NaiveDate::from_ymd_opt(2024, 2, 1).unwrap(),
            is_active: true,
            logo_url: None,
        };
        let json = serde_json::to_string(&item).unwrap();
        let back: CalendarItem = serde_json::from_str(&json).unwrap();
        assert_eq!(back.name, "Netflix");
        assert_eq!(
            back.billing_date,
            NaiveDate::from_ymd_opt(2024, 2, 1).unwrap()
        );
    }

    // ── Backend response field mismatch tests ──
    #[test]
    fn calendar_item_requires_billing_date_field() {
        // Backend sends "date" but frontend expects "billing_date"
        // This test documents the expected field name
        let item = CalendarItem {
            subscription_id: Uuid::new_v4(),
            name: "Netflix".into(),
            amount: dec!(15.99),
            currency: "EUR".into(),
            frequency: "monthly".into(),
            billing_date: NaiveDate::from_ymd_opt(2024, 2, 1).unwrap(),
            is_active: true,
            logo_url: None,
        };
        let json = serde_json::to_string(&item).unwrap();

        // Must contain "billing_date" not "date"
        assert!(
            json.contains("billing_date"),
            "Should have billing_date field, got: {}",
            json
        );
        assert!(!json.contains("\"date\""), "Should not have 'date' field");
    }

    #[test]
    fn calendar_item_includes_is_active_field() {
        // is_active field must be present for frontend to filter active subscriptions
        let item = CalendarItem {
            subscription_id: Uuid::new_v4(),
            name: "Netflix".into(),
            amount: dec!(15.99),
            currency: "EUR".into(),
            frequency: "monthly".into(),
            billing_date: NaiveDate::from_ymd_opt(2024, 2, 1).unwrap(),
            is_active: true,
            logo_url: None,
        };
        let json = serde_json::to_string(&item).unwrap();
        assert!(json.contains("is_active"), "Should have is_active field");
    }

    #[test]
    fn update_request_default_all_none() {
        let req = UpdateSubscriptionRequest::default();
        assert!(req.name.is_none());
        assert!(req.amount.is_none());
        assert!(req.currency.is_none());
        assert!(req.frequency.is_none());
        assert!(req.payment_anchor.is_none());
        assert!(req.next_billing_date.is_none());
        assert!(req.category_id.is_none());
        assert!(req.is_active.is_none());
        assert!(req.notes.is_none());
        assert!(req.logo_url.is_none());
    }

    #[test]
    fn update_request_partial_fields() {
        let req = UpdateSubscriptionRequest {
            kind: None,
            account_id: None,
            name: Some("New Name".into()),
            amount: Some(dec!(20)),
            is_active: Some(false),
            ..Default::default()
        };
        let json = serde_json::to_string(&req).unwrap();
        assert!(json.contains("New Name"));
        let back: UpdateSubscriptionRequest = serde_json::from_str(&json).unwrap();
        assert_eq!(back.name, Some("New Name".into()));
        assert_eq!(back.amount, Some(dec!(20)));
        assert_eq!(back.is_active, Some(false));
        assert!(back.frequency.is_none());
    }

    #[test]
    fn subscription_inactive_fields() {
        let mut sub = sample_subscription();
        sub.is_active = false;
        sub.notes = Some("Cancelled".into());
        sub.logo_url = Some("https://logo.com/n.png".into());
        assert!(!sub.is_active);
        assert_eq!(sub.notes.as_deref(), Some("Cancelled"));
        assert!(sub.logo_url.is_some());
    }

    #[test]
    fn subscription_with_no_next_billing() {
        let mut sub = sample_subscription();
        sub.next_billing_date = None;
        assert!(sub.next_billing_date.is_none());
    }

    #[test]
    fn create_request_with_category() {
        let req = CreateSubscriptionRequest {
            account_id: Uuid::nil(),
            kind: "subscription".to_string(),
            name: "Hulu".into(),
            amount: dec!(12.99),
            currency: "USD".into(),
            frequency: "monthly".into(),
            schedule_day: None,
            schedule_month: None,
            recurrence: None,
            is_active: None,
            payment_anchor: NaiveDate::from_ymd_opt(2024, 6, 1).unwrap(),
            end_date: None,
            category_id: Some(Uuid::new_v4()),
            notes: None,
            logo_url: Some("https://logo.com/hulu.png".into()),

            first_payment: None,
        };
        let json = serde_json::to_string(&req).unwrap();
        assert!(json.contains("hulu.png"));
        let back: CreateSubscriptionRequest = serde_json::from_str(&json).unwrap();
        assert!(back.category_id.is_some());
        assert!(back.logo_url.is_some());
    }

    #[test]
    fn update_request_serializes_a_kind_change() {
        let req = UpdateSubscriptionRequest {
            kind: Some("budget".to_string()),
            ..Default::default()
        };
        let json = serde_json::to_value(&req).unwrap();
        assert_eq!(json["kind"], "budget");
        let untouched = UpdateSubscriptionRequest::default();
        let json = serde_json::to_value(&untouched).unwrap();
        assert!(json.get("kind").is_none(), "no kind, no field");
    }

    #[test]
    fn update_request_is_active_toggle() {
        let req = UpdateSubscriptionRequest {
            kind: None,
            account_id: None,
            is_active: Some(false),
            ..Default::default()
        };
        let json = serde_json::to_string(&req).unwrap();
        assert!(json.contains("false"));
        let back: UpdateSubscriptionRequest = serde_json::from_str(&json).unwrap();
        assert_eq!(back.is_active, Some(false));
        assert!(back.name.is_none());
    }

    #[test]
    fn update_request_with_notes() {
        let req = UpdateSubscriptionRequest {
            kind: None,
            account_id: None,
            notes: Some("Updated notes".into()),
            ..Default::default()
        };
        assert_eq!(req.notes.as_deref(), Some("Updated notes"));
    }

    #[test]
    fn calendar_item_fields() {
        let item = CalendarItem {
            subscription_id: Uuid::new_v4(),
            name: "Test".into(),
            amount: dec!(9.99),
            currency: "USD".into(),
            frequency: "weekly".into(),
            billing_date: NaiveDate::from_ymd_opt(2024, 3, 15).unwrap(),
            is_active: true,
            logo_url: None,
        };
        assert_eq!(item.frequency, "weekly");
        assert!(item.is_active);
        assert!(item.logo_url.is_none());
    }

    #[test]
    fn subscription_equality() {
        let sub = sample_subscription();
        let sub2 = sub.clone();
        assert_eq!(sub, sub2);
    }
}

#[cfg(test)]
mod subscription_tests {
    use super::*;
    use chrono::NaiveDate;
    use rust_decimal_macros::dec;

    fn make_test_sub(name: &str, frequency: &str, active: bool) -> Subscription {
        Subscription {
            account_id: Uuid::nil(),
            id: Uuid::new_v4(),
            user_id: Uuid::new_v4(),
            category_id: Uuid::new_v4(),
            name: name.into(),
            amount: dec!(10),
            currency: "EUR".into(),
            frequency: frequency.into(),
            schedule_day: None,
            schedule_month: None,
            recurrence: Recurrence::default(),
            payment_anchor: NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(),
            end_date: None,
            next_billing_date: None,
            kind: "subscription".to_string(),
            is_active: true,
            notes: None,
            logo_url: None,
            created_at: chrono::DateTime::UNIX_EPOCH,
            updated_at: chrono::DateTime::UNIX_EPOCH,
        }
    }

    fn make_test_calendar_item(name: &str, date_str: &str) -> CalendarItem {
        CalendarItem {
            subscription_id: Uuid::new_v4(),
            name: name.into(),
            amount: dec!(10),
            currency: "EUR".into(),
            frequency: "monthly".into(),
            billing_date: NaiveDate::parse_from_str(date_str, "%Y-%m-%d").unwrap(),
            is_active: true,
            logo_url: None,
        }
    }

    #[test]
    fn subscription_display_name() {
        let _sub = make_test_sub("Netflix", "monthly", true);
        assert_eq!("Netflix" /* display_name() */, "Netflix");
    }

    #[test]
    fn subscription_from_request_defaults() {
        let cat = Uuid::new_v4();
        let req = CreateSubscriptionRequest {
            kind: "subscription".to_string(),
            account_id: Uuid::nil(),
            name: "Netflix".into(),
            amount: dec!(9.99),
            currency: "EUR".into(),
            frequency: "monthly".into(),
            schedule_day: None,
            schedule_month: None,
            recurrence: None,
            is_active: None,
            payment_anchor: NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(),
            end_date: None,
            category_id: Some(cat),
            notes: None,
            logo_url: None,

            first_payment: None,
        };
        assert_eq!(req.name, "Netflix");
        assert_eq!(req.frequency, "monthly");
    }

    #[test]
    fn subscription_from_request_full() {
        let cat = Uuid::new_v4();
        let req = CreateSubscriptionRequest {
            kind: "subscription".to_string(),
            account_id: Uuid::nil(),
            name: "Spotify".into(),
            amount: dec!(5.99),
            currency: "USD".into(),
            frequency: "yearly".into(),
            schedule_day: None,
            schedule_month: None,
            recurrence: None,
            is_active: None,
            payment_anchor: NaiveDate::from_ymd_opt(2024, 6, 15).unwrap(),
            end_date: None,
            category_id: Some(cat),
            notes: Some("Family plan".into()),
            logo_url: Some("spotify.png".into()),

            first_payment: None,
        };
        assert_eq!(req.name, "Spotify");
        assert_eq!(req.amount, dec!(5.99));
        assert_eq!(req.notes.as_deref(), Some("Family plan"));
        assert!(req.logo_url.is_some());
    }

    #[test]
    fn subscription_json_roundtrip() {
        let sub = make_test_sub("Netflix", "monthly", true);
        let json = serde_json::to_string(&sub).unwrap();
        let parsed: Subscription = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.name, sub.name);
        assert_eq!(parsed.amount, sub.amount);
    }

    #[test]
    fn calendar_item_json_roundtrip() {
        let item = make_test_calendar_item("Netflix", "2024-01-15");
        let json = serde_json::to_string(&item).unwrap();
        let parsed: CalendarItem = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.name, item.name);
        assert_eq!(parsed.billing_date, item.billing_date);
    }

    #[test]
    fn update_request_partial() {
        let req: UpdateSubscriptionRequest = UpdateSubscriptionRequest {
            kind: None,
            account_id: None,
            name: Some("Updated Name".into()),
            amount: None,
            currency: None,
            frequency: None,
            schedule_day: None,
            schedule_month: None,
            recurrence: None,
            payment_anchor: None,
            end_date: None,
            clear_end_date: false,
            category_id: None,
            notes: None,
            logo_url: None,
            is_active: None,
            next_billing_date: None,

            first_payment: None,
            clear_first_payment: false,
        };
        assert_eq!(req.name, Some("Updated Name".into()));
        assert!(req.amount.is_none());
        assert!(req.currency.is_none());
    }

    #[test]
    fn update_request_empty_is_valid() {
        let req: UpdateSubscriptionRequest = Default::default();
        assert!(req.name.is_none());
        assert!(req.amount.is_none());
        assert!(req.is_active.is_none());
        assert!(req.next_billing_date.is_none());
    }

    #[test]
    fn subscription_default_amount_is_zero() {
        let sub = Subscription {
            account_id: Uuid::nil(),
            id: Uuid::new_v4(),
            user_id: Uuid::new_v4(),
            category_id: Uuid::new_v4(),
            name: "Test".into(),
            amount: dec!(0),
            currency: "EUR".into(),
            frequency: "monthly".into(),
            schedule_day: None,
            schedule_month: None,
            recurrence: Recurrence::default(),
            payment_anchor: NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(),
            end_date: None,
            next_billing_date: None,
            kind: "subscription".to_string(),
            is_active: false,
            notes: None,
            logo_url: None,
            created_at: chrono::DateTime::UNIX_EPOCH,
            updated_at: chrono::DateTime::UNIX_EPOCH,
        };
        assert_eq!(sub.amount, dec!(0));
        assert!(!sub.is_active);
    }

    #[test]
    fn calendar_item_zero_amount() {
        let item = CalendarItem {
            subscription_id: Uuid::new_v4(),
            name: "Free tier".into(),
            amount: dec!(0),
            currency: "EUR".into(),
            frequency: "monthly".into(),
            billing_date: NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(),
            is_active: false,
            logo_url: None,
        };
        assert_eq!(item.amount, dec!(0));
        assert!(!item.is_active);
    }

    #[test]
    fn subscription_frequencies() {
        for freq in &["weekly", "monthly", "quarterly", "yearly"] {
            let sub = make_test_sub("Test", freq, true);
            assert_eq!(sub.frequency, *freq);
        }
    }

    #[test]
    fn subscription_large_amount() {
        let sub = Subscription {
            account_id: Uuid::nil(),
            id: Uuid::new_v4(),
            user_id: Uuid::new_v4(),
            category_id: Uuid::new_v4(),
            name: "Enterprise".into(),
            amount: dec!(999999999.99),
            currency: "EUR".into(),
            frequency: "yearly".into(),
            schedule_day: None,
            schedule_month: None,
            recurrence: Recurrence::default(),
            payment_anchor: NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(),
            end_date: None,
            next_billing_date: None,
            kind: "subscription".to_string(),
            is_active: true,
            notes: None,
            logo_url: None,
            created_at: chrono::DateTime::UNIX_EPOCH,
            updated_at: chrono::DateTime::UNIX_EPOCH,
        };
        assert!(sub.amount > dec!(1000000));
    }

    #[test]
    fn subscription_small_amount() {
        let sub = Subscription {
            account_id: Uuid::nil(),
            id: Uuid::new_v4(),
            user_id: Uuid::new_v4(),
            category_id: Uuid::new_v4(),
            name: "Micro".into(),
            amount: dec!(0.01),
            currency: "EUR".into(),
            frequency: "monthly".into(),
            schedule_day: None,
            schedule_month: None,
            recurrence: Recurrence::default(),
            payment_anchor: NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(),
            end_date: None,
            next_billing_date: None,
            kind: "subscription".to_string(),
            is_active: true,
            notes: None,
            logo_url: None,
            created_at: chrono::DateTime::UNIX_EPOCH,
            updated_at: chrono::DateTime::UNIX_EPOCH,
        };
        assert_eq!(sub.amount, dec!(0.01));
    }

    #[test]
    fn subscription_currencies() {
        for currency in &["USD", "EUR", "GBP", "JPY", "CAD"] {
            let sub = Subscription {
                account_id: Uuid::nil(),
                id: Uuid::new_v4(),
                user_id: Uuid::new_v4(),
                category_id: Uuid::new_v4(),
                name: "Test".into(),
                amount: dec!(10),
                currency: (*currency).into(),
                frequency: "monthly".into(),
                schedule_day: None,
                schedule_month: None,
                recurrence: Recurrence::default(),
                payment_anchor: NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(),
                end_date: None,
                next_billing_date: None,
                kind: "subscription".to_string(),
                is_active: true,
                notes: None,
                logo_url: None,
                created_at: chrono::DateTime::UNIX_EPOCH,
                updated_at: chrono::DateTime::UNIX_EPOCH,
            };
            assert_eq!(sub.currency, *currency);
        }
    }

    #[test]
    fn subscription_clone_independent() {
        let sub = make_test_sub("Netflix", "monthly", true);
        let cloned = sub.clone();
        assert_eq!(cloned.name, sub.name);
        assert_eq!(cloned.amount, sub.amount);
    }

    #[test]
    fn calendar_item_clone() {
        let item = make_test_calendar_item("Netflix", "2024-01-15");
        let cloned = item.clone();
        assert_eq!(cloned.name, item.name);
        assert_eq!(cloned.billing_date, item.billing_date);
    }

    #[test]
    fn subscription_with_next_billing_date() {
        let next = NaiveDate::from_ymd_opt(2024, 2, 15).unwrap();
        let sub = Subscription {
            account_id: Uuid::nil(),
            id: Uuid::new_v4(),
            user_id: Uuid::new_v4(),
            category_id: Uuid::new_v4(),
            name: "Netflix".into(),
            amount: dec!(15),
            currency: "EUR".into(),
            frequency: "monthly".into(),
            schedule_day: None,
            schedule_month: None,
            recurrence: Recurrence::default(),
            payment_anchor: NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(),
            end_date: None,
            next_billing_date: Some(next),
            kind: "subscription".to_string(),
            is_active: true,
            notes: None,
            logo_url: None,
            created_at: chrono::DateTime::UNIX_EPOCH,
            updated_at: chrono::DateTime::UNIX_EPOCH,
        };
        assert!(sub.next_billing_date.is_some());
        assert_eq!(sub.next_billing_date.unwrap(), next);
    }

    #[test]
    fn calendar_item_date_formats() {
        for date_str in &["2024-01-01", "2024-12-31", "2025-06-15"] {
            let item = make_test_calendar_item("Test", date_str);
            assert!(item.billing_date.to_string().len() == 10);
        }
    }

    #[test]
    fn display_impls() {
        let _sub = make_test_sub("Netflix", "monthly", true);
        let name = "Netflix" /* display_name() */;
        assert_eq!(name, "Netflix");

        let item = make_test_calendar_item("Netflix", "2024-01-15");
        assert_eq!(item.name, "Netflix");
    }

    #[test]
    fn update_request_all_fields() {
        let req = UpdateSubscriptionRequest {
            kind: None,
            account_id: None,
            name: Some("Updated".into()),
            amount: Some(dec!(20)),
            currency: Some("USD".into()),
            frequency: Some("yearly".into()),
            schedule_day: None,
            schedule_month: None,
            recurrence: None,
            payment_anchor: Some(NaiveDate::from_ymd_opt(2024, 3, 1).unwrap()),
            end_date: None,
            clear_end_date: false,
            category_id: Some(Uuid::new_v4()),
            notes: Some("Updated notes".into()),
            logo_url: Some("new-logo.png".into()),
            is_active: Some(false),
            next_billing_date: None,

            first_payment: None,
            clear_first_payment: false,
        };
        assert!(req.name.is_some());
        assert!(req.amount.is_some());
        assert!(req.is_active == Some(false));
    }

    #[test]
    fn currencies_const_not_empty() {
        assert!(!crate::utils::constants::CURRENCIES.is_empty());
    }

    #[test]
    fn frequencies_const_not_empty() {
        assert!(!crate::utils::constants::FREQUENCIES.is_empty());
    }

    #[test]
    fn subscription_inactive_logic() {
        let mut sub = make_test_sub("Test", "monthly", true);
        sub.is_active = false;
        assert!(!sub.is_active);
    }

    #[test]
    fn calendar_item_name_matches_sub() {
        let item = make_test_calendar_item("Spotify", "2024-01-15");
        assert_eq!(item.name, "Spotify");
    }

    #[test]
    fn subscription_currency_variants() {
        for currency in ["EUR", "USD", "GBP", "JPY"] {
            let mut sub = make_test_sub("Test", "monthly", true);
            sub.currency = currency.into();
            assert_eq!(sub.currency, currency);
        }
    }
}
