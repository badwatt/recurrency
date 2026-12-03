//! The debt form, driven the way a person fills it: open, validate, switch to
//! an automatic plan, and close.

use dioxus::prelude::*;

use super::handler_harness::{click, html, settle, type_into};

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
            std::env::temp_dir().join(format!("recurrency-debt-form-{}", uuid::Uuid::new_v4()));
        crate::storage::local::set_test_data_dir(dir.clone());
        crate::api::client::force_offline_for_tests();
        Self { _guard: guard, dir }
    }

    fn page(&self) -> (tokio::runtime::Runtime, VirtualDom) {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("test runtime");
        let mut dom = VirtualDom::new(crate::pages::debts_page::DebtsPage);
        dom.rebuild_in_place();
        let scope = dom.base_scope().id();
        dom.in_scope(scope, || {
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

#[test]
fn the_form_refuses_a_debt_without_a_name() {
    let fixture = Fixture::new();
    let (runtime, mut dom) = fixture.page();
    runtime.block_on(async {
        settle(&mut dom).await;
        click(&mut dom, "Add debt").await;
        assert!(html(&dom).contains("Add Debt"));
        click(&mut dom, "Save debt").await;
        assert!(html(&dom).contains("Name is required"));
    });
}

#[test]
fn a_manual_debt_is_created_from_the_form() {
    let fixture = Fixture::new();
    let (runtime, mut dom) = fixture.page();
    runtime.block_on(async {
        settle(&mut dom).await;
        click(&mut dom, "Add debt").await;
        type_into(&mut dom, "Mortgage, car loan…", "Mortgage").await;
        type_into(&mut dom, "1200", "1200").await;
        click(&mut dom, "Save debt").await;

        let debts = crate::storage::Storage::list_debts()
            .await
            .expect("list debts");
        assert_eq!(debts.len(), 1);
        assert_eq!(debts[0].name, "Mortgage");
    });
}

#[test]
fn the_automatic_plan_asks_for_its_monthly_payment_and_first_payment() {
    let fixture = Fixture::new();
    let (runtime, mut dom) = fixture.page();
    runtime.block_on(async {
        settle(&mut dom).await;
        click(&mut dom, "Add debt").await;
        assert!(!html(&dom).contains("Monthly payment"));

        // The type is a select; the automatic option is the second row.
        click(&mut dom, "Select...").await;
        click(&mut dom, "Automatic — paid month by month").await;
        assert!(html(&dom).contains("Monthly payment"));
        click(&mut dom, "Cancel the debt").await;
        assert!(!html(&dom).contains("Cancel the debt"));
    });
}
