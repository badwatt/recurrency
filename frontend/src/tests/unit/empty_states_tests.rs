//! Empty states use the same structure as the old one-off list.

#[test]
fn empty_states_share_the_transactions_card_layout() {
    for source in [
        include_str!("../../pages/accounts_page.rs"),
        include_str!("../../pages/categories_page.rs"),
    ] {
        assert!(source.contains("EmptyState"));
    }
}
