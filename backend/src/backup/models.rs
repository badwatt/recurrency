use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::accounts::models::Account;
use crate::categories::models::Category;
use crate::debts::models::{Debt, DebtPayment};
use crate::one_off_payments::models::OneOffPayment;
use crate::subscriptions::models::Subscription;

pub const BACKUP_FORMAT_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserBackup {
    pub format_version: u32,
    pub app_version: String,
    pub exported_at: DateTime<Utc>,
    pub accounts: Vec<Account>,
    pub categories: Vec<Category>,
    pub subscriptions: Vec<Subscription>,
    // The wire keeps the name the Dioxus build and the exports already use.
    #[serde(rename = "one_off_payments")]
    pub one_off_payments: Vec<OneOffPayment>,
    pub debts: Vec<Debt>,
    pub debt_payments: Vec<DebtPayment>,
}

#[derive(Debug, Serialize)]
pub struct ImportResult {
    pub accounts: usize,
    pub categories: usize,
    pub subscriptions: usize,
    #[serde(rename = "one_off_payments")]
    pub one_off_payments: usize,
    pub debts: usize,
    pub debt_payments: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_format_is_versioned() {
        assert_eq!(BACKUP_FORMAT_VERSION, 1);
    }

    #[test]
    fn import_result_counts_are_serializable() {
        let result = ImportResult {
            accounts: 1,
            categories: 2,
            subscriptions: 3,
            one_off_payments: 4,
            debts: 5,
            debt_payments: 6,
        };
        let json = serde_json::to_value(result).unwrap();
        assert_eq!(json["debts"], 5);
    }
}
