//! Choosing another month must fetch and draw that month, not keep the first
//! report on screen.

use chrono::Datelike;
use dioxus::prelude::*;
use rust_decimal_macros::dec;

use super::handler_harness::{click, html, settle};

struct Fixture {
    _guard: std::sync::MutexGuard<'static, ()>,
    dir: std::path::PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let guard = crate::storage::STORAGE_TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let dir = std::env::temp_dir().join(format!(
            "recurrency-reports-period-{}",
            uuid::Uuid::new_v4()
        ));
        crate::storage::local::set_test_data_dir(dir.clone());
        crate::api::client::force_offline_for_tests();
        Self { _guard: guard, dir }
    }

    /// A charge in the month before this one, and nothing in this one.
    fn seed(&self) {
        let today = chrono::Local::now().date_naive();
        let (year, month) = if today.month() == 1 {
            (today.year() - 1, 12)
        } else {
            (today.year(), today.month() - 1)
        };
        let date = chrono::NaiveDate::from_ymd_opt(year, month, 15).expect("fixed charge date");
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("fixture runtime");
        runtime.block_on(async {
            crate::storage::Storage::create_transaction(
                &crate::models::transaction::CreateTransactionRequest {
                    name: "Previous month charge".to_string(),
                    amount: dec!(7),
                    currency: "EUR".to_string(),
                    date,
                    account_id: uuid::Uuid::nil(),
                    category_id: None,
                    notes: None,
                    logo_url: None,
                },
            )
            .await
            .expect("store the previous month charge");
        });
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        crate::storage::local::clear_test_data_dir();
        crate::api::client::reset_offline_for_tests();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn choosing_the_previous_month_loads_that_months_report() {
    let fixture = Fixture::new();
    fixture.seed();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("test runtime");
    runtime.block_on(async {
        let mut dom = VirtualDom::new(crate::pages::ReportsPage);
        dom.rebuild_in_place();
        settle(&mut dom).await;
        assert!(!html(&dom).contains("Previous month charge"));

        click(&mut dom, "Previous month").await;

        assert!(
            html(&dom).contains("Previous month charge"),
            "the previous month's charge must appear after switching"
        );
    });
}
