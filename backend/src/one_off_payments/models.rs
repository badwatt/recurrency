use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct OneOffPayment {
    pub id: Uuid,
    pub user_id: Uuid,
    pub account_id: Uuid,
    pub category_id: Uuid,
    pub name: String,
    pub amount: Decimal,
    pub currency: String,
    pub date: NaiveDate,
    pub notes: Option<String>,
    pub logo_url: Option<String>,
    /// Whether this payment is excluded from pending charges.
    #[serde(default)]
    pub is_paused: bool,
    /// Set when a manual debt payment produced this row.
    #[sqlx(default)]
    pub debt_payment_id: Option<Uuid>,
    #[sqlx(default)]
    pub debt_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateOneOffPaymentRequest {
    pub name: String,
    pub amount: Decimal,
    pub currency: String,
    pub date: NaiveDate,
    #[serde(default)]
    pub account_id: Uuid,
    pub category_id: Option<Uuid>,
    pub notes: Option<String>,
    pub logo_url: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateOneOffPaymentRequest {
    pub name: Option<String>,
    pub amount: Option<Decimal>,
    pub currency: Option<String>,
    pub date: Option<NaiveDate>,
    pub account_id: Option<Uuid>,
    pub category_id: Option<Uuid>,
    pub notes: Option<String>,
    pub logo_url: Option<String>,
    /// Set only when changing the stored pause state.
    pub is_paused: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct OneOffPaymentResponse {
    pub id: Uuid,
    pub user_id: Uuid,
    pub account_id: Uuid,
    pub category_id: Uuid,
    pub name: String,
    pub amount: Decimal,
    pub currency: String,
    pub date: NaiveDate,
    pub notes: Option<String>,
    pub logo_url: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub is_paused: bool,
    /// Set when a manual debt payment produced this row.
    pub debt_payment_id: Option<Uuid>,
    pub debt_id: Option<Uuid>,
}

impl From<OneOffPayment> for OneOffPaymentResponse {
    fn from(t: OneOffPayment) -> Self {
        Self {
            id: t.id,
            user_id: t.user_id,
            account_id: t.account_id,
            category_id: t.category_id,
            name: t.name,
            amount: t.amount,
            currency: t.currency,
            date: t.date,
            notes: t.notes,
            logo_url: t.logo_url,
            is_paused: t.is_paused,
            debt_payment_id: t.debt_payment_id,
            debt_id: t.debt_id,
            created_at: t.created_at,
            updated_at: t.updated_at,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_transaction_request_fields() {
        let req = CreateOneOffPaymentRequest {
            account_id: Uuid::new_v4(),
            name: "Coffee".to_string(),
            amount: Decimal::from(450),
            currency: "EUR".to_string(),
            date: NaiveDate::from_ymd_opt(2024, 6, 15).unwrap(),
            category_id: None,
            notes: Some("Morning coffee".to_string()),
            logo_url: None,
        };
        assert_eq!(req.name, "Coffee");
        assert!(req.category_id.is_none());
    }

    #[test]
    fn update_transaction_all_none() {
        let req = UpdateOneOffPaymentRequest {
            is_paused: None,
            account_id: None,
            name: None,
            amount: None,
            currency: None,
            date: None,
            category_id: None,
            notes: None,
            logo_url: None,
        };
        assert!(req.name.is_none());
        assert!(req.amount.is_none());
    }

    #[test]
    fn update_transaction_some_fields() {
        let req = UpdateOneOffPaymentRequest {
            is_paused: None,
            name: Some("New Name".to_string()),
            amount: Some(Decimal::TEN),
            currency: None,
            date: Some(NaiveDate::from_ymd_opt(2025, 1, 1).unwrap()),
            account_id: None,
            category_id: None,
            notes: Some("Updated notes".to_string()),
            logo_url: None,
        };
        assert_eq!(req.name.as_deref(), Some("New Name"));
        assert_eq!(req.notes.as_deref(), Some("Updated notes"));
    }

    #[test]
    fn one_off_payment_response_serialization() {
        let uid = Uuid::new_v4();
        let user_id = Uuid::new_v4();
        let cat_id = Uuid::new_v4();
        let resp = OneOffPaymentResponse {
            debt_payment_id: None,
            debt_id: None,
            is_paused: false,
            account_id: Uuid::new_v4(),
            id: uid,
            user_id,
            category_id: cat_id,
            name: "Groceries".to_string(),
            amount: Decimal::from(5000),
            currency: "USD".to_string(),
            date: NaiveDate::from_ymd_opt(2024, 3, 10).unwrap(),
            notes: None,
            logo_url: None,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        let json = serde_json::to_value(&resp).unwrap();
        assert_eq!(json["name"], "Groceries");
        assert!(json.get("date").is_some());
    }

    #[test]
    fn one_off_payment_from_transaction_response() {
        let uid = Uuid::new_v4();
        let user_id = Uuid::new_v4();
        let cat_id = Uuid::new_v4();
        let t = OneOffPayment {
            debt_payment_id: None,
            debt_id: None,
            is_paused: false,
            account_id: Uuid::new_v4(),
            id: uid,
            user_id,
            category_id: cat_id,
            name: "Coffee".to_string(),
            amount: Decimal::from(450),
            currency: "EUR".to_string(),
            date: NaiveDate::from_ymd_opt(2024, 1, 15).unwrap(),
            notes: Some("latte".to_string()),
            logo_url: Some("https://logo.com/c.png".to_string()),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        let resp = OneOffPaymentResponse::from(t);
        assert_eq!(resp.id, uid);
        assert_eq!(resp.name, "Coffee");
        assert_eq!(resp.notes, Some("latte".to_string()));
    }

    #[test]
    fn create_transaction_request_missing_optional() {
        let req = CreateOneOffPaymentRequest {
            name: "Gas".to_string(),
            amount: Decimal::from(5000),
            currency: "USD".to_string(),
            date: NaiveDate::from_ymd_opt(2024, 6, 1).unwrap(),
            account_id: Uuid::new_v4(),
            category_id: None,
            notes: None,
            logo_url: None,
        };
        assert!(req.category_id.is_none());
        assert!(req.notes.is_none());
    }

    #[test]
    fn one_off_payment_with_logo_url() {
        let t = OneOffPayment {
            debt_payment_id: None,
            debt_id: None,
            is_paused: false,
            account_id: Uuid::new_v4(),
            id: Uuid::new_v4(),
            user_id: Uuid::new_v4(),
            category_id: Uuid::new_v4(),
            name: "Amazon".to_string(),
            amount: Decimal::from(4999),
            currency: "USD".to_string(),
            date: NaiveDate::from_ymd_opt(2024, 6, 15).unwrap(),
            notes: Some("Prime membership".to_string()),
            logo_url: Some("https://logo.com/amazon.png".to_string()),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        assert!(t.logo_url.is_some());
        assert!(t.notes.is_some());
    }

    #[test]
    fn one_off_payment_without_optional_fields() {
        let t = OneOffPayment {
            debt_payment_id: None,
            debt_id: None,
            is_paused: false,
            account_id: Uuid::new_v4(),
            id: Uuid::new_v4(),
            user_id: Uuid::new_v4(),
            category_id: Uuid::new_v4(),
            name: "Coffee".to_string(),
            amount: Decimal::from(450),
            currency: "EUR".to_string(),
            date: NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(),
            notes: None,
            logo_url: None,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        assert!(t.notes.is_none());
        assert!(t.logo_url.is_none());
    }

    #[test]
    fn create_transaction_with_category_id() {
        let cat_id = Uuid::new_v4();
        let req = CreateOneOffPaymentRequest {
            name: "Dinner".to_string(),
            amount: Decimal::from(7500),
            currency: "USD".to_string(),
            date: NaiveDate::from_ymd_opt(2024, 6, 15).unwrap(),
            account_id: Uuid::new_v4(),
            category_id: Some(cat_id),
            notes: Some("Restaurant".to_string()),
            logo_url: None,
        };
        assert_eq!(req.category_id, Some(cat_id));
        assert_eq!(req.notes.as_deref(), Some("Restaurant"));
    }

    #[test]
    fn update_transaction_with_logo_url() {
        let req = UpdateOneOffPaymentRequest {
            is_paused: None,
            account_id: None,
            name: None,
            amount: None,
            currency: None,
            date: None,
            category_id: None,
            notes: None,
            logo_url: Some("https://logo.com/new.png".to_string()),
        };
        assert!(req.logo_url.is_some());
    }

    #[test]
    fn one_off_payment_response_with_notes_and_logo() {
        let resp = OneOffPaymentResponse {
            debt_payment_id: None,
            debt_id: None,
            is_paused: false,
            account_id: Uuid::new_v4(),
            id: Uuid::new_v4(),
            user_id: Uuid::new_v4(),
            category_id: Uuid::new_v4(),
            name: "Grocery".to_string(),
            amount: Decimal::from(8500),
            currency: "GBP".to_string(),
            date: NaiveDate::from_ymd_opt(2024, 3, 10).unwrap(),
            notes: Some("Weekly shopping".to_string()),
            logo_url: Some("https://logo.com/store.png".to_string()),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        let json = serde_json::to_value(&resp).unwrap();
        assert_eq!(json["notes"], "Weekly shopping");
        assert!(json["logo_url"].is_string());
    }

    #[test]
    fn one_off_payment_response_from_transaction_roundtrip() {
        let uid = Uuid::new_v4();
        let user_id = Uuid::new_v4();
        let cat_id = Uuid::new_v4();
        let t = OneOffPayment {
            debt_payment_id: None,
            debt_id: None,
            is_paused: false,
            id: uid,
            user_id,
            account_id: Uuid::new_v4(),
            category_id: cat_id,
            name: "Lunch".to_string(),
            amount: Decimal::from(1200),
            currency: "JPY".to_string(),
            date: NaiveDate::from_ymd_opt(2024, 6, 20).unwrap(),
            notes: None,
            logo_url: None,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        let resp = OneOffPaymentResponse::from(t);
        assert_eq!(resp.id, uid);
        assert_eq!(resp.name, "Lunch");
        assert_eq!(resp.currency, "JPY");
        assert_eq!(resp.category_id, cat_id);
        assert!(resp.notes.is_none());
        assert!(resp.logo_url.is_none());
    }
}
