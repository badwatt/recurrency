use crate::components::confirm_dialog::ConfirmDialog;
use crate::models::subscription::CalendarItem;
use crate::state::subscriptions::SUBSCRIPTIONS;
use crate::storage::Storage;
use dioxus::prelude::*;
use uuid::Uuid;

/// Confirmation modal shown before deleting a subscription. Mounted when
/// `confirm_id` is `Some`.
#[component]
pub fn DeleteSubscriptionDialog(
    mut confirm_id: Signal<Option<Uuid>>,
    calendar_items: Signal<Vec<CalendarItem>>,
    current_year: Signal<i32>,
    current_month: Signal<u32>,
) -> Element {
    let mut deleting = use_signal(|| false);
    let confirm = move |_| {
        if deleting() {
            return;
        }
        if let Some(id) = confirm_id() {
            deleting.set(true);
            spawn(async move {
                let _ = Storage::delete_subscription(&id).await;
                match Storage::list_subscriptions().await {
                    Ok(data) => SUBSCRIPTIONS.write().set_data(data),
                    Err(e) => SUBSCRIPTIONS.write().set_error(e.to_string()),
                }
                // Also refresh calendar
                let y = current_year();
                let m = current_month();
                if let Ok(items) = Storage::calendar_month(y, m).await {
                    calendar_items.set(items)
                }
                // Close after refreshing: closing unmounts this component and
                // cancels its in-flight tasks.
                confirm_id.set(None);
            });
        }
    };

    rsx! {
        ConfirmDialog {
            open: true,
            title: "Delete subscription?".to_string(),
            description: "This action cannot be undone.".to_string(),
            confirm_label: "Delete".to_string(),
            busy: deleting(),
            on_confirm: confirm,
            on_cancel: move |_| {
                if !deleting() {
                    confirm_id.set(None);
                }
            },
        }
    }
}
