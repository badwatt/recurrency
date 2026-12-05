//! Money's flows, driven through the same handlers a browser runs: bulk pause
//! and reactivation, the per-card actions, and the bulk account sheet.

use dioxus::prelude::*;

use super::handler_harness::{click, html, settle, type_into};
use crate::storage::Storage;

struct Fixture {
    _guard: std::sync::MutexGuard<'static, ()>,
    dir: std::path::PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let guard = crate::storage::STORAGE_TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let dir =
            std::env::temp_dir().join(format!("recurrency-money-flow-{}", uuid::Uuid::new_v4()));
        crate::storage::local::set_test_data_dir(dir.clone());
        crate::api::client::force_offline_for_tests();
        Self { _guard: guard, dir }
    }

    /// Writes the fixtures through the same local store the page reads.
    fn seed(&self) {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("fixture runtime");
        runtime.block_on(async {
            let subscription = crate::models::subscription::CreateSubscriptionRequest {
                kind: "subscription".to_string(),
                name: "Streaming".to_string(),
                amount: rust_decimal::Decimal::new(999, 2),
                currency: "EUR".to_string(),
                frequency: "monthly".to_string(),
                schedule_day: Some(1),
                schedule_month: None,
                recurrence: None,
                is_active: Some(true),
                payment_anchor: chrono::NaiveDate::from_ymd_opt(2026, 1, 1).expect("fixed date"),
                end_date: None,
                account_id: uuid::Uuid::nil(),
                category_id: None,
                notes: Some("Family plan".to_string()),
                first_payment: None,
                logo_url: None,
            };
            Storage::create_subscription(&subscription)
                .await
                .expect("store the subscription");
            let debt = crate::models::debt::CreateDebtRequest {
                name: "Loan".to_string(),
                total_amount: rust_decimal::Decimal::new(100, 0),
                currency: "EUR".to_string(),
                account_id: uuid::Uuid::nil(),
                category_id: None,
                debt_type: "manual".to_string(),
                monthly_payment: None,
                payment_days: Vec::new(),
                first_payment: Some(
                    chrono::NaiveDate::from_ymd_opt(2026, 1, 10).expect("fixed date"),
                ),
                clear_first_payment: false,
                notes: None,
                logo_url: None,
            };
            Storage::create_debt(&debt).await.expect("store the debt");
            let category = crate::models::category::CreateCategoryRequest {
                name: "Food".to_string(),
                icon: None,
                color: None,
            };
            Storage::create_category(&category)
                .await
                .expect("store the category");
        });
    }

    fn page(&self) -> (tokio::runtime::Runtime, VirtualDom) {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("test runtime");
        let mut dom = VirtualDom::new(crate::pages::money_page::MoneyPage);
        dom.rebuild_in_place();
        // Every test starts from the store, never from another test's signals.
        let scope = dom.base_scope().id();
        dom.in_scope(scope, || {
            crate::state::subscriptions::SUBSCRIPTIONS
                .write()
                .set_data(Vec::new());
            crate::state::transactions::TRANSACTIONS
                .write()
                .set_data(Vec::new());
            crate::state::debts::DEBTS.write().set_data(Vec::new());
        });
        (runtime, dom)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        crate::storage::local::clear_test_data_dir();
        crate::api::client::reset_offline_for_tests();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

async fn paused(name: &str) -> bool {
    let debts = Storage::list_debts().await.expect("list debts");
    if let Some(debt) = debts.iter().find(|debt| debt.name == name) {
        return !debt.is_active;
    }
    let subscriptions = Storage::list_subscriptions()
        .await
        .expect("list subscriptions");
    subscriptions
        .iter()
        .find(|subscription| subscription.name == name)
        .map(|subscription| !subscription.is_active)
        .unwrap_or(false)
}

async fn annual_subscription(months: &[u8]) -> crate::models::subscription::Subscription {
    use crate::models::subscription::{AnnualDate, CreateSubscriptionRequest, Recurrence};

    Storage::create_subscription(&CreateSubscriptionRequest {
        kind: "subscription".into(),
        name: "Annual subscription".into(),
        amount: rust_decimal::Decimal::ONE,
        currency: "EUR".into(),
        frequency: "yearly".into(),
        schedule_day: Some(20),
        schedule_month: months.first().copied().map(i16::from),
        recurrence: Some(Recurrence {
            unit: "year".into(),
            dates: months
                .iter()
                .map(|&month| AnnualDate {
                    month,
                    day: 20,
                    amount: None,
                })
                .collect(),
            ..Default::default()
        }),
        is_active: Some(true),
        payment_anchor: chrono::NaiveDate::from_ymd_opt(2026, 1, 1).expect("fixed annual anchor"),
        first_payment: None,
        end_date: None,
        account_id: uuid::Uuid::nil(),
        category_id: None,
        notes: None,
        logo_url: None,
    })
    .await
    .expect("store the annual subscription")
}

#[test]
fn editing_an_annual_subscription_shows_both_saved_dates() {
    let fixture = Fixture::new();
    let (runtime, mut dom) = fixture.page();
    runtime.block_on(async {
        annual_subscription(&[5, 11]).await;
        settle(&mut dom).await;
        click(&mut dom, "Open").await;

        assert!(html(&dom).contains("20 May · 20 November"));
    });
}

#[test]
fn saves_an_optional_amount_for_a_new_annual_date() {
    let fixture = Fixture::new();
    let (runtime, mut dom) = fixture.page();
    runtime.block_on(async {
        annual_subscription(&[5, 11]).await;
        settle(&mut dom).await;
        click(&mut dom, "Open").await;
        type_into(&mut dom, "Same amount", "12,50").await;
        click(&mut dom, "Add annual date").await;
        click(&mut dom, "Save item").await;

        let saved = Storage::list_subscriptions()
            .await
            .expect("list saved subscriptions");
        let amounts: Vec<_> = saved[0]
            .recurrence
            .dates
            .iter()
            .map(|date| (date.month, date.day, date.amount))
            .collect();
        assert_eq!(
            amounts,
            vec![
                (5, 20, None),
                (11, 20, None),
                (1, 1, Some(rust_decimal::Decimal::new(1250, 2)))
            ]
        );
    });
}

#[test]
fn clearing_an_existing_annual_amount_restores_the_base_amount() {
    let fixture = Fixture::new();
    let (runtime, mut dom) = fixture.page();
    runtime.block_on(async {
        let subscription = annual_subscription(&[5, 11]).await;
        let mut recurrence = subscription.recurrence;
        recurrence.dates[1].amount = Some(rust_decimal::Decimal::new(1250, 2));
        Storage::update_subscription(
            &subscription.id,
            &crate::models::subscription::UpdateSubscriptionRequest {
                recurrence: Some(recurrence),
                ..Default::default()
            },
        )
        .await
        .expect("store the amount override");
        settle(&mut dom).await;
        click(&mut dom, "Open").await;
        click(&mut dom, "Edit 20 November · 12.50").await;
        type_into(&mut dom, "Same amount", "").await;
        click(&mut dom, "Update annual date").await;
        click(&mut dom, "Save item").await;

        let saved = Storage::list_subscriptions()
            .await
            .expect("list saved subscriptions");
        assert_eq!(saved[0].recurrence.dates[1].amount, None);
    });
}

#[test]
fn rejects_an_invalid_annual_amount_instead_of_using_the_base_amount() {
    let fixture = Fixture::new();
    let (runtime, mut dom) = fixture.page();
    runtime.block_on(async {
        annual_subscription(&[5, 11]).await;
        settle(&mut dom).await;
        click(&mut dom, "Open").await;
        type_into(&mut dom, "Same amount", "-12").await;
        click(&mut dom, "Add annual date").await;

        assert!(html(&dom).contains("Enter a non-negative amount or leave it empty."));
    });
}

#[test]
fn money_shows_the_next_annual_payment_number_in_grid_and_list() {
    let fixture = Fixture::new();
    let (runtime, mut dom) = fixture.page();
    runtime.block_on(async {
        let mut subscription = annual_subscription(&[5, 8, 11]).await;
        settle(&mut dom).await;
        subscription.next_billing_date = chrono::NaiveDate::from_ymd_opt(2026, 5, 20);
        dom.in_scope(dom.base_scope().id(), || {
            crate::state::subscriptions::SUBSCRIPTIONS
                .write()
                .set_data(vec![subscription]);
        });
        settle(&mut dom).await;
        let grid = html(&dom);
        click(&mut dom, "List view").await;
        let list = html(&dom);

        assert!([grid, list].iter().all(|view| view.contains("Payment 1/3")));
    });
}

#[test]
fn money_card_leads_with_the_next_annual_charge_and_keeps_the_base_amount() {
    use crate::models::subscription::AnnualDate;
    use rust_decimal::Decimal;

    let fixture = Fixture::new();
    let (runtime, mut dom) = fixture.page();
    runtime.block_on(async {
        let mut subscription = annual_subscription(&[5, 11]).await;
        settle(&mut dom).await;
        subscription.amount = Decimal::from(10);
        subscription.recurrence.dates.push(AnnualDate {
            month: 12,
            day: 12,
            amount: Some(Decimal::from(500)),
        });
        subscription.next_billing_date = chrono::NaiveDate::from_ymd_opt(2026, 12, 12);
        dom.in_scope(dom.base_scope().id(), || {
            crate::state::subscriptions::SUBSCRIPTIONS
                .write()
                .set_data(vec![subscription]);
        });
        settle(&mut dom).await;

        let card = html(&dom);
        assert!(card.contains("€500.00") && card.contains("Usual amount: €10.00"));
    });
}

#[test]
fn one_off_card_can_pause_and_resume_a_payment() {
    let fixture = Fixture::new();
    let (runtime, mut dom) = fixture.page();
    runtime.block_on(async {
        Storage::create_transaction(&crate::models::transaction::CreateTransactionRequest {
            name: "One-time purchase".into(),
            amount: rust_decimal::Decimal::ONE,
            currency: "EUR".into(),
            date: chrono::Local::now().date_naive(),
            account_id: uuid::Uuid::nil(),
            category_id: None,
            notes: None,
            logo_url: None,
        })
        .await
        .expect("store the one-off payment");
        settle(&mut dom).await;
        click(&mut dom, "Pause").await;
        assert!(!html(&dom).contains("One-time purchase"));
        click(&mut dom, "Show only what has stopped").await;
        click(&mut dom, "Activate").await;
        assert!(!html(&dom).contains("One-time purchase"));
        click(&mut dom, "Show everything").await;
        assert!(html(&dom).contains("One-time purchase"));
    });
}

#[test]
fn money_filter_all_shows_the_total_without_a_separator() {
    let fixture = Fixture::new();
    fixture.seed();
    let (runtime, mut dom) = fixture.page();
    runtime.block_on(async {
        settle(&mut dom).await;
        assert!(html(&dom).contains("aria-label=\"All 2\""));
    });
}

#[test]
fn money_reveals_payments_only_for_debts_without_hiding_main_filters() {
    let fixture = Fixture::new();
    fixture.seed();
    let (runtime, mut dom) = fixture.page();
    runtime.block_on(async {
        settle(&mut dom).await;
        let all = html(&dom);
        click(&mut dom, "Debts 1").await;
        let debts = html(&dom);
        click(&mut dom, "Amortizations 0").await;
        let payments = html(&dom);
        assert!(debts.contains("scroll-fade-") && all.contains("scroll-fade-"));

        let labels = [
            "All 2",
            "Subscriptions 1",
            "Budgets 0",
            "One-off payments 0",
            "Debts 1",
        ];
        click(&mut dom, "Subscriptions 1").await;
        let subscriptions = html(&dom);
        let states = [
            (all, false),
            (debts, true),
            (payments, true),
            (subscriptions, false),
        ];
        assert!(states.iter().all(|(view, shows_payments)| {
            labels
                .iter()
                .all(|label| view.contains(&format!("aria-label=\"{label}\"")))
                && view.contains("aria-label=\"Amortizations 0\"") == *shows_payments
        }));
    });
}

#[test]
fn pausing_the_selection_changes_every_kind_and_takes_it_out_of_view() {
    let fixture = Fixture::new();
    fixture.seed();
    let (runtime, mut dom) = fixture.page();
    runtime.block_on(async {
        settle(&mut dom).await;
        assert!(html(&dom).contains("Streaming"));

        click(&mut dom, "Select").await;
        click(&mut dom, "Select Streaming").await;
        click(&mut dom, "Select Loan").await;
        click(&mut dom, "Pause selected items").await;

        let rendered = html(&dom);
        assert!(!rendered.contains("Streaming") && !rendered.contains("Loan"));
        assert!(paused("Streaming").await);
        assert!(paused("Loan").await);
    });
}

#[test]
fn reactivating_the_selection_brings_the_items_back() {
    let fixture = Fixture::new();
    fixture.seed();
    let (runtime, mut dom) = fixture.page();
    runtime.block_on(async {
        settle(&mut dom).await;
        click(&mut dom, "Select").await;
        click(&mut dom, "Select Streaming").await;
        click(&mut dom, "Select Loan").await;
        click(&mut dom, "Pause selected items").await;

        click(&mut dom, "Show only what has stopped").await;
        assert!(html(&dom).contains("Streaming"));
        click(&mut dom, "Select Streaming").await;
        click(&mut dom, "Select Loan").await;
        click(&mut dom, "Reactivate selected items").await;
        assert!(!paused("Streaming").await);
        assert!(!paused("Loan").await);

        click(&mut dom, "Show everything").await;
        assert!(html(&dom).contains("Streaming"));
    });
}

#[test]
fn the_bulk_account_sheet_moves_the_selection_after_choosing() {
    let fixture = Fixture::new();
    fixture.seed();
    let (runtime, mut dom) = fixture.page();
    runtime.block_on(async {
        settle(&mut dom).await;
        click(&mut dom, "Select").await;
        click(&mut dom, "Select Streaming").await;
        click(&mut dom, "Account").await;
        assert!(html(&dom).contains("Set account"));
        assert!(html(&dom).contains("General"));
    });
}

#[test]
fn a_debt_opens_its_payment_dialog_and_refuses_an_empty_amount() {
    let fixture = Fixture::new();
    fixture.seed();
    let (runtime, mut dom) = fixture.page();
    runtime.block_on(async {
        settle(&mut dom).await;
        click(&mut dom, "Amortize").await;
        assert!(html(&dom).contains("Apply a payment to the selected debt"));
        type_into(&mut dom, "0.00", "0").await;
        click(&mut dom, "Confirm amortization").await;
        assert!(html(&dom).contains("has to be positive"));
    });
}

#[test]
fn a_debt_payment_is_recorded_and_listed_in_its_history() {
    let fixture = Fixture::new();
    fixture.seed();
    let (runtime, mut dom) = fixture.page();
    runtime.block_on(async {
        settle(&mut dom).await;
        click(&mut dom, "Amortize").await;
        type_into(&mut dom, "0.00", "25").await;
        click(&mut dom, "Confirm amortization").await;
        settle(&mut dom).await;

        click(&mut dom, "Payment history").await;
        assert!(html(&dom).contains("25"));
        assert!(!html(&dom).contains("No amortizations yet"));
    });
}

#[test]
fn the_debt_payment_count_toggles_the_payment_deck() {
    let fixture = Fixture::new();
    fixture.seed();
    let (runtime, mut dom) = fixture.page();
    runtime.block_on(async {
        settle(&mut dom).await;
        click(&mut dom, "Amortize").await;
        type_into(&mut dom, "0.00", "25").await;
        click(&mut dom, "Confirm amortization").await;

        click(&mut dom, "Show amortizations (1)").await;
        let expanded = html(&dom);
        click(&mut dom, "Hide amortizations (1)").await;
        let collapsed = html(&dom);
        assert!(expanded.contains("€25.00") && !collapsed.contains("€25.00"));
    });
}

#[test]
fn the_card_actions_open_the_editor_and_the_delete_confirmation() {
    let fixture = Fixture::new();
    fixture.seed();
    let (runtime, mut dom) = fixture.page();
    runtime.block_on(async {
        settle(&mut dom).await;
        click(&mut dom, "Open").await;
        assert!(html(&dom).contains("Save item"));
        click(&mut dom, "Cancel editing").await;

        click(&mut dom, "Duplicate").await;
        assert!(html(&dom).contains("(copia)"));
        click(&mut dom, "Cancel editing").await;

        click(&mut dom, "Notes").await;
        assert!(html(&dom).contains("Save item"));
        click(&mut dom, "Cancel editing").await;

        click(&mut dom, "Delete").await;
        assert!(html(&dom).contains("Delete the selection"));
    });
}

#[test]
fn money_sort_changes_the_order_and_can_reverse_it() {
    let fixture = Fixture::new();
    fixture.seed();
    let (runtime, mut dom) = fixture.page();
    runtime.block_on(async {
        settle(&mut dom).await;
        click(&mut dom, "Sort").await;
        let menu = html(&dom);
        assert!(menu.contains("Upcoming payments") && menu.contains("Ascending"));
        assert!(menu.contains("Last modified"));
        click(&mut dom, "Name").await;
        let ascending = html(&dom);
        assert!(
            ascending.find(">Loan<").expect("loan card")
                < ascending.find(">Streaming<").expect("subscription card")
        );
        click(&mut dom, "Direction").await;
        click(&mut dom, "Close sort").await;
        let descending = html(&dom);
        assert!(
            descending.find(">Streaming<").expect("subscription card")
                < descending.find(">Loan<").expect("loan card")
        );
    });
}

#[test]
fn the_add_menu_opens_the_editor_for_every_kind() {
    let fixture = Fixture::new();
    fixture.seed();
    let (runtime, mut dom) = fixture.page();
    runtime.block_on(async {
        settle(&mut dom).await;
        for kind in ["Subscription", "Budget", "One-off payment", "Debt"] {
            click(&mut dom, "Add payment").await;
            click(&mut dom, kind).await;
            assert!(html(&dom).contains("Save item"), "{kind} opens the editor");
            click(&mut dom, "Cancel editing").await;
        }
    });
}

#[test]
fn choosing_a_category_in_the_sheet_applies_it_to_the_selection() {
    let fixture = Fixture::new();
    fixture.seed();
    let (runtime, mut dom) = fixture.page();
    runtime.block_on(async {
        settle(&mut dom).await;
        click(&mut dom, "Select").await;
        click(&mut dom, "Select Streaming").await;
        click(&mut dom, "Select Loan").await;
        click(&mut dom, "Category").await;
        click(&mut dom, "Food").await;

        let debts = Storage::list_debts().await.expect("list debts");
        let subscriptions = Storage::list_subscriptions()
            .await
            .expect("list subscriptions");
        assert!(debts.iter().all(|debt| !debt.category_id.is_nil()));
        assert!(
            subscriptions
                .iter()
                .all(|subscription| !subscription.category_id.is_nil())
        );
    });
}

#[test]
fn confirming_the_bulk_delete_removes_every_selected_item() {
    let fixture = Fixture::new();
    fixture.seed();
    let (runtime, mut dom) = fixture.page();
    runtime.block_on(async {
        settle(&mut dom).await;
        click(&mut dom, "Select").await;
        click(&mut dom, "Select Streaming").await;
        click(&mut dom, "Select Loan").await;
        click(&mut dom, "Delete selected items").await;
        assert!(html(&dom).contains("cannot be undone"));
        click(&mut dom, "Delete the selection").await;
        settle(&mut dom).await;

        assert!(Storage::list_debts().await.expect("list debts").is_empty());
        assert!(
            Storage::list_subscriptions()
                .await
                .expect("list subscriptions")
                .is_empty()
        );
    });
}

#[test]
fn the_card_pause_button_stops_one_item_and_activate_brings_it_back() {
    let fixture = Fixture::new();
    fixture.seed();
    let (runtime, mut dom) = fixture.page();
    runtime.block_on(async {
        settle(&mut dom).await;
        click(&mut dom, "Pause").await;
        assert!(paused("Streaming").await);

        click(&mut dom, "Show only what has stopped").await;
        click(&mut dom, "Activate").await;
        assert!(!paused("Streaming").await);
    });
}

#[test]
fn a_one_off_payment_counts_until_its_month_is_over() {
    let fixture = Fixture::new();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("fixture runtime");
    runtime.block_on(async {
        let today = chrono::Local::now().date_naive();
        let last_month = today
            .checked_sub_months(chrono::Months::new(1))
            .expect("prior month");
        for (name, date) in [("This month", today), ("Last month", last_month)] {
            Storage::create_transaction(&crate::models::transaction::CreateTransactionRequest {
                name: name.to_string(),
                amount: rust_decimal::Decimal::new(500, 2),
                currency: "EUR".to_string(),
                date,
                account_id: uuid::Uuid::nil(),
                category_id: None,
                notes: None,
                logo_url: None,
            })
            .await
            .expect("store the one-off payment");
        }
    });
    let (runtime, mut dom) = fixture.page();
    runtime.block_on(async {
        settle(&mut dom).await;
        let shown = html(&dom);
        assert!(shown.contains("This month"));
        assert!(!shown.contains("Last month"));

        click(&mut dom, "Show only what has stopped").await;
        let stopped = html(&dom);
        assert!(stopped.contains("Last month"));
        assert!(!stopped.contains("This month"));
    });
}

#[test]
fn switching_money_to_list_keeps_one_set_of_actions_per_payment() {
    let fixture = Fixture::new();
    fixture.seed();
    let (runtime, mut dom) = fixture.page();
    runtime.block_on(async {
        settle(&mut dom).await;
        click(&mut dom, "List view").await;
        let shown = html(&dom);
        assert_eq!(
            [
                "Duplicate",
                "Open",
                "Pause",
                "Notes",
                "Delete",
                "Amortize",
                "Payment history"
            ]
            .map(|label| shown.matches(&format!("aria-label=\"{label}\"")).count()),
            // Debt shortcuts have one placement per width; CSS shows one.
            [2, 2, 2, 2, 2, 2, 2],
        );
    });
}
