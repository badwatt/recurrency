//! Renders the money editor in every shape it opens in: each kind, new or
//! editing. The editor is chosen from the page's blank and saved records, so
//! this also proves the form a user sees matches the record it came from.

use dioxus::prelude::*;

use crate::components::entity_dialog::{EditKind, EditTarget, EntityDialog};
use crate::pages::money_page::blank_target;

fn seed_accounts_and_categories() {
    let account_id = uuid::Uuid::nil();
    let category_id = uuid::Uuid::nil();
    crate::state::accounts::ACCOUNTS
        .write()
        .set_data(vec![crate::models::account::Account {
            id: account_id,
            user_id: uuid::Uuid::nil(),
            name: "General".to_string(),
            icon: Some("Wallet".to_string()),
            color: Some("#6366f1".to_string()),
            is_default: true,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        }]);
    crate::state::categories::CATEGORIES.write().set_data(vec![
        crate::models::category::Category {
            id: category_id,
            user_id: uuid::Uuid::nil(),
            name: "General".to_string(),
            icon: Some("Tag".to_string()),
            color: Some("#6366f1".to_string()),
            is_system: false,
            is_default: true,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        },
    ]);
}

fn editor_target(kind: EditKind, editing: bool, automatic: bool) -> EditTarget {
    let mut target = blank_target(kind);
    if editing {
        target.has_date = true;
        target.id = Some(uuid::Uuid::new_v4());
        target.name = "Existing".to_string();
        target.amount = "42".to_string();
        target.notes = "Kept".to_string();
        target.monthly_payment = "10".to_string();
        target.date = chrono::NaiveDate::from_ymd_opt(2026, 1, 15).expect("fixed date");
    }
    if automatic {
        target.debt_type = "automatic".to_string();
    }
    target
}

#[component]
fn Editor(kind: EditKind, editing: bool, automatic: bool) -> Element {
    let target = use_signal(move || Some(editor_target(kind, editing, automatic)));
    use_hook(seed_accounts_and_categories);
    rsx! {
        EntityDialog { target, on_saved: move |_| {} }
    }
}

fn render(kind: EditKind, editing: bool, automatic: bool) -> String {
    let _guard = crate::storage::STORAGE_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    crate::api::client::force_offline_for_tests();
    let html = crate::tests::unit::handler_harness::rendered(
        Editor,
        EditorProps {
            kind,
            editing,
            automatic,
        },
    );
    crate::api::client::reset_offline_for_tests();
    html
}

#[test]
fn new_subscription_asks_for_its_first_payment() {
    let html = render(EditKind::Subscription, false, false);
    assert!(html.contains("Billing schedule"));
    // No date is assumed; the first charge is the next scheduled day unless set.
    assert!(html.contains("Add first payment"));
}

#[test]
fn editing_a_subscription_shows_the_saved_dates_and_end_date() {
    let html = render(EditKind::Subscription, true, false);
    assert!(html.contains("Existing"));
    assert!(html.contains("2026-01-15"));
    assert!(html.contains("Add end date"));
}

#[test]
fn a_budget_uses_the_same_editor_as_a_subscription() {
    let html = render(EditKind::Budget, false, false);
    assert!(html.contains("Billing schedule"));
}

#[test]
fn a_one_off_payment_asks_only_for_its_date() {
    let html = render(EditKind::OneOff, false, false);
    assert!(!html.contains("Billing schedule"));
    assert!(html.contains("Date"));
}

#[test]
fn a_manual_debt_names_its_date_first_payment() {
    let html = render(EditKind::Debt, false, false);
    assert!(html.contains("First payment"));
    assert!(!html.contains("Start date"));
    assert!(!html.contains("Monthly payment"));
}

#[test]
fn an_automatic_debt_asks_for_the_monthly_payment_and_the_schedule() {
    let html = render(EditKind::Debt, false, true);
    assert!(html.contains("Monthly payment"));
    assert!(html.contains("First payment"));
    assert!(html.contains("Billing schedule"));
    assert!(html.contains("creates a monthly subscription"));
}

#[test]
fn editing_an_automatic_debt_repeats_its_saved_values() {
    let html = render(EditKind::Debt, true, true);
    assert!(html.contains("Existing"));
    assert!(html.contains("42"));
    assert!(html.contains("Kept"));
}

#[test]
fn new_amortization_asks_for_a_debt_not_a_schedule() {
    let html = render(EditKind::Amortization, false, false);
    assert!(html.contains("Choose a debt") && !html.contains("First payment"));
}

#[test]
fn an_amortization_editor_asks_only_for_the_payment() {
    let html = render(EditKind::Amortization, false, false);
    assert!(!html.contains("Logo") && !html.contains("Currency"));
}
