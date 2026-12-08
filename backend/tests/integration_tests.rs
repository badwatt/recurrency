#![cfg(feature = "integration-tests")]
//! Integration tests for auth, subscriptions, and categories with real database.
//!
//! Requires TEST_DATABASE_URL env var or .env.test file.
//! Run with: TEST_DATABASE_URL=postgres://... cargo test --test integration_tests

use chrono::{DateTime, Datelike, NaiveDate, Utc};
use rust_decimal::Decimal;
use sqlx::PgPool;
use uuid::Uuid;

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, header::AUTHORIZATION},
};
use backend::accounts::models::{CreateAccountRequest, UpdateAccountRequest};
use backend::accounts::service::AccountService;
use backend::admin::service::{AdminServiceTrait, SqlxAdminService};
use backend::ai::models::{AiModelsRequest, AiTranscriptionRequest, UpdateAiSettingsRequest};
use backend::ai::service::{AiServiceTrait, SqlxAiService};
use backend::auth::models::{CreateUserRequest, LoginRequest, UpdateSettingsRequest};
use backend::auth::service::{AuthService, AuthServiceTrait, SqlxAuthService};
use backend::categories::models::CreateCategoryRequest;
use backend::categories::service::CategoryService;
use backend::cli::{AdminAction, AdminArgs};
use backend::debts::models::{CreateDebtRequest, PaymentSource, RecordDebtPaymentRequest};
use backend::debts::service::DebtService;
use backend::notifications::channels::{
    MASKED_VALUE, NotificationProvider, UpdateNotificationChannelRequest,
    UpdateSummaryNotificationSettingsRequest,
};
use backend::notifications::scheduler;
use backend::notifications::settings::{
    NotificationSettingsServiceTrait, SqlxNotificationSettingsService,
};
use backend::one_off_payments::models::CreateOneOffPaymentRequest;
use backend::one_off_payments::service::OneOffPaymentService;
use backend::preferences::models::UpdatePreferencesRequest;
use backend::preferences::service::SqlxPreferencesService;
use backend::reports::service::ReportService;
use backend::shared::app_state::AppState;
use backend::shared::error::AppError;
use backend::subscriptions::models::{CreateSubscriptionRequest, UpdateSubscriptionRequest};
use backend::subscriptions::service::SubscriptionService;

// ── Test Fixtures ─────────────────────────────────────────────────────────────

/// Creates a test user and returns (user_id, token)
async fn create_test_user(pool: &PgPool) -> (Uuid, String) {
    let email = format!("test_{}@integration.test", Uuid::new_v4());
    let req = CreateUserRequest {
        email: email.clone(),
        password: "testpassword123".to_string(),
        name: "Test User".to_string(),
    };
    let auth_response = AuthService::register(pool, req)
        .await
        .expect("Failed to register user");

    // Auto-verify since SMTP not configured in tests
    sqlx::query("UPDATE users SET verified = true WHERE id = $1")
        .bind(auth_response.user.id)
        .execute(pool)
        .await
        .expect("Failed to verify user");

    // Re-login to get valid token
    let login_req = LoginRequest {
        email,
        password: "testpassword123".to_string(),
    };
    let auth_response = AuthService::login(pool, login_req)
        .await
        .expect("Failed to login");

    (auth_response.user.id, auth_response.token)
}

/// Creates a subscription via service
async fn create_subscription(
    pool: &PgPool,
    user_id: Uuid,
    name: &str,
    amount: Decimal,
    frequency: &str,
) -> backend::subscriptions::models::Subscription {
    let req = CreateSubscriptionRequest {
        name: name.to_string(),
        amount,
        currency: "USD".to_string(),
        frequency: frequency.to_string(),
        schedule_day: None,
        schedule_month: None,
        recurrence: None,
        is_active: None,
        payment_anchor: NaiveDate::from_ymd_opt(2024, 1, 15).unwrap(),
        end_date: None,
        account_id: Uuid::nil(),
        category_id: None,
        notes: None,
        first_payment: None,
        kind: "subscription".to_string(),
        logo_url: None,
    };
    SubscriptionService::create(pool, user_id, req)
        .await
        .unwrap()
}

async fn create_subscription_with_date(
    pool: &PgPool,
    user_id: Uuid,
    name: &str,
    amount: Decimal,
    frequency: &str,
    payment_anchor: NaiveDate,
) -> backend::subscriptions::models::Subscription {
    let req = CreateSubscriptionRequest {
        name: name.to_string(),
        amount,
        currency: "USD".to_string(),
        frequency: frequency.to_string(),
        schedule_day: None,
        schedule_month: None,
        recurrence: None,
        is_active: None,
        payment_anchor,
        end_date: None,
        account_id: Uuid::nil(),
        category_id: None,
        notes: None,
        first_payment: None,
        kind: "subscription".to_string(),
        logo_url: None,
    };
    SubscriptionService::create(pool, user_id, req)
        .await
        .unwrap()
}

// ── Auth Tests ─────────────────────────────────────────────────────────────────

#[sqlx::test]
async fn settings_update_changes_email(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let service = SqlxAuthService::new(pool.clone());
    let next_email = format!("changed_{}@test.com", Uuid::new_v4());

    let user = service
        .update_settings(
            user_id,
            UpdateSettingsRequest {
                email: Some(next_email.clone()),
                avatar: None,
                name: Some("Changed".to_string()),
                currency: None,
            },
        )
        .await
        .unwrap();

    assert_eq!(user.email, next_email);
    assert_eq!(user.name.as_deref(), Some("Changed"));
}

#[sqlx::test]
async fn settings_update_rejects_duplicate_email(pool: PgPool) {
    let (first_id, _) = create_test_user(&pool).await;
    let (_, _) = create_test_user(&pool).await;
    let second_email: String = sqlx::query_scalar("SELECT email FROM users WHERE id <> $1 LIMIT 1")
        .bind(first_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    let service = SqlxAuthService::new(pool.clone());

    let result = service
        .update_settings(
            first_id,
            UpdateSettingsRequest {
                email: Some(second_email),
                avatar: None,
                name: None,
                currency: None,
            },
        )
        .await;

    assert!(matches!(result, Err(AppError::Conflict(_))));
}

#[sqlx::test]
async fn settings_update_stores_and_clears_avatar(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let service = SqlxAuthService::new(pool.clone());
    let avatar = "data:image/png;base64,iVBORw0KGgo=".to_string();

    let user = service
        .update_settings(
            user_id,
            UpdateSettingsRequest {
                email: None,
                avatar: Some(avatar.clone()),
                name: None,
                currency: None,
            },
        )
        .await
        .unwrap();
    assert_eq!(user.avatar.as_deref(), Some(avatar.as_str()));

    let user = service
        .update_settings(
            user_id,
            UpdateSettingsRequest {
                email: None,
                avatar: Some(String::new()),
                name: None,
                currency: None,
            },
        )
        .await
        .unwrap();
    assert!(user.avatar.is_none());
}

#[sqlx::test]
async fn delete_account_requires_password(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let service = SqlxAuthService::new(pool.clone());

    let wrong = service
        .delete_account(user_id, "wrong-password".to_string())
        .await;
    assert!(matches!(wrong, Err(AppError::Unauthorized(_))));

    service
        .delete_account(user_id, "testpassword123".to_string())
        .await
        .unwrap();
    assert!(AuthService::get_user_by_id(&pool, user_id).await.is_err());
}

#[sqlx::test]
async fn auth_register_creates_user(pool: PgPool) {
    let email = format!("register_{}@test.com", Uuid::new_v4());
    let req = CreateUserRequest {
        email: email.clone(),
        password: "testpassword123".to_string(),
        name: "Test User".to_string(),
    };

    let response = AuthService::register(&pool, req).await.unwrap();

    assert!(!response.token.is_empty());
    assert_eq!(response.user.email, email);
    assert_eq!(response.user.name.as_deref(), Some("Test User"));
}

#[sqlx::test]
async fn auth_register_duplicate_email_fails(pool: PgPool) {
    let email = format!("dup_{}@test.com", Uuid::new_v4());
    let req = CreateUserRequest {
        email: email.clone(),
        password: "testpassword123".to_string(),
        name: "User".to_string(),
    };

    AuthService::register(&pool, req).await.unwrap();
    let result = AuthService::register(
        &pool,
        CreateUserRequest {
            email,
            password: "otherpassword123".to_string(),
            name: "Other".to_string(),
        },
    )
    .await;

    assert!(matches!(result, Err(AppError::Conflict(_))));
}

#[sqlx::test]
async fn auth_login_valid_credentials(pool: PgPool) {
    let (user_id, token) = create_test_user(&pool).await;
    let user = AuthService::get_user_by_id(&pool, user_id).await.unwrap();

    assert!(!token.is_empty());
    assert!(user.verified);
}

#[sqlx::test]
async fn auth_login_invalid_password_fails(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let user = AuthService::get_user_by_id(&pool, user_id).await.unwrap();

    let result = AuthService::login(
        &pool,
        LoginRequest {
            email: user.email,
            password: "wrongpassword123".to_string(),
        },
    )
    .await;

    assert!(matches!(result, Err(AppError::Unauthorized(_))));
}

#[sqlx::test]
async fn auth_login_nonexistent_user_fails(pool: PgPool) {
    let result = AuthService::login(
        &pool,
        LoginRequest {
            email: "nonexistent@test.com".to_string(),
            password: "anypassword123".to_string(),
        },
    )
    .await;

    assert!(matches!(result, Err(AppError::Unauthorized(_))));
}

#[sqlx::test]
async fn auth_verify_token_valid(pool: PgPool) {
    let (_, token) = create_test_user(&pool).await;
    let claims = AuthService::verify_token(&token).await.unwrap();
    assert!(!claims.email.is_empty());
}

#[sqlx::test]
async fn cross_tenant_subscription_account_category_rejected(pool: PgPool) {
    let (user_a, _) = create_test_user(&pool).await;
    let (user_b, _) = create_test_user(&pool).await;
    let account_b = AccountService::get_default(&pool, user_b).await.unwrap();
    let category_b = CategoryService::get_default(&pool, user_b).await.unwrap();

    let result = SubscriptionService::create(
        &pool,
        user_a,
        CreateSubscriptionRequest {
            name: "Cross tenant attempt".to_string(),
            amount: Decimal::from(10),
            currency: "EUR".to_string(),
            frequency: "monthly".to_string(),
            schedule_day: None,
            schedule_month: None,
            recurrence: None,
            is_active: None,
            payment_anchor: NaiveDate::from_ymd_opt(2024, 1, 15).unwrap(),
            end_date: None,
            account_id: account_b.id,
            category_id: Some(category_b.id),
            notes: None,
            first_payment: None,
            kind: "subscription".to_string(),
            logo_url: None,
        },
    )
    .await;

    assert!(matches!(result, Err(AppError::NotFound(_))));
}

#[sqlx::test]
async fn unverified_token_rejected_but_verification_token_accepted(pool: PgPool) {
    let (user_id, token) = create_test_user(&pool).await;
    sqlx::query("UPDATE users SET verified = false WHERE id = $1")
        .bind(user_id)
        .execute(&pool)
        .await
        .unwrap();

    let service = SqlxAuthService::new(pool.clone());
    assert!(matches!(
        service.verify_token(&token).await,
        Err(AppError::Unauthorized(_))
    ));
    assert!(service.verify_verification_token(&token).await.is_ok());
}

#[sqlx::test]
async fn notification_channel_config_roundtrip(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let service = SqlxNotificationSettingsService::new(pool.clone());

    let defaults = service.list_channels(user_id).await.unwrap();
    assert_eq!(defaults.len(), NotificationProvider::ALL.len());
    assert!(defaults.iter().all(|channel| !channel.configured));

    let saved = service
        .update_channel(
            user_id,
            NotificationProvider::Ntfy,
            UpdateNotificationChannelRequest {
                enabled: true,
                config: serde_json::json!({
                    "server": "https://ntfy.sh",
                    "topic": "recurrency-test",
                    "token": "secret"
                }),
            },
        )
        .await
        .unwrap();
    assert!(saved.enabled);
    assert_eq!(saved.config["token"], MASKED_VALUE);

    let listed = service.list_channels(user_id).await.unwrap();
    let ntfy = listed
        .iter()
        .find(|channel| channel.provider == "ntfy")
        .unwrap();
    assert!(ntfy.enabled);
    assert_eq!(ntfy.config["token"], MASKED_VALUE);
    assert_eq!(ntfy.config["topic"], "recurrency-test");
}

#[sqlx::test]
async fn summary_notification_schedule_roundtrip(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let service = SqlxNotificationSettingsService::new(pool.clone());

    let saved = service
        .update_summary(
            user_id,
            UpdateSummaryNotificationSettingsRequest {
                enabled: true,
                frequency: "weekly".to_string(),
                weekday: Some(1),
                day_of_month: None,
                hour: 9,
                minute: 30,
                timezone: "UTC".to_string(),
                period: "current".to_string(),
            },
        )
        .await
        .unwrap();
    assert!(saved.enabled);
    assert_eq!(saved.frequency, "weekly");
    assert_eq!(saved.next_run_at.is_some(), true);

    let loaded = service.get_summary(user_id).await.unwrap();
    assert!(loaded.enabled);
    assert_eq!(loaded.weekday, Some(1));
    assert_eq!(loaded.hour, 9);
    assert_eq!(loaded.minute, 30);
}

#[sqlx::test]
async fn scheduler_processes_a_due_summary(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    sqlx::query(
        "INSERT INTO summary_notification_settings
         (user_id, enabled, frequency, day_of_month, hour, minute, timezone, period, next_run_at)
         VALUES ($1, true, 'monthly', 17, 18, 46, 'Europe/Madrid', 'next', NOW() - INTERVAL '1 minute')",
    )
    .bind(user_id)
    .execute(&pool)
    .await
    .unwrap();

    scheduler::run_due(&pool).await.unwrap();

    let (next_run_at, last_sent_at, last_error): (
        Option<DateTime<Utc>>,
        Option<DateTime<Utc>>,
        Option<String>,
    ) = sqlx::query_as(
        "SELECT next_run_at, last_sent_at, last_error
         FROM summary_notification_settings WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_one(&pool)
    .await
    .unwrap();

    assert!(last_sent_at.is_some());
    assert!(next_run_at.is_some_and(|next| next > Utc::now()));
    assert_eq!(
        last_error.as_deref(),
        Some("No enabled notification channels")
    );
}

#[sqlx::test]
async fn summary_now_requires_enabled_channels(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let service = SqlxNotificationSettingsService::new(pool.clone());
    let result = service.send_summary_now(user_id).await;
    assert!(result.is_err());
}

#[sqlx::test]
async fn auth_verify_token_invalid_fails() {
    let result = AuthService::verify_token("invalid.token.here").await;
    assert!(matches!(result, Err(AppError::Jwt(_))));
}

#[sqlx::test]
async fn auth_get_user_by_id(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let user = AuthService::get_user_by_id(&pool, user_id).await.unwrap();
    assert!(user.verified);
}

#[sqlx::test]
async fn auth_get_user_by_id_not_found(pool: PgPool) {
    let result = AuthService::get_user_by_id(&pool, Uuid::new_v4()).await;
    assert!(matches!(result, Err(AppError::NotFound(_))));
}

// ── Subscription Tests ────────────────────────────────────────────────────────

#[sqlx::test]
async fn subscription_create(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;

    let sub = create_subscription(&pool, user_id, "Netflix", Decimal::from(1599), "monthly").await;

    assert_eq!(sub.name, "Netflix");
    assert_eq!(sub.amount, Decimal::from(1599));
    assert_eq!(sub.frequency, "monthly");
    assert!(sub.is_active);
}

#[sqlx::test]
async fn subscription_create_multiple(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;

    let netflix =
        create_subscription(&pool, user_id, "Netflix", Decimal::from(1599), "monthly").await;
    let spotify =
        create_subscription(&pool, user_id, "Spotify", Decimal::from(999), "monthly").await;
    let gym = create_subscription(&pool, user_id, "Gym", Decimal::from(5000), "yearly").await;

    assert_ne!(netflix.id, spotify.id);
    assert_ne!(netflix.id, gym.id);
    assert_ne!(spotify.id, gym.id);
}

#[sqlx::test]
async fn subscription_get_all(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    create_subscription(&pool, user_id, "Netflix", Decimal::from(1599), "monthly").await;
    create_subscription(&pool, user_id, "Spotify", Decimal::from(999), "monthly").await;

    let subs = SubscriptionService::get_all(&pool, user_id).await.unwrap();
    assert_eq!(subs.len(), 2);
}

#[sqlx::test]
async fn subscription_get_all_empty(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let subs = SubscriptionService::get_all(&pool, user_id).await.unwrap();
    assert!(subs.is_empty());
}

#[sqlx::test]
async fn subscription_get_all_user_isolation(pool: PgPool) {
    let (user1_id, _) = create_test_user(&pool).await;
    let (user2_id, _) = create_test_user(&pool).await;

    create_subscription(&pool, user1_id, "User1Sub", Decimal::from(1000), "monthly").await;
    create_subscription(&pool, user2_id, "User2Sub", Decimal::from(2000), "monthly").await;

    let user1_subs = SubscriptionService::get_all(&pool, user1_id).await.unwrap();
    let user2_subs = SubscriptionService::get_all(&pool, user2_id).await.unwrap();

    assert_eq!(user1_subs.len(), 1);
    assert_eq!(user1_subs[0].name, "User1Sub");
    assert_eq!(user2_subs.len(), 1);
    assert_eq!(user2_subs[0].name, "User2Sub");
}

#[sqlx::test]
async fn subscription_get_by_id(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let created =
        create_subscription(&pool, user_id, "Netflix", Decimal::from(1599), "monthly").await;

    let sub = SubscriptionService::get_by_id(&pool, user_id, created.id)
        .await
        .unwrap();
    assert_eq!(sub.id, created.id);
}

#[sqlx::test]
async fn subscription_get_by_id_wrong_user(pool: PgPool) {
    let (user1_id, _) = create_test_user(&pool).await;
    let (user2_id, _) = create_test_user(&pool).await;
    let sub = create_subscription(&pool, user1_id, "Netflix", Decimal::from(1599), "monthly").await;

    let result = SubscriptionService::get_by_id(&pool, user2_id, sub.id).await;
    assert!(matches!(result, Err(AppError::NotFound(_))));
}

#[sqlx::test]
async fn subscription_update_name(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let sub = create_subscription(&pool, user_id, "Netflix", Decimal::from(1599), "monthly").await;

    let req = UpdateSubscriptionRequest {
        name: Some("Disney+".to_string()),
        amount: None,
        currency: None,
        frequency: None,
        schedule_day: None,
        schedule_month: None,
        recurrence: None,
        payment_anchor: None,
        end_date: None,
        clear_end_date: false,
        next_billing_date: None,
        account_id: None,
        category_id: None,
        is_active: None,
        notes: None,
        logo_url: None,

        kind: None,

        ..Default::default()
    };
    let updated = SubscriptionService::update(&pool, user_id, sub.id, req)
        .await
        .unwrap();
    assert_eq!(updated.name, "Disney+");
}

#[sqlx::test]
async fn subscription_update_switches_kind(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let sub = create_subscription(&pool, user_id, "Gym", Decimal::from(3000), "monthly").await;

    let req = UpdateSubscriptionRequest {
        kind: Some("budget".to_string()),
        ..Default::default()
    };
    let updated = SubscriptionService::update(&pool, user_id, sub.id, req)
        .await
        .unwrap();
    assert_eq!(updated.kind, "budget");

    let stored: String = sqlx::query_scalar("SELECT kind FROM subscriptions WHERE id = $1")
        .bind(sub.id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(stored, "budget");
}

#[sqlx::test]
async fn backup_export_and_import_keep_kind_and_debt_plan(pool: PgPool) {
    use backend::backup::models::UserBackup;
    use backend::backup::service::{BackupServiceTrait, SqlxBackupService};

    let (user_id, _) = create_test_user(&pool).await;
    let mut budget =
        create_subscription(&pool, user_id, "Gym", Decimal::from(3000), "monthly").await;
    budget = SubscriptionService::update(
        &pool,
        user_id,
        budget.id,
        UpdateSubscriptionRequest {
            kind: Some("budget".to_string()),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    let debt = DebtService::create(
        &pool,
        user_id,
        CreateDebtRequest {
            name: "Loan".into(),
            total_amount: Decimal::from(500),
            currency: "EUR".into(),
            account_id: Uuid::nil(),
            category_id: None,
            debt_type: "manual".into(),
            monthly_payment: Some(Decimal::from(50)),
            payment_days: vec![20],
            recurrence: None,
            first_payment: Some(NaiveDate::from_ymd_opt(2024, 3, 20).unwrap()),
            notes: None,
            logo_url: None,
        },
    )
    .await
    .expect("debt fixture");

    // The debt carries a recurrence the API cannot create yet (weekly plan).
    sqlx::query("UPDATE debts SET recurrence = $2 WHERE id = $1")
        .bind(debt.id)
        .bind(sqlx::types::Json(
            backend::subscriptions::models::Recurrence {
                interval: 3,
                unit: "week".to_string(),
                days: Vec::new(),
                weekdays: vec![3],
                dates: Vec::new(),
            },
        ))
        .execute(&pool)
        .await
        .unwrap();

    DebtService::record_payment(
        &pool,
        user_id,
        debt.id,
        RecordDebtPaymentRequest {
            source: None,
            amount: Decimal::from(10),
            paid_on: NaiveDate::from_ymd_opt(2024, 4, 20).unwrap(),
            note: Some("First instalment".to_string()),
        },
    )
    .await
    .expect("debt payment fixture");

    let service = SqlxBackupService::new(pool.clone());
    let exported = service.export(user_id).await.expect("backup exports");
    assert_eq!(exported.debt_payments.len(), 1);
    let budget_row = exported
        .subscriptions
        .iter()
        .find(|row| row.id == budget.id)
        .expect("the budget is in the backup");
    assert_eq!(budget_row.kind, "budget");

    sqlx::query("DELETE FROM debt_payments WHERE user_id = $1")
        .bind(user_id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM debts WHERE user_id = $1")
        .bind(user_id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM subscriptions WHERE user_id = $1")
        .bind(user_id)
        .execute(&pool)
        .await
        .unwrap();

    let encoded = serde_json::to_value(&exported).unwrap();
    let decoded: UserBackup = serde_json::from_value(encoded).unwrap();
    service
        .import(user_id, decoded)
        .await
        .expect("backup imports");

    let restored: String = sqlx::query_scalar("SELECT kind FROM subscriptions WHERE id = $1")
        .bind(budget.id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(restored, "budget");
    let restored_payment: (Decimal, Option<Uuid>) =
        sqlx::query_as("SELECT amount, one_off_payment_id FROM debt_payments WHERE debt_id = $1")
            .bind(debt.id)
            .fetch_one(&pool)
            .await
            .expect("the payment survives the round trip");
    assert_eq!(restored_payment.0, Decimal::from(10));

    let restored_debt = DebtService::get_by_id(&pool, user_id, debt.id)
        .await
        .expect("the debt survives the round trip");
    assert_eq!(restored_debt.recurrence.unit, "week");
    assert_eq!(restored_debt.recurrence.interval, 3);
    assert_eq!(restored_debt.recurrence.weekdays, vec![3]);
}

#[sqlx::test]
async fn subscription_update_deactivate(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let sub = create_subscription(&pool, user_id, "Netflix", Decimal::from(1599), "monthly").await;

    let req = UpdateSubscriptionRequest {
        name: None,
        amount: None,
        currency: None,
        frequency: None,
        schedule_day: None,
        schedule_month: None,
        recurrence: None,
        payment_anchor: None,
        end_date: None,
        clear_end_date: false,
        next_billing_date: None,
        account_id: None,
        category_id: None,
        is_active: Some(false),
        notes: None,
        logo_url: None,

        kind: None,

        ..Default::default()
    };
    let updated = SubscriptionService::update(&pool, user_id, sub.id, req)
        .await
        .unwrap();
    assert!(!updated.is_active);
}

#[sqlx::test]
async fn subscription_delete(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let sub = create_subscription(&pool, user_id, "Netflix", Decimal::from(1599), "monthly").await;

    SubscriptionService::delete(&pool, user_id, sub.id)
        .await
        .unwrap();

    let result = SubscriptionService::get_by_id(&pool, user_id, sub.id).await;
    assert!(result.is_err());
}

#[sqlx::test]
async fn subscription_delete_wrong_user(pool: PgPool) {
    let (user1_id, _) = create_test_user(&pool).await;
    let (user2_id, _) = create_test_user(&pool).await;
    let sub = create_subscription(&pool, user1_id, "Netflix", Decimal::from(1599), "monthly").await;

    let result = SubscriptionService::delete(&pool, user2_id, sub.id).await;
    assert!(matches!(result, Err(AppError::NotFound(_))));

    // Verify still exists for user1
    assert!(
        SubscriptionService::get_by_id(&pool, user1_id, sub.id)
            .await
            .is_ok()
    );
}

#[sqlx::test]
async fn subscription_get_upcoming(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    create_subscription(&pool, user_id, "Netflix", Decimal::from(1599), "monthly").await;

    let upcoming = SubscriptionService::get_upcoming(&pool, user_id, 30)
        .await
        .unwrap();
    assert!(!upcoming.is_empty());
    assert!(upcoming.iter().all(|s| s.is_active));
}

#[sqlx::test]
async fn subscription_get_upcoming_excludes_inactive(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let inactive =
        create_subscription(&pool, user_id, "Canceled", Decimal::from(1000), "monthly").await;

    let req = UpdateSubscriptionRequest {
        name: None,
        amount: None,
        currency: None,
        frequency: None,
        schedule_day: None,
        schedule_month: None,
        recurrence: None,
        payment_anchor: None,
        end_date: None,
        clear_end_date: false,
        next_billing_date: None,
        account_id: None,
        category_id: None,
        is_active: Some(false),
        notes: None,
        logo_url: None,

        kind: None,

        ..Default::default()
    };
    SubscriptionService::update(&pool, user_id, inactive.id, req)
        .await
        .unwrap();

    let upcoming = SubscriptionService::get_upcoming(&pool, user_id, 365)
        .await
        .unwrap();
    assert!(upcoming.iter().all(|s| s.is_active));
}

#[sqlx::test]
async fn subscription_schedule_and_end_date(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let start = NaiveDate::from_ymd_opt(2099, 1, 1).unwrap();
    let end = NaiveDate::from_ymd_opt(2099, 4, 1).unwrap();
    let req = CreateSubscriptionRequest {
        name: "Scheduled".to_string(),
        amount: Decimal::from(10),
        currency: "EUR".to_string(),
        frequency: "monthly".to_string(),
        schedule_day: Some(15),
        schedule_month: None,
        recurrence: None,
        is_active: None,
        payment_anchor: start,
        end_date: Some(end),
        account_id: Uuid::nil(),
        category_id: None,
        notes: None,
        first_payment: None,
        kind: "subscription".to_string(),
        logo_url: None,
    };
    let sub = SubscriptionService::create(&pool, user_id, req)
        .await
        .unwrap();
    assert_eq!(sub.schedule_day, Some(15));
    assert_eq!(sub.end_date, Some(end));
    assert_eq!(
        sub.next_billing_date,
        Some(NaiveDate::from_ymd_opt(2099, 1, 15).unwrap())
    );

    let calendar = SubscriptionService::get_calendar(&pool, user_id, 2099, 1)
        .await
        .unwrap();
    assert_eq!(calendar.len(), 1);
    assert_eq!(
        calendar[0].billing_date,
        NaiveDate::from_ymd_opt(2099, 1, 15).unwrap()
    );

    let after_end = SubscriptionService::get_calendar(&pool, user_id, 2099, 4)
        .await
        .unwrap();
    assert!(after_end.is_empty());

    let report = ReportService::get_monthly_summary(&pool, user_id, 2099, 5)
        .await
        .unwrap();
    assert_eq!(report.subscriptions_total, Decimal::ZERO);
    let categories = ReportService::get_category_breakdown(&pool, user_id, 2099, 5)
        .await
        .unwrap();
    // Every category is listed; this month none of them has a charge.
    assert!(categories.iter().all(|row| row.total == Decimal::ZERO));

    let cleared = SubscriptionService::update(
        &pool,
        user_id,
        sub.id,
        UpdateSubscriptionRequest {
            clear_end_date: true,
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert!(cleared.end_date.is_none());

    let report = ReportService::get_monthly_summary(&pool, user_id, 2099, 5)
        .await
        .unwrap();
    assert_eq!(report.subscriptions_total, Decimal::from(10));
}

#[sqlx::test]
async fn subscription_list_rolls_stale_billing_dates_forward(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let sub = create_subscription_with_date(
        &pool,
        user_id,
        "Stale",
        Decimal::from(10),
        "monthly",
        NaiveDate::from_ymd_opt(2024, 1, 3).unwrap(),
    )
    .await;
    sqlx::query("UPDATE subscriptions SET next_billing_date = $1 WHERE id = $2")
        .bind(NaiveDate::from_ymd_opt(2020, 1, 3).unwrap())
        .bind(sub.id)
        .execute(&pool)
        .await
        .unwrap();

    let listed = SubscriptionService::get_all(&pool, user_id).await.unwrap();
    let refreshed = listed.iter().find(|item| item.id == sub.id).unwrap();
    assert!(refreshed.next_billing_date.unwrap() >= chrono::Utc::now().date_naive());
}

#[sqlx::test]
async fn subscription_update_start_recalculates_next_billing(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let req = CreateSubscriptionRequest {
        name: "Recalculate".to_string(),
        amount: Decimal::from(10),
        currency: "EUR".to_string(),
        frequency: "monthly".to_string(),
        schedule_day: Some(15),
        schedule_month: None,
        recurrence: None,
        is_active: None,
        payment_anchor: NaiveDate::from_ymd_opt(2099, 1, 1).unwrap(),
        end_date: None,
        account_id: Uuid::nil(),
        category_id: None,
        notes: None,
        first_payment: None,
        kind: "subscription".to_string(),
        logo_url: None,
    };
    let sub = SubscriptionService::create(&pool, user_id, req)
        .await
        .unwrap();
    let updated = SubscriptionService::update(
        &pool,
        user_id,
        sub.id,
        UpdateSubscriptionRequest {
            payment_anchor: Some(NaiveDate::from_ymd_opt(2099, 2, 1).unwrap()),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(
        updated.next_billing_date,
        Some(NaiveDate::from_ymd_opt(2099, 2, 15).unwrap())
    );
}

#[sqlx::test]
async fn subscription_calendar_keeps_completed_dates(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let sub = create_subscription_with_date(
        &pool,
        user_id,
        "Completed",
        Decimal::from(10),
        "monthly",
        NaiveDate::from_ymd_opt(2024, 1, 3).unwrap(),
    )
    .await;
    // Set the recurring day to the 3rd so the month has a completed date.
    let updated = SubscriptionService::update(
        &pool,
        user_id,
        sub.id,
        UpdateSubscriptionRequest {
            schedule_day: Some(3),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert!(updated.end_date.is_none());

    let january = SubscriptionService::get_calendar(&pool, user_id, 2024, 1)
        .await
        .unwrap();
    assert!(
        january
            .iter()
            .any(|item| item.billing_date == NaiveDate::from_ymd_opt(2024, 1, 3).unwrap())
    );
    let february = SubscriptionService::get_calendar(&pool, user_id, 2024, 2)
        .await
        .unwrap();
    assert!(
        february
            .iter()
            .any(|item| item.billing_date == NaiveDate::from_ymd_opt(2024, 2, 3).unwrap())
    );
}

#[sqlx::test]
async fn subscription_get_calendar_returns_for_next_month(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    // Create subscription with payment_anchor = 1st of next month
    let now = chrono::Utc::now().date_naive();
    let next_month = if now.month() == 12 {
        chrono::NaiveDate::from_ymd_opt(now.year() + 1, 1, 1)
    } else {
        chrono::NaiveDate::from_ymd_opt(now.year(), now.month() + 1, 1)
    }
    .unwrap();
    create_subscription_with_date(
        &pool,
        user_id,
        "Netflix",
        Decimal::from(1599),
        "monthly",
        next_month,
    )
    .await;

    let calendar =
        SubscriptionService::get_calendar(&pool, user_id, next_month.year(), next_month.month())
            .await
            .unwrap();
    // Calendar may be empty if next_billing_date advanced past this month (edge case: today is 1st)
    // But function should not error
    for item in &calendar {
        assert!(
            item.billing_date.year() == next_month.year()
                && item.billing_date.month() == next_month.month()
        );
    }
}

#[sqlx::test]
async fn subscription_get_calendar_empty(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let calendar = SubscriptionService::get_calendar(&pool, user_id, 2024, 6)
        .await
        .unwrap();
    assert!(calendar.is_empty());
}

// ── Category Tests ─────────────────────────────────────────────────────────────

#[sqlx::test]
async fn category_create(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;

    let req = CreateCategoryRequest {
        name: "Streaming".to_string(),
        icon: Some("play".to_string()),
        color: Some("#ff0000".to_string()),
    };
    let cat = CategoryService::create(&pool, user_id, req).await.unwrap();

    assert_eq!(cat.name, "Streaming");
    assert_eq!(cat.icon.as_deref(), Some("play"));
    assert!(!cat.is_system);
}

#[sqlx::test]
async fn first_category_created_by_register_is_default(pool: PgPool) {
    // Register creates an uncategorized category which should be default
    let (user_id, _) = create_test_user(&pool).await;
    let cats = CategoryService::get_all(&pool, user_id).await.unwrap();
    let uncategorized = cats.iter().find(|c| c.is_system).unwrap();
    assert!(
        uncategorized.is_default,
        "uncategorized category should be default"
    );
}

#[sqlx::test]
async fn category_get_all_includes_default(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let cats = CategoryService::get_all(&pool, user_id).await.unwrap();

    assert!(!cats.is_empty());
    let has_default = cats.iter().any(|c| c.is_default && c.is_system);
    assert!(has_default);
}

#[sqlx::test]
async fn category_delete_custom(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;

    let req = CreateCategoryRequest {
        name: "To Delete".to_string(),
        icon: None,
        color: None,
    };
    let cat = CategoryService::create(&pool, user_id, req).await.unwrap();

    CategoryService::delete(&pool, user_id, cat.id)
        .await
        .unwrap();

    let result = CategoryService::get_by_id(&pool, user_id, cat.id).await;
    assert!(result.is_err());
}

#[sqlx::test]
async fn category_delete_default_fails(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let default_cat = CategoryService::get_default(&pool, user_id).await.unwrap();

    let result = CategoryService::delete(&pool, user_id, default_cat.id).await;
    assert!(matches!(result, Err(AppError::BadRequest(_))));
}

#[sqlx::test]
async fn category_subscription_auto_default(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let default_cat = CategoryService::get_default(&pool, user_id).await.unwrap();

    let sub = create_subscription(&pool, user_id, "Netflix", Decimal::from(1599), "monthly").await;
    assert_eq!(sub.category_id, default_cat.id);
}

// ── Account Tests ─────────────────────────────────────────────────────────────

#[sqlx::test]
async fn account_default_created_on_registration(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let accounts = AccountService::get_all(&pool, user_id).await.unwrap();
    assert_eq!(accounts.len(), 1);
    assert!(accounts[0].is_default);
    assert_eq!(accounts[0].name, "General");
}

#[sqlx::test]
async fn account_create_update_and_set_default(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let created = AccountService::create(
        &pool,
        user_id,
        CreateAccountRequest {
            name: "Savings".to_string(),
            icon: Some("Wallet".to_string()),
            color: Some("#22c55e".to_string()),
        },
    )
    .await
    .unwrap();
    assert!(!created.is_default);

    let updated = AccountService::update(
        &pool,
        user_id,
        created.id,
        UpdateAccountRequest {
            name: Some("Broker".to_string()),
            icon: serde_json::Value::Null,
            color: serde_json::Value::Null,
        },
    )
    .await
    .unwrap();
    assert_eq!(updated.name, "Broker");
    assert!(updated.icon.is_none());

    let default = AccountService::set_default(&pool, user_id, created.id)
        .await
        .unwrap();
    assert!(default.is_default);
    let all = AccountService::get_all(&pool, user_id).await.unwrap();
    assert_eq!(all.iter().filter(|a| a.is_default).count(), 1);
}

#[sqlx::test]
async fn account_delete_reassigns_subscriptions_to_default(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let default = AccountService::get_default(&pool, user_id).await.unwrap();
    let extra = AccountService::create(
        &pool,
        user_id,
        CreateAccountRequest {
            name: "Extra".to_string(),
            icon: None,
            color: None,
        },
    )
    .await
    .unwrap();

    let sub = SubscriptionService::create(
        &pool,
        user_id,
        CreateSubscriptionRequest {
            name: "Netflix".to_string(),
            amount: Decimal::from(999),
            currency: "EUR".to_string(),
            frequency: "monthly".to_string(),
            schedule_day: None,
            schedule_month: None,
            recurrence: None,
            is_active: None,
            payment_anchor: NaiveDate::from_ymd_opt(2024, 1, 15).unwrap(),
            end_date: None,
            account_id: extra.id,
            category_id: None,
            notes: None,
            first_payment: None,
            kind: "subscription".to_string(),
            logo_url: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(sub.account_id, extra.id);

    AccountService::delete(&pool, user_id, extra.id)
        .await
        .unwrap();
    let sub_after = SubscriptionService::get_by_id(&pool, user_id, sub.id)
        .await
        .unwrap();
    assert_eq!(sub_after.account_id, default.id);
}

#[sqlx::test]
async fn reactivate_automatic_debt_skips_installments_due_while_paused(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let first_payment = NaiveDate::from_ymd_opt(2024, 1, 15).expect("fixed first payment");
    let debt = DebtService::create(
        &pool,
        user_id,
        CreateDebtRequest {
            name: "Loan".into(),
            total_amount: Decimal::from(100),
            currency: "EUR".into(),
            account_id: Uuid::nil(),
            category_id: None,
            debt_type: "automatic".into(),
            monthly_payment: Some(Decimal::from(10)),
            payment_days: vec![15],
            recurrence: None,
            first_payment: Some(first_payment),
            notes: None,
            logo_url: None,
        },
    )
    .await
    .expect("automatic debt fixture");
    let change_status = |active| backend::debts::models::UpdateDebtRequest {
        is_active: Some(active),
        ..Default::default()
    };
    let paused = DebtService::update(&pool, user_id, debt.id, change_status(false))
        .await
        .expect("pause an overdue debt without collecting a payment");
    let linked = debt.subscription_id.expect("linked subscription");
    let subscription = SubscriptionService::get_by_id(&pool, user_id, linked)
        .await
        .expect("linked subscription while paused");
    assert!(!paused.is_active && !subscription.is_active);

    DebtService::get_all(&pool, user_id)
        .await
        .expect("list paused debts");
    let resumed = DebtService::update(&pool, user_id, debt.id, change_status(true))
        .await
        .expect("reactivate the debt");
    assert_eq!(
        (resumed.is_active, resumed.remaining_amount),
        (true, debt.total_amount)
    );
    assert!(resumed.next_payment_date >= Some(Utc::now().date_naive()));
}

#[sqlx::test]
async fn debt_manual_payment_and_automatic_payoff(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let manual = DebtService::create(
        &pool,
        user_id,
        CreateDebtRequest {
            name: "Manual".into(),
            total_amount: Decimal::from(100),
            currency: "EUR".into(),
            account_id: Uuid::nil(),
            category_id: None,
            debt_type: "manual".into(),
            monthly_payment: None,
            payment_days: Vec::new(),
            notes: None,
            logo_url: None,

            first_payment: None,
            recurrence: None,
        },
    )
    .await
    .unwrap();
    let paid = DebtService::record_payment(
        &pool,
        user_id,
        manual.id,
        RecordDebtPaymentRequest {
            source: None,
            amount: Decimal::from(40),
            paid_on: NaiveDate::from_ymd_opt(2026, 11, 1).unwrap(),
            note: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(paid.remaining_amount, Decimal::from(60));
    assert_eq!(paid.paid_amount, Decimal::from(40));

    let automatic = DebtService::create(
        &pool,
        user_id,
        CreateDebtRequest {
            name: "Automatic".into(),
            total_amount: Decimal::from(300),
            currency: "EUR".into(),
            account_id: Uuid::nil(),
            category_id: None,
            debt_type: "automatic".into(),
            monthly_payment: Some(Decimal::from(100)),
            payment_days: vec![1],
            notes: None,
            logo_url: None,

            first_payment: Some(NaiveDate::from_ymd_opt(2020, 1, 1).unwrap()),
            recurrence: None,
        },
    )
    .await
    .unwrap();
    assert!(automatic.subscription_id.is_some());
    let all = DebtService::get_all(&pool, user_id).await.unwrap();
    let automatic = all.iter().find(|debt| debt.id == automatic.id).unwrap();
    assert_eq!(automatic.remaining_amount, Decimal::ZERO);
    assert!(!automatic.is_active);
    let payments = DebtService::payments(&pool, user_id, automatic.id)
        .await
        .unwrap();
    assert_eq!(payments.len(), 3);
}

// ── Debt payments and their one-off payments ────────────────────────────────

#[sqlx::test]
async fn deleting_a_debt_payment_gives_the_money_back(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let debt = DebtService::create(
        &pool,
        user_id,
        CreateDebtRequest {
            name: "Manual".into(),
            total_amount: Decimal::from(100),
            currency: "EUR".into(),
            account_id: Uuid::nil(),
            category_id: None,
            debt_type: "manual".into(),
            monthly_payment: None,
            payment_days: Vec::new(),
            notes: None,
            logo_url: None,

            first_payment: None,
            recurrence: None,
        },
    )
    .await
    .unwrap();
    let paid = DebtService::record_payment(
        &pool,
        user_id,
        debt.id,
        RecordDebtPaymentRequest {
            source: None,
            amount: Decimal::from(40),
            paid_on: NaiveDate::from_ymd_opt(2026, 11, 1).unwrap(),
            note: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(paid.remaining_amount, Decimal::from(60));
    let payments = DebtService::payments(&pool, user_id, debt.id)
        .await
        .unwrap();
    assert_eq!(payments.len(), 1);
    let generated = OneOffPaymentService::get_all(&pool, user_id).await.unwrap();
    assert_eq!(generated.len(), 1);
    assert_eq!(generated[0].debt_id, Some(debt.id));
    assert_eq!(generated[0].debt_payment_id, Some(payments[0].id));
    assert_eq!(payments[0].one_off_payment_id, Some(generated[0].id));

    let after = DebtService::delete_payment(&pool, user_id, debt.id, payments[0].id)
        .await
        .unwrap();

    assert_eq!(after.remaining_amount, Decimal::from(100));
    assert_eq!(after.paid_amount, Decimal::ZERO);
    assert!(
        DebtService::payments(&pool, user_id, debt.id)
            .await
            .unwrap()
            .is_empty()
    );
    // The one-off payment it produced goes with it.
    assert!(
        OneOffPaymentService::get_all(&pool, user_id)
            .await
            .unwrap()
            .is_empty()
    );
}

#[sqlx::test]
async fn deleting_a_debt_payment_without_one_off_link_restores_its_amount(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let debt = manual_debt(&pool, user_id, "Unlinked payment", 100).await;
    let paid = DebtService::record_payment(
        &pool,
        user_id,
        debt.id,
        RecordDebtPaymentRequest {
            source: None,
            amount: Decimal::from(40),
            paid_on: NaiveDate::from_ymd_opt(2026, 11, 4).unwrap(),
            note: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(paid.remaining_amount, Decimal::from(60));

    let payment_id = DebtService::payments(&pool, user_id, debt.id)
        .await
        .unwrap()[0]
        .id;
    let unlinked = sqlx::query(
        "UPDATE debt_payments SET one_off_payment_id = NULL WHERE id = $1 AND user_id = $2",
    )
    .bind(payment_id)
    .bind(user_id)
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(unlinked.rows_affected(), 1);

    let after = DebtService::delete_payment(&pool, user_id, debt.id, payment_id)
        .await
        .unwrap();
    let payments_after = DebtService::payments(&pool, user_id, debt.id)
        .await
        .unwrap();

    assert_eq!(
        (after.remaining_amount, payments_after.len()),
        (Decimal::from(100), 0)
    );
}

#[sqlx::test]
async fn concurrently_deleting_one_debt_payment_restores_its_amount_once(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let debt = manual_debt(&pool, user_id, "Concurrent loan", 100).await;
    for _ in 0..2 {
        DebtService::record_payment(
            &pool,
            user_id,
            debt.id,
            RecordDebtPaymentRequest {
                source: None,
                amount: Decimal::from(20),
                paid_on: NaiveDate::from_ymd_opt(2026, 11, 2).unwrap(),
                note: None,
            },
        )
        .await
        .unwrap();
    }
    let payments = DebtService::payments(&pool, user_id, debt.id)
        .await
        .unwrap();
    let payment_id = payments[0].id;

    let mut lock_tx = pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM debt_payments WHERE id = $1 FOR UPDATE")
        .bind(payment_id)
        .fetch_one(&mut *lock_tx)
        .await
        .unwrap();

    let first_pool = pool.clone();
    let first = tokio::spawn(async move {
        DebtService::delete_payment(&first_pool, user_id, debt.id, payment_id).await
    });
    let second_pool = pool.clone();
    let second = tokio::spawn(async move {
        DebtService::delete_payment(&second_pool, user_id, debt.id, payment_id).await
    });

    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        loop {
            let blocked_deletes = sqlx::query_scalar::<_, i64>(
                "SELECT COUNT(*) FROM pg_stat_activity WHERE datname = current_database() AND pid <> pg_backend_pid() AND wait_event_type = 'Lock' AND query LIKE 'DELETE FROM debt_payments%'",
            )
            .fetch_one(&pool)
            .await
            .unwrap();
            if blocked_deletes == 2 {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("both concurrent deletions should wait on the locked payment");
    lock_tx.commit().await.unwrap();

    let first = first.await.unwrap();
    let second = second.await.unwrap();
    assert_ne!(first.is_ok(), second.is_ok());
    assert_eq!(
        DebtService::get_by_id(&pool, user_id, debt.id)
            .await
            .unwrap()
            .remaining_amount,
        Decimal::from(80)
    );
    assert_eq!(
        DebtService::payments(&pool, user_id, debt.id)
            .await
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        OneOffPaymentService::get_all(&pool, user_id)
            .await
            .unwrap()
            .len(),
        1
    );
}

#[sqlx::test]
async fn deleting_the_debt_removes_the_payments_it_generated(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let debt = DebtService::create(
        &pool,
        user_id,
        CreateDebtRequest {
            name: "Car".into(),
            total_amount: Decimal::from(500),
            currency: "EUR".into(),
            account_id: Uuid::nil(),
            category_id: None,
            debt_type: "manual".into(),
            monthly_payment: None,
            payment_days: Vec::new(),
            notes: None,
            logo_url: None,
            first_payment: None,
            recurrence: None,
        },
    )
    .await
    .unwrap();
    DebtService::record_payment(
        &pool,
        user_id,
        debt.id,
        RecordDebtPaymentRequest {
            source: None,
            amount: Decimal::from(50),
            paid_on: NaiveDate::from_ymd_opt(2026, 11, 2).unwrap(),
            note: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(
        OneOffPaymentService::get_all(&pool, user_id)
            .await
            .unwrap()
            .len(),
        1
    );

    DebtService::delete(&pool, user_id, debt.id).await.unwrap();

    assert!(
        OneOffPaymentService::get_all(&pool, user_id)
            .await
            .unwrap()
            .is_empty()
    );
}

/// Creates a manual debt with the given total for the conversion tests.
async fn manual_debt(
    pool: &PgPool,
    user_id: Uuid,
    name: &str,
    total: i64,
) -> backend::debts::models::DebtResponse {
    DebtService::create(
        pool,
        user_id,
        CreateDebtRequest {
            name: name.into(),
            total_amount: Decimal::from(total),
            currency: "EUR".into(),
            account_id: Uuid::nil(),
            category_id: None,
            debt_type: "manual".into(),
            monthly_payment: None,
            payment_days: Vec::new(),
            notes: None,
            logo_url: None,
            first_payment: None,
            recurrence: None,
        },
    )
    .await
    .unwrap()
}

#[sqlx::test]
async fn converting_a_one_off_into_an_amortization_rewrites_the_expense(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let expense = OneOffPaymentService::create(
        &pool,
        user_id,
        CreateOneOffPaymentRequest {
            name: "Coffee".into(),
            amount: Decimal::from(12),
            currency: "EUR".into(),
            date: NaiveDate::from_ymd_opt(2026, 11, 2).unwrap(),
            account_id: Uuid::nil(),
            category_id: None,
            notes: None,
            logo_url: None,
        },
    )
    .await
    .unwrap();
    let debt = manual_debt(&pool, user_id, "Loan", 500).await;

    DebtService::record_payment(
        &pool,
        user_id,
        debt.id,
        RecordDebtPaymentRequest {
            source: Some(PaymentSource::OneOff(expense.id)),
            amount: Decimal::from(12),
            paid_on: NaiveDate::from_ymd_opt(2026, 11, 2).unwrap(),
            note: None,
        },
    )
    .await
    .unwrap();

    let expenses = OneOffPaymentService::get_all(&pool, user_id).await.unwrap();
    assert_eq!(expenses.len(), 1);
    assert_eq!(expenses[0].debt_id, Some(debt.id));
}

#[sqlx::test]
async fn converting_a_debt_into_an_amortization_stops_it_and_keeps_its_expenses(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let old = manual_debt(&pool, user_id, "Old", 300).await;
    DebtService::record_payment(
        &pool,
        user_id,
        old.id,
        RecordDebtPaymentRequest {
            source: None,
            amount: Decimal::from(10),
            paid_on: NaiveDate::from_ymd_opt(2026, 10, 2).unwrap(),
            note: None,
        },
    )
    .await
    .unwrap();
    let target = manual_debt(&pool, user_id, "New", 500).await;

    DebtService::record_payment(
        &pool,
        user_id,
        target.id,
        RecordDebtPaymentRequest {
            source: Some(PaymentSource::Debt(old.id)),
            amount: Decimal::from(25),
            paid_on: NaiveDate::from_ymd_opt(2026, 11, 2).unwrap(),
            note: None,
        },
    )
    .await
    .unwrap();

    assert!(
        DebtService::get_by_id(&pool, user_id, old.id)
            .await
            .is_err()
    );
    assert_eq!(
        OneOffPaymentService::get_all(&pool, user_id)
            .await
            .unwrap()
            .len(),
        2
    );
    let remaining = DebtService::get_by_id(&pool, user_id, target.id)
        .await
        .unwrap()
        .remaining_amount;
    assert_eq!(remaining, Decimal::from(475));
}

#[sqlx::test]
async fn correcting_an_amortization_moves_only_the_difference(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let debt = manual_debt(&pool, user_id, "Loan", 500).await;
    let paid = DebtService::record_payment(
        &pool,
        user_id,
        debt.id,
        RecordDebtPaymentRequest {
            source: None,
            amount: Decimal::from(100),
            paid_on: NaiveDate::from_ymd_opt(2026, 11, 2).unwrap(),
            note: None,
        },
    )
    .await
    .unwrap();
    let expenses = OneOffPaymentService::get_all(&pool, user_id).await.unwrap();
    let expense = expenses[0].id;

    let corrected = DebtService::record_payment(
        &pool,
        user_id,
        debt.id,
        RecordDebtPaymentRequest {
            source: Some(PaymentSource::Amortization(expense)),
            amount: Decimal::from(60),
            paid_on: NaiveDate::from_ymd_opt(2026, 11, 3).unwrap(),
            note: None,
        },
    )
    .await
    .unwrap();

    assert_eq!(
        corrected.remaining_amount,
        paid.remaining_amount + Decimal::from(40)
    );
    assert_eq!(
        OneOffPaymentService::get_all(&pool, user_id)
            .await
            .unwrap()
            .len(),
        1
    );
}

#[sqlx::test]
async fn deleting_the_one_off_payment_clears_the_debt_history(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let debt = DebtService::create(
        &pool,
        user_id,
        CreateDebtRequest {
            name: "Manual".into(),
            total_amount: Decimal::from(100),
            currency: "EUR".into(),
            account_id: Uuid::nil(),
            category_id: None,
            debt_type: "manual".into(),
            monthly_payment: None,
            payment_days: Vec::new(),
            notes: None,
            logo_url: None,

            first_payment: None,
            recurrence: None,
        },
    )
    .await
    .unwrap();
    DebtService::record_payment(
        &pool,
        user_id,
        debt.id,
        RecordDebtPaymentRequest {
            source: None,
            amount: Decimal::from(40),
            paid_on: NaiveDate::from_ymd_opt(2026, 11, 1).unwrap(),
            note: None,
        },
    )
    .await
    .unwrap();
    let one_off_payments = OneOffPaymentService::get_all(&pool, user_id).await.unwrap();
    assert_eq!(one_off_payments.len(), 1);

    OneOffPaymentService::delete(&pool, user_id, one_off_payments[0].id)
        .await
        .unwrap();

    let after = DebtService::get_by_id(&pool, user_id, debt.id)
        .await
        .unwrap();
    assert_eq!(after.remaining_amount, Decimal::from(100));
    assert!(
        DebtService::payments(&pool, user_id, debt.id)
            .await
            .unwrap()
            .is_empty()
    );
}

// ── Schema reconciliation ────────────────────────────────────────────────────

#[sqlx::test]
async fn schema_reconciliation_creates_the_expected_indexes(pool: PgPool) {
    let default_category_index: Option<String> = sqlx::query_scalar(
        "SELECT indexname FROM pg_indexes
         WHERE schemaname = 'public' AND indexname = 'categories_one_default_per_user'",
    )
    .fetch_optional(&pool)
    .await
    .unwrap();
    assert_eq!(
        default_category_index.as_deref(),
        Some("categories_one_default_per_user")
    );

    let verified_index: Option<String> = sqlx::query_scalar(
        "SELECT indexname FROM pg_indexes
         WHERE schemaname = 'public' AND indexname = 'idx_users_verified'",
    )
    .fetch_optional(&pool)
    .await
    .unwrap();
    assert_eq!(verified_index.as_deref(), Some("idx_users_verified"));
}

#[sqlx::test]
async fn preferences_update_all_fields_in_one_call(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let service = SqlxPreferencesService::new(pool.clone());

    let response = service
        .update_preferences(
            user_id,
            UpdatePreferencesRequest {
                theme: Some("dark".into()),
                subscriptions_view: Some("list".into()),
                first_day_of_week: Some("sunday".into()),
                date_format: Some("YYYY/MM/DD".into()),
            },
        )
        .await
        .expect("preferences update should succeed");

    assert_eq!(response.theme, "dark");
    assert_eq!(response.subscriptions_view, "list");
    assert_eq!(response.first_day_of_week, "sunday");
    assert_eq!(response.date_format, "YYYY/MM/DD");

    let loaded = service.get_preferences(user_id).await.unwrap();
    assert_eq!(loaded.theme, response.theme);
    assert_eq!(loaded.subscriptions_view, response.subscriptions_view);
    assert_eq!(loaded.first_day_of_week, response.first_day_of_week);
    assert_eq!(loaded.date_format, response.date_format);
}

// ── Administration ───────────────────────────────────────────────────────────

#[sqlx::test]
async fn first_registered_user_is_admin(pool: PgPool) {
    let first = AuthService::register(
        &pool,
        CreateUserRequest {
            email: format!("admin_{}@test.com", Uuid::new_v4()),
            password: "testpassword123".to_string(),
            name: "Admin".to_string(),
        },
    )
    .await
    .unwrap();
    let second = AuthService::register(
        &pool,
        CreateUserRequest {
            email: format!("member_{}@test.com", Uuid::new_v4()),
            password: "testpassword123".to_string(),
            name: "Member".to_string(),
        },
    )
    .await
    .unwrap();

    assert!(first.user.is_admin);
    assert!(!second.user.is_admin);
}

#[sqlx::test]
async fn admin_settings_toggle_registration(pool: PgPool) {
    let service = SqlxAdminService::new(pool);
    assert!(service.settings().await.unwrap().registration_enabled);

    let updated = service.set_registration_enabled(false).await.unwrap();
    assert!(!updated.registration_enabled);
    assert!(!service.settings().await.unwrap().registration_enabled);

    let restored = service.set_registration_enabled(true).await.unwrap();
    assert!(restored.registration_enabled);
}

#[sqlx::test]
async fn admin_full_backup_includes_every_application_table(pool: PgPool) {
    let _ = create_test_user(&pool).await;
    let service = SqlxAdminService::new(pool);
    let backup = service.full_backup().await.unwrap();

    assert!(backup.tables.contains_key("users"));
    assert!(backup.tables.contains_key("app_settings"));
    assert!(backup.tables.contains_key("accounts"));
    assert!(
        backup.tables["users"]
            .as_array()
            .is_some_and(|rows| !rows.is_empty())
    );
}

#[sqlx::test]
async fn registration_handler_respects_the_admin_setting(pool: PgPool) {
    SqlxAdminService::new(pool.clone())
        .set_registration_enabled(false)
        .await
        .unwrap();

    let state = AppState::new(pool.clone());
    let result = backend::auth::handlers::register(
        State(state),
        Json(CreateUserRequest {
            email: format!("blocked_{}@test.com", Uuid::new_v4()),
            password: "testpassword123".to_string(),
            name: "Blocked".to_string(),
        }),
    )
    .await;
    assert!(matches!(result, Err(AppError::Forbidden(_))));

    // Re-enable and verify the handler delegates to the real registration
    // service again.
    SqlxAdminService::new(pool.clone())
        .set_registration_enabled(true)
        .await
        .unwrap();
    let state = AppState::new(pool);
    let created = backend::auth::handlers::register(
        State(state),
        Json(CreateUserRequest {
            email: format!("allowed_{}@test.com", Uuid::new_v4()),
            password: "testpassword123".to_string(),
            name: "Allowed".to_string(),
        }),
    )
    .await
    .unwrap();
    assert!(!created.0.user.email.is_empty());
}

#[sqlx::test]
async fn admin_handlers_reject_non_administrators(pool: PgPool) {
    let (_, admin_token) = create_test_user(&pool).await;
    let (_, member_token) = create_test_user(&pool).await;
    let state = AppState::new(pool);
    let mut headers = HeaderMap::new();
    headers.insert(
        AUTHORIZATION,
        format!("Bearer {member_token}").parse().unwrap(),
    );

    let rejected = backend::admin::handlers::list_users(
        State(state.clone()),
        backend::shared::OptionalQuery(None),
        headers.clone(),
    )
    .await;
    assert!(matches!(rejected, Err(AppError::Forbidden(_))));

    headers.insert(
        AUTHORIZATION,
        format!("Bearer {admin_token}").parse().unwrap(),
    );
    let allowed = backend::admin::handlers::list_users(
        State(state),
        backend::shared::OptionalQuery(None),
        headers,
    )
    .await
    .unwrap();
    assert!(allowed.0.iter().any(|user| user.is_admin));
}

#[sqlx::test]
async fn admin_can_delete_a_member_and_their_data(pool: PgPool) {
    let (admin_id, _) = create_test_user(&pool).await;
    let (member_id, _) = create_test_user(&pool).await;
    create_subscription(&pool, member_id, "Member sub", Decimal::from(9), "monthly").await;

    let service = SqlxAdminService::new(pool.clone());
    service.delete_user(admin_id, member_id).await.unwrap();
    assert!(
        !service
            .list_users()
            .await
            .unwrap()
            .iter()
            .any(|user| user.id == member_id)
    );
    let remaining: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM subscriptions WHERE user_id = $1")
            .bind(member_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(remaining, 0);
}

#[sqlx::test]
async fn admin_cannot_delete_themselves(pool: PgPool) {
    let (admin_id, _) = create_test_user(&pool).await;
    let service = SqlxAdminService::new(pool);
    assert!(matches!(
        service.delete_user(admin_id, admin_id).await,
        Err(AppError::BadRequest(_))
    ));
}

#[sqlx::test]
async fn admin_full_backup_can_be_restored(pool: PgPool) {
    let (admin_id, _) = create_test_user(&pool).await;
    let (member_id, _) = create_test_user(&pool).await;
    let service = SqlxAdminService::new(pool.clone());
    let backup = service.full_backup().await.unwrap();

    service.delete_user(admin_id, member_id).await.unwrap();
    assert!(
        !service
            .list_users()
            .await
            .unwrap()
            .iter()
            .any(|user| user.id == member_id)
    );

    let result = service.restore_backup(backup).await.unwrap();
    assert_eq!(result.restored_tables, 14);
    let users = service.list_users().await.unwrap();
    assert!(users.iter().any(|user| user.id == member_id));
    assert!(users.iter().any(|user| user.id == admin_id));
}

#[sqlx::test]
async fn admin_can_change_a_user_role(pool: PgPool) {
    let (admin_id, _) = create_test_user(&pool).await;
    let (member_id, _) = create_test_user(&pool).await;
    let service = SqlxAdminService::new(pool);

    let promoted = service.set_admin(admin_id, member_id, true).await.unwrap();
    assert!(promoted.is_admin);
    assert!(
        service
            .list_users()
            .await
            .unwrap()
            .iter()
            .find(|user| user.id == member_id)
            .is_some_and(|user| user.is_admin)
    );

    let demoted = service.set_admin(admin_id, member_id, false).await.unwrap();
    assert!(!demoted.is_admin);
}

#[sqlx::test]
async fn last_administrator_cannot_be_demoted(pool: PgPool) {
    let (admin_id, _) = create_test_user(&pool).await;
    let service = SqlxAdminService::new(pool);
    assert!(matches!(
        service.set_admin(admin_id, admin_id, false).await,
        Err(AppError::Conflict(_))
    ));
}

#[sqlx::test]
async fn registration_status_is_public_and_matches_the_admin_setting(pool: PgPool) {
    let service = SqlxAdminService::new(pool.clone());
    service.set_registration_enabled(false).await.unwrap();
    let status = backend::auth::handlers::registration_status(State(AppState::new(pool.clone())))
        .await
        .unwrap();
    assert!(!status.0.registration_enabled);

    service.set_registration_enabled(true).await.unwrap();
    let status = backend::auth::handlers::registration_status(State(AppState::new(pool)))
        .await
        .unwrap();
    assert!(status.0.registration_enabled);
}

#[sqlx::test]
async fn cli_admin_can_create_update_and_delete_users(pool: PgPool) {
    let email = format!("cli_{}@test.com", Uuid::new_v4());
    let create = AdminArgs {
        action: AdminAction::Create,
        target: None,
        email: Some(email.clone()),
        new_email: None,
        name: Some("CLI User".to_string()),
        password: Some("testpassword123".to_string()),
        is_admin: None,
    };
    backend::admin::cli::run(&pool, &create).await.unwrap();
    let user: Option<(Uuid, bool)> =
        sqlx::query_as("SELECT id, is_admin FROM users WHERE email = $1")
            .bind(&email)
            .fetch_optional(&pool)
            .await
            .unwrap();
    let (user_id, is_admin) = user.unwrap();
    assert!(is_admin);

    let member_email = format!("cli_member_{}@test.com", Uuid::new_v4());
    let create_member = AdminArgs {
        action: AdminAction::Create,
        target: None,
        email: Some(member_email.clone()),
        new_email: None,
        name: Some("CLI Member".to_string()),
        password: Some("testpassword123".to_string()),
        is_admin: None,
    };
    backend::admin::cli::run(&pool, &create_member)
        .await
        .unwrap();

    let update = AdminArgs {
        action: AdminAction::Update,
        target: Some(email.clone()),
        email: None,
        new_email: None,
        name: Some("CLI Renamed".to_string()),
        password: None,
        is_admin: Some(false),
    };
    // A normal update succeeds, while the CLI refuses to demote the only admin.
    let rename = AdminArgs {
        action: AdminAction::Update,
        target: Some(email.clone()),
        email: None,
        new_email: None,
        name: Some("CLI Renamed".to_string()),
        password: None,
        is_admin: None,
    };
    backend::admin::cli::run(&pool, &rename).await.unwrap();
    let name: String = sqlx::query_scalar("SELECT name FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(name, "CLI Renamed");
    assert!(backend::admin::cli::run(&pool, &update).await.is_err());

    let delete = AdminArgs {
        action: AdminAction::Delete,
        target: Some(member_email.clone()),
        email: None,
        new_email: None,
        name: None,
        password: None,
        is_admin: None,
    };
    backend::admin::cli::run(&pool, &delete).await.unwrap();
    let exists: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users WHERE email = $1)")
        .bind(member_email)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(!exists);
}

#[sqlx::test]
async fn ai_settings_encrypt_the_provider_key(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let service = SqlxAiService::new(pool.clone());
    let settings = service
        .update_settings(
            user_id,
            UpdateAiSettingsRequest {
                enabled: true,
                provider: Some("openai".to_string()),
                base_url: Some("https://api.example.com/v1".to_string()),
                model: Some("test-model".to_string()),
                api_key: Some("sk-test-secret".to_string()),
                clear_api_key: false,
            },
        )
        .await
        .unwrap();
    assert!(settings.configured);
    assert!(settings.enabled);
    let encrypted: Vec<u8> =
        sqlx::query_scalar("SELECT api_key_encrypted FROM ai_settings WHERE user_id = $1")
            .bind(user_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(!String::from_utf8_lossy(&encrypted).contains("sk-test-secret"));

    let cleared = service
        .update_settings(
            user_id,
            UpdateAiSettingsRequest {
                enabled: false,
                provider: None,
                base_url: None,
                model: None,
                api_key: None,
                clear_api_key: true,
            },
        )
        .await
        .unwrap();
    assert!(!cleared.configured);
    assert!(!cleared.enabled);
}

#[sqlx::test]
async fn ai_lists_models_from_the_provider(pool: PgPool) {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    let (user_id, _) = create_test_user(&pool).await;
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let response_body = r#"{"data":[{"id":"z-model"},{"id":"a-model"}]}"#.to_string();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = Vec::new();
        let mut chunk = [0u8; 4096];
        while request.windows(4).all(|window| window != b"\r\n\r\n") {
            let read = stream.read(&mut chunk).unwrap();
            if read == 0 {
                break;
            }
            request.extend_from_slice(&chunk[..read]);
        }
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            response_body.len(),
            response_body
        );
        stream.write_all(response.as_bytes()).unwrap();
    });

    let service = SqlxAiService::new(pool.clone());
    service
        .update_settings(
            user_id,
            UpdateAiSettingsRequest {
                enabled: true,
                provider: Some("openai".to_string()),
                base_url: Some(format!("http://127.0.0.1:{port}/v1")),
                model: Some("a-model".to_string()),
                api_key: Some("test-key".to_string()),
                clear_api_key: false,
            },
        )
        .await
        .unwrap();
    let models = service
        .models(user_id, AiModelsRequest { base_url: None })
        .await
        .unwrap();
    server.join().unwrap();
    assert_eq!(models.models, vec!["a-model", "z-model"]);
}

#[sqlx::test]
async fn ai_transcribes_audio_with_the_provider(pool: PgPool) {
    use base64::Engine;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    let (user_id, _) = create_test_user(&pool).await;
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let response_body = r#"{"text":"hello from speech"}"#.to_string();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = Vec::new();
        let mut chunk = [0u8; 4096];
        while request.windows(4).all(|window| window != b"\r\n\r\n") {
            let read = stream.read(&mut chunk).unwrap();
            if read == 0 {
                break;
            }
            request.extend_from_slice(&chunk[..read]);
        }
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            response_body.len(),
            response_body
        );
        stream.write_all(response.as_bytes()).unwrap();
    });

    let service = SqlxAiService::new(pool.clone());
    service
        .update_settings(
            user_id,
            UpdateAiSettingsRequest {
                enabled: true,
                provider: Some("openai".to_string()),
                base_url: Some(format!("http://127.0.0.1:{port}/v1")),
                model: Some("a-model".to_string()),
                api_key: Some("test-key".to_string()),
                clear_api_key: false,
            },
        )
        .await
        .unwrap();
    let audio = base64::engine::general_purpose::STANDARD.encode([1_u8, 2, 3, 4]);
    let result = service
        .transcribe(
            user_id,
            AiTranscriptionRequest {
                audio_base64: audio,
                mime_type: "audio/webm".to_string(),
            },
        )
        .await
        .unwrap();
    server.join().unwrap();
    assert_eq!(result.text, "hello from speech");
}

#[sqlx::test]
async fn ai_chat_executes_a_subscription_action(pool: PgPool) {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    let (user_id, _) = create_test_user(&pool).await;
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let model_content = serde_json::json!({
        "reply": "Created the subscription.",
        "actions": [{
            "type": "create_subscription",
            "data": {
                "name": "AI subscription",
                "amount": "9.99",
                "payment_anchor": "2026-01-01",
                "logo_url": "https://example.test/logo.png",
                "recurrence": {
                    "interval": 1,
                    "unit": "year",
                    "days": [],
                    "weekdays": [],
                    "dates": [
                        {"month": 1, "day": 15},
                        {"month": 6, "day": 15, "amount": "5.00"}
                    ]
                }
            }
        }]
    })
    .to_string();
    let response_body = serde_json::json!({
        "choices": [{ "message": { "role": "assistant", "content": model_content } }]
    })
    .to_string();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = Vec::new();
        let mut chunk = [0u8; 4096];
        while request.windows(4).all(|window| window != b"\r\n\r\n") {
            let read = stream.read(&mut chunk).unwrap();
            if read == 0 {
                break;
            }
            request.extend_from_slice(&chunk[..read]);
        }
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            response_body.len(),
            response_body
        );
        stream.write_all(response.as_bytes()).unwrap();
    });

    let service = SqlxAiService::new(pool.clone());
    service
        .update_settings(
            user_id,
            UpdateAiSettingsRequest {
                enabled: true,
                provider: Some("openai".to_string()),
                base_url: Some(format!("http://127.0.0.1:{port}/v1")),
                model: Some("test".to_string()),
                api_key: Some("test-key".to_string()),
                clear_api_key: false,
            },
        )
        .await
        .unwrap();
    let response = service
        .chat(
            user_id,
            backend::ai::models::AiChatRequest {
                messages: vec![backend::ai::models::AiMessage {
                    role: "user".to_string(),
                    content: "Add a 9.99 monthly subscription called AI subscription".to_string(),
                }],
            },
        )
        .await
        .unwrap();
    server.join().unwrap();
    assert!(response.actions.iter().any(|action| action.success));
    let (name, logo, recurrence): (Option<String>, Option<String>, Option<String>) =
        sqlx::query_as(
            "SELECT name, logo_url, recurrence::text FROM subscriptions WHERE user_id = $1",
        )
        .bind(user_id)
        .fetch_optional(&pool)
        .await
        .unwrap()
        .map(
            |(name, logo, recurrence): (String, Option<String>, String)| {
                (Some(name), logo, Some(recurrence))
            },
        )
        .unwrap_or((None, None, None));
    assert_eq!(name.as_deref(), Some("AI subscription"));
    assert_eq!(logo.as_deref(), Some("https://example.test/logo.png"));
    assert!(recurrence.unwrap().contains("\"month\": 6"));
}

// ── HTTP handler coverage ─────────────────────────────────────────────────────

fn auth_headers(token: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(AUTHORIZATION, format!("Bearer {token}").parse().unwrap());
    headers
}

#[sqlx::test]
async fn debt_handlers_cover_the_full_api(pool: PgPool) {
    use backend::debts::{handlers, models::UpdateDebtRequest};
    use backend::shared::OptionalQuery;

    let (_, token) = create_test_user(&pool).await;
    let state = AppState::new(pool.clone());
    let headers = auth_headers(&token);
    let req = CreateDebtRequest {
        name: "Handler debt".to_string(),
        total_amount: Decimal::from(100),
        currency: "EUR".to_string(),
        account_id: Uuid::nil(),
        category_id: None,
        debt_type: "manual".to_string(),
        monthly_payment: None,
        payment_days: Vec::new(),
        notes: None,
        logo_url: None,

        first_payment: Some(NaiveDate::from_ymd_opt(2024, 1, 1).unwrap()),
        recurrence: None,
    };
    let (status, Json(created)) = handlers::create(
        State(state.clone()),
        OptionalQuery(None),
        headers.clone(),
        Json(req),
    )
    .await
    .unwrap();
    assert_eq!(status, axum::http::StatusCode::CREATED);
    assert_eq!(created.name, "Handler debt");

    let Json(list) = handlers::list(State(state.clone()), OptionalQuery(None), headers.clone())
        .await
        .unwrap();
    assert_eq!(list.len(), 1);

    let Json(found) = handlers::get(
        State(state.clone()),
        OptionalQuery(None),
        axum::extract::Path(created.id),
        headers.clone(),
    )
    .await
    .unwrap();
    assert_eq!(found.id, created.id);

    let Json(updated) = handlers::update(
        State(state.clone()),
        OptionalQuery(None),
        axum::extract::Path(created.id),
        headers.clone(),
        Json(UpdateDebtRequest {
            name: Some("Renamed handler debt".to_string()),
            ..Default::default()
        }),
    )
    .await
    .unwrap();
    assert_eq!(updated.name, "Renamed handler debt");

    let Json(paid) = handlers::record_payment(
        State(state.clone()),
        OptionalQuery(None),
        axum::extract::Path(created.id),
        headers.clone(),
        Json(RecordDebtPaymentRequest {
            source: None,
            amount: Decimal::from(10),
            paid_on: NaiveDate::from_ymd_opt(2024, 2, 1).unwrap(),
            note: Some("handler payment".to_string()),
        }),
    )
    .await
    .unwrap();
    assert_eq!(paid.remaining_amount, Decimal::from(90));

    let Json(payments) = handlers::payments(
        State(state.clone()),
        OptionalQuery(None),
        axum::extract::Path(created.id),
        headers.clone(),
    )
    .await
    .unwrap();
    assert_eq!(payments.len(), 1);

    let status = handlers::delete(
        State(state.clone()),
        OptionalQuery(None),
        axum::extract::Path(created.id),
        headers.clone(),
    )
    .await
    .unwrap();
    assert_eq!(status, axum::http::StatusCode::NO_CONTENT);

    let missing = handlers::get(
        State(state.clone()),
        OptionalQuery(None),
        axum::extract::Path(Uuid::new_v4()),
        headers,
    )
    .await;
    assert!(missing.is_err());
    let unauthorized = handlers::list(State(state), OptionalQuery(None), HeaderMap::new()).await;
    assert!(unauthorized.is_err());
}

#[sqlx::test]
async fn account_handlers_cover_crud_and_defaults(pool: PgPool) {
    use backend::accounts::{handlers, models::SetDefaultAccountRequest};
    use backend::shared::OptionalQuery;

    let (_, token) = create_test_user(&pool).await;
    let state = AppState::new(pool);
    let headers = auth_headers(&token);

    let Json(initial) = handlers::list(State(state.clone()), OptionalQuery(None), headers.clone())
        .await
        .unwrap();
    assert_eq!(initial.len(), 1);
    let original_id = initial[0].id;

    let Json(with_counts) =
        handlers::list_with_counts(State(state.clone()), OptionalQuery(None), headers.clone())
            .await
            .unwrap();
    assert_eq!(with_counts.len(), 1);

    let Json(created) = handlers::create(
        State(state.clone()),
        OptionalQuery(None),
        headers.clone(),
        Json(CreateAccountRequest {
            name: "Handler account".to_string(),
            icon: Some("Wallet".to_string()),
            color: Some("#123456".to_string()),
        }),
    )
    .await
    .unwrap()
    .1;
    assert_eq!(created.name, "Handler account");

    let Json(found) = handlers::get(
        State(state.clone()),
        OptionalQuery(None),
        axum::extract::Path(created.id),
        headers.clone(),
    )
    .await
    .unwrap();
    assert_eq!(found.id, created.id);

    let Json(updated) = handlers::update(
        State(state.clone()),
        OptionalQuery(None),
        axum::extract::Path(created.id),
        headers.clone(),
        Json(UpdateAccountRequest {
            name: Some("Updated handler account".to_string()),
            icon: serde_json::json!("PiggyBank"),
            color: serde_json::json!("#abcdef"),
        }),
    )
    .await
    .unwrap();
    assert_eq!(updated.name, "Updated handler account");
    assert_eq!(updated.icon.as_deref(), Some("PiggyBank"));

    let Json(default) = handlers::set_default(
        State(state.clone()),
        OptionalQuery(None),
        headers.clone(),
        Json(SetDefaultAccountRequest { id: created.id }),
    )
    .await
    .unwrap();
    assert!(default.is_default);

    let status = handlers::delete(
        State(state.clone()),
        OptionalQuery(None),
        axum::extract::Path(created.id),
        headers.clone(),
    )
    .await;
    assert!(status.is_err());

    handlers::set_default(
        State(state.clone()),
        OptionalQuery(None),
        headers.clone(),
        Json(SetDefaultAccountRequest { id: original_id }),
    )
    .await
    .unwrap();
    let status = handlers::delete(
        State(state.clone()),
        OptionalQuery(None),
        axum::extract::Path(created.id),
        headers.clone(),
    )
    .await
    .unwrap();
    assert_eq!(status, axum::http::StatusCode::NO_CONTENT);

    let missing = handlers::get(
        State(state.clone()),
        OptionalQuery(None),
        axum::extract::Path(Uuid::new_v4()),
        headers,
    )
    .await;
    assert!(missing.is_err());
    let unauthorized = handlers::list(State(state), OptionalQuery(None), HeaderMap::new()).await;
    assert!(unauthorized.is_err());
}

#[sqlx::test]
async fn notification_channel_handlers_cover_listing_updates_and_summary(pool: PgPool) {
    use backend::notifications::channel_handlers;
    use backend::shared::OptionalQuery;

    let (_, token) = create_test_user(&pool).await;
    let state = AppState::new(pool);
    let headers = auth_headers(&token);

    let Json(channels) =
        channel_handlers::list_channels(State(state.clone()), OptionalQuery(None), headers.clone())
            .await
            .unwrap();
    assert_eq!(channels.len(), NotificationProvider::ALL.len());

    let Json(updated) = channel_handlers::update_channel(
        State(state.clone()),
        OptionalQuery(None),
        axum::extract::Path("ntfy".to_string()),
        headers.clone(),
        Json(UpdateNotificationChannelRequest {
            enabled: true,
            config: serde_json::json!({
                "server": "https://ntfy.sh",
                "topic": "handler-test",
                "token": "secret"
            }),
        }),
    )
    .await
    .unwrap();
    assert!(updated.enabled);
    assert_eq!(updated.config["token"], MASKED_VALUE);

    let unknown = channel_handlers::update_channel(
        State(state.clone()),
        OptionalQuery(None),
        axum::extract::Path("unknown".to_string()),
        headers.clone(),
        Json(UpdateNotificationChannelRequest {
            enabled: false,
            config: serde_json::json!({}),
        }),
    )
    .await;
    assert!(unknown.is_err());

    let unknown_test = channel_handlers::test_channel(
        State(state.clone()),
        OptionalQuery(None),
        axum::extract::Path("unknown".to_string()),
        headers.clone(),
        Json(channel_handlers::TestChannelRequest { config: None }),
    )
    .await;
    assert!(unknown_test.is_err());

    let Json(summary) =
        channel_handlers::get_summary(State(state.clone()), OptionalQuery(None), headers.clone())
            .await
            .unwrap();
    assert!(summary.timezone.is_empty() == false);

    let Json(saved) = channel_handlers::update_summary(
        State(state.clone()),
        OptionalQuery(None),
        headers.clone(),
        Json(UpdateSummaryNotificationSettingsRequest {
            enabled: true,
            frequency: "weekly".to_string(),
            weekday: Some(1),
            day_of_month: None,
            hour: 9,
            minute: 30,
            timezone: "UTC".to_string(),
            period: "current".to_string(),
        }),
    )
    .await
    .unwrap();
    assert!(saved.enabled);
    assert_eq!(saved.frequency, "weekly");

    let unauthorized =
        channel_handlers::list_channels(State(state), OptionalQuery(None), HeaderMap::new()).await;
    assert!(unauthorized.is_err());
}

#[sqlx::test]
async fn currency_handlers_cover_settings(pool: PgPool) {
    use backend::currency::handlers::{self, SettingsQuery};
    use backend::currency::service::UpdateCurrencySettingsRequest;

    let (_, token) = create_test_user(&pool).await;
    let state = AppState::new(pool);
    let headers = auth_headers(&token);
    let query = || SettingsQuery { token: None };

    let Json(settings) = handlers::get_settings(
        State(state.clone()),
        axum::extract::Query(query()),
        headers.clone(),
    )
    .await
    .unwrap();
    assert!(!settings.provider.is_empty());

    let Json(updated) = handlers::update_settings(
        State(state.clone()),
        axum::extract::Query(query()),
        headers.clone(),
        Json(UpdateCurrencySettingsRequest {
            provider: Some("frankfurter".to_string()),
            fixer_api_key: None,
            clear_fixer_api_key: true,
        }),
    )
    .await
    .unwrap();
    assert_eq!(updated.provider, "frankfurter");

    let unauthorized = handlers::get_settings(
        State(state),
        axum::extract::Query(query()),
        HeaderMap::new(),
    )
    .await;
    assert!(unauthorized.is_err());
}

#[sqlx::test]
async fn admin_handlers_cover_settings_backups_roles_and_deletion(pool: PgPool) {
    use backend::admin::{
        handlers,
        models::{UpdateAdminRoleRequest, UpdateAdminSettingsRequest},
    };
    use backend::shared::OptionalQuery;

    let (_, admin_token) = create_test_user(&pool).await;
    let (member_id, _) = create_test_user(&pool).await;
    let state = AppState::new(pool);
    let headers = auth_headers(&admin_token);

    let Json(initial) =
        handlers::get_settings(State(state.clone()), OptionalQuery(None), headers.clone())
            .await
            .unwrap();
    assert!(initial.registration_enabled);

    let Json(disabled) = handlers::update_settings(
        State(state.clone()),
        OptionalQuery(None),
        headers.clone(),
        Json(UpdateAdminSettingsRequest {
            registration_enabled: false,
        }),
    )
    .await
    .unwrap();
    assert!(!disabled.registration_enabled);

    let Json(backup) =
        handlers::full_backup(State(state.clone()), OptionalQuery(None), headers.clone())
            .await
            .unwrap();
    assert!(!backup.tables.is_empty());

    let Json(promoted) = handlers::update_role(
        State(state.clone()),
        axum::extract::Path(member_id),
        OptionalQuery(None),
        headers.clone(),
        Json(UpdateAdminRoleRequest { is_admin: true }),
    )
    .await
    .unwrap();
    assert!(promoted.is_admin);

    let Json(demoted) = handlers::update_role(
        State(state.clone()),
        axum::extract::Path(member_id),
        OptionalQuery(None),
        headers.clone(),
        Json(UpdateAdminRoleRequest { is_admin: false }),
    )
    .await
    .unwrap();
    assert!(!demoted.is_admin);

    let Json(deleted) = handlers::delete_user(
        State(state.clone()),
        axum::extract::Path(member_id),
        OptionalQuery(None),
        headers.clone(),
    )
    .await
    .unwrap();
    assert_eq!(deleted["deleted"], true);

    let Json(restored) = handlers::restore_backup(
        State(state.clone()),
        OptionalQuery(None),
        headers.clone(),
        Json(backup),
    )
    .await
    .unwrap();
    assert_eq!(restored.restored_tables, 14);

    let unauthorized =
        handlers::list_users(State(state), OptionalQuery(None), HeaderMap::new()).await;
    assert!(unauthorized.is_err());
}

fn ai_provider_server(
    status: &'static str,
    body: &'static str,
) -> (u16, std::thread::JoinHandle<()>) {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = Vec::new();
        let mut chunk = [0u8; 4096];
        while request.windows(4).all(|window| window != b"\r\n\r\n") {
            let read = stream.read(&mut chunk).unwrap();
            if read == 0 {
                break;
            }
            request.extend_from_slice(&chunk[..read]);
        }
        let response = format!(
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        stream.write_all(response.as_bytes()).unwrap();
    });
    (port, handle)
}

async fn configure_ai(pool: &PgPool, user_id: Uuid, base_url: String, enabled: bool) {
    SqlxAiService::new(pool.clone())
        .update_settings(
            user_id,
            UpdateAiSettingsRequest {
                enabled,
                provider: Some("openai".to_string()),
                base_url: Some(base_url),
                model: Some("a-model".to_string()),
                api_key: Some("test-key".to_string()),
                clear_api_key: false,
            },
        )
        .await
        .unwrap();
}

#[sqlx::test]
async fn ai_rejects_unconfigured_and_disabled_users(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let service = SqlxAiService::new(pool.clone());
    assert!(
        service
            .models(user_id, AiModelsRequest { base_url: None })
            .await
            .is_err()
    );

    configure_ai(&pool, user_id, "https://example.test/v1".to_string(), false).await;
    assert!(
        service
            .models(user_id, AiModelsRequest { base_url: None })
            .await
            .is_err()
    );
}

#[sqlx::test]
async fn ai_surfaces_provider_failures(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let service = SqlxAiService::new(pool.clone());

    let (port, server) = ai_provider_server("500 Internal Server Error", "{\"error\":\"boom\"}");
    configure_ai(&pool, user_id, format!("http://127.0.0.1:{port}/v1"), true).await;
    assert!(
        service
            .models(user_id, AiModelsRequest { base_url: None })
            .await
            .is_err()
    );
    server.join().unwrap();

    let (port, server) = ai_provider_server("200 OK", "not-json");
    configure_ai(&pool, user_id, format!("http://127.0.0.1:{port}/v1"), true).await;
    assert!(
        service
            .models(user_id, AiModelsRequest { base_url: None })
            .await
            .is_err()
    );
    server.join().unwrap();
}

#[sqlx::test]
async fn ai_transcription_validates_audio_and_provider_errors(pool: PgPool) {
    use base64::Engine;

    let (user_id, _) = create_test_user(&pool).await;
    let service = SqlxAiService::new(pool.clone());
    configure_ai(&pool, user_id, "https://example.test/v1".to_string(), true).await;

    let valid_audio = base64::engine::general_purpose::STANDARD.encode([1_u8, 2, 3]);
    for (audio, mime) in [
        (valid_audio.clone(), "text/plain".to_string()),
        ("not-base64".to_string(), "audio/webm".to_string()),
        (String::new(), "audio/webm".to_string()),
    ] {
        assert!(matches!(
            service
                .transcribe(
                    user_id,
                    AiTranscriptionRequest {
                        audio_base64: audio,
                        mime_type: mime,
                    },
                )
                .await,
            Err(AppError::BadRequest(_))
        ));
    }

    let (port, server) = ai_provider_server("404 Not Found", "{}");
    configure_ai(&pool, user_id, format!("http://127.0.0.1:{port}/v1"), true).await;
    assert!(matches!(
        service
            .transcribe(
                user_id,
                AiTranscriptionRequest {
                    audio_base64: valid_audio.clone(),
                    mime_type: "audio/webm".to_string(),
                },
            )
            .await,
        Err(AppError::BadRequest(_))
    ));
    server.join().unwrap();

    let (port, server) = ai_provider_server("500 Internal Server Error", "{\"error\":\"boom\"}");
    configure_ai(&pool, user_id, format!("http://127.0.0.1:{port}/v1"), true).await;
    assert!(
        service
            .transcribe(
                user_id,
                AiTranscriptionRequest {
                    audio_base64: valid_audio,
                    mime_type: "audio/webm".to_string(),
                },
            )
            .await
            .is_err()
    );
    server.join().unwrap();
}

#[sqlx::test]
async fn demo_service_creates_and_resets_a_populated_user(pool: PgPool) {
    use backend::demo::service::DemoService;

    let email = format!("demo_{}@test.com", Uuid::new_v4());
    DemoService::create_demo_user(&pool, &email, "hash")
        .await
        .unwrap();
    DemoService::create_demo_user(&pool, &email, "hash2")
        .await
        .unwrap();

    let demo_id: Uuid = sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
        .bind(&email)
        .fetch_one(&pool)
        .await
        .unwrap();
    DemoService::reset_demo_data(&pool, demo_id).await.unwrap();

    let demo_name: String = sqlx::query_scalar("SELECT name FROM users WHERE id = $1")
        .bind(demo_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(demo_name, "John Doe");

    let subscriptions: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM subscriptions WHERE user_id = $1")
            .bind(demo_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    let one_off_payments: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM one_off_payments WHERE user_id = $1")
            .bind(demo_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    let accounts: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM accounts WHERE user_id = $1")
        .bind(demo_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    let categories: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM categories WHERE user_id = $1")
        .bind(demo_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(subscriptions, 13);
    assert!(one_off_payments >= 6);
    assert_eq!(accounts, 4);
    assert_eq!(categories, 8);

    let billing_days: Vec<i32> = sqlx::query_scalar(
        "SELECT DISTINCT COALESCE(schedule_day, (recurrence->'days'->>0)::int)
         FROM subscriptions
         WHERE user_id = $1 AND recurrence->>'unit' = 'month'
         ORDER BY 1",
    )
    .bind(demo_id)
    .fetch_all(&pool)
    .await
    .unwrap();
    let logos: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM subscriptions WHERE user_id = $1 AND logo_url IS NOT NULL",
    )
    .bind(demo_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    let debts: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM debts WHERE user_id = $1")
        .bind(demo_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    let account_colors: i64 =
        sqlx::query_scalar("SELECT COUNT(DISTINCT color) FROM accounts WHERE user_id = $1")
            .bind(demo_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(
        billing_days.len() > 1,
        "charges must fall on different days"
    );
    assert_eq!(logos, 13, "every plan carries a logo");
    assert_eq!(debts, 3);
    assert_eq!(account_colors, 4);

    DemoService::reset_demo_data(&pool, demo_id).await.unwrap();
    let subscriptions: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM subscriptions WHERE user_id = $1")
            .bind(demo_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(subscriptions, 13);
}

#[sqlx::test]
async fn debt_service_rejects_invalid_requests_and_missing_records(pool: PgPool) {
    use backend::debts::models::{DEBT_TYPE_MANUAL, UpdateDebtRequest};

    let (user_id, _) = create_test_user(&pool).await;
    let base = CreateDebtRequest {
        name: "Debt".into(),
        total_amount: Decimal::from(100),
        currency: "EUR".into(),
        account_id: Uuid::nil(),
        category_id: None,
        debt_type: DEBT_TYPE_MANUAL.into(),
        monthly_payment: None,
        payment_days: Vec::new(),
        notes: None,
        logo_url: None,

        first_payment: None,
        recurrence: None,
    };

    let mut invalid = base.clone();
    invalid.debt_type = "credit".into();
    assert!(DebtService::create(&pool, user_id, invalid).await.is_err());
    invalid = base.clone();
    invalid.total_amount = Decimal::ZERO;
    assert!(DebtService::create(&pool, user_id, invalid).await.is_err());
    invalid = base.clone();
    invalid.name = " ".into();
    assert!(DebtService::create(&pool, user_id, invalid).await.is_err());
    invalid = base.clone();
    invalid.account_id = Uuid::new_v4();
    assert!(DebtService::create(&pool, user_id, invalid).await.is_err());
    invalid = base.clone();
    invalid.category_id = Some(Uuid::new_v4());
    assert!(DebtService::create(&pool, user_id, invalid).await.is_err());

    let missing = Uuid::new_v4();
    assert!(
        DebtService::get_by_id(&pool, user_id, missing)
            .await
            .is_err()
    );
    assert!(
        DebtService::update(&pool, user_id, missing, UpdateDebtRequest::default())
            .await
            .is_err()
    );
    assert!(DebtService::delete(&pool, user_id, missing).await.is_err());
    assert!(
        DebtService::payments(&pool, user_id, missing)
            .await
            .is_err()
    );
    assert!(
        DebtService::record_payment(
            &pool,
            user_id,
            missing,
            RecordDebtPaymentRequest {
                source: None,
                amount: Decimal::from(1),
                paid_on: NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(),
                note: None,
            },
        )
        .await
        .is_err()
    );

    let debt = DebtService::create(&pool, user_id, base).await.unwrap();
    for amount in [Decimal::ZERO, Decimal::from(-1), Decimal::from(101)] {
        assert!(
            DebtService::record_payment(
                &pool,
                user_id,
                debt.id,
                RecordDebtPaymentRequest {
                    source: None,
                    amount,
                    paid_on: NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(),
                    note: None,
                },
            )
            .await
            .is_err()
        );
    }

    let (other_user, _) = create_test_user(&pool).await;
    assert!(
        DebtService::get_by_id(&pool, other_user, debt.id)
            .await
            .is_err()
    );
    assert!(
        DebtService::delete(&pool, other_user, debt.id)
            .await
            .is_err()
    );
}

#[sqlx::test]
async fn category_handlers_cover_crud_and_defaults(pool: PgPool) {
    use backend::categories::{
        handlers,
        models::{SetDefaultRequest, UpdateCategoryRequest},
    };
    use backend::shared::OptionalQuery;

    let (_, token) = create_test_user(&pool).await;
    let state = AppState::new(pool);
    let headers = auth_headers(&token);

    let Json(categories) =
        handlers::list(State(state.clone()), OptionalQuery(None), headers.clone())
            .await
            .unwrap();
    assert_eq!(categories.len(), 1);
    let system_id = categories[0].id;

    let Json(with_counts) =
        handlers::list_with_counts(State(state.clone()), OptionalQuery(None), headers.clone())
            .await
            .unwrap();
    assert_eq!(with_counts.len(), 1);

    let (status, Json(created)) = handlers::create(
        State(state.clone()),
        OptionalQuery(None),
        headers.clone(),
        Json(CreateCategoryRequest {
            name: "Handler category".into(),
            icon: Some("Tag".into()),
            color: Some("#123456".into()),
        }),
    )
    .await
    .unwrap();
    assert_eq!(status, axum::http::StatusCode::CREATED);

    let Json(found) = handlers::get(
        State(state.clone()),
        OptionalQuery(None),
        axum::extract::Path(created.id),
        headers.clone(),
    )
    .await
    .unwrap();
    assert_eq!(found.id, created.id);

    let Json(updated) = handlers::update(
        State(state.clone()),
        OptionalQuery(None),
        axum::extract::Path(created.id),
        headers.clone(),
        Json(UpdateCategoryRequest {
            name: Some("Renamed".into()),
            icon: serde_json::json!("Folder"),
            color: serde_json::json!("#abcdef"),
        }),
    )
    .await
    .unwrap();
    assert_eq!(updated.name, "Renamed");

    let Json(default) = handlers::set_default(
        State(state.clone()),
        OptionalQuery(None),
        headers.clone(),
        Json(SetDefaultRequest { id: system_id }),
    )
    .await
    .unwrap();
    assert!(default.is_default);

    assert!(
        handlers::delete(
            State(state.clone()),
            OptionalQuery(None),
            axum::extract::Path(system_id),
            headers.clone(),
        )
        .await
        .is_err()
    );
    let status = handlers::delete(
        State(state.clone()),
        OptionalQuery(None),
        axum::extract::Path(created.id),
        headers.clone(),
    )
    .await
    .unwrap();
    assert_eq!(status, axum::http::StatusCode::NO_CONTENT);

    assert!(
        handlers::get(
            State(state.clone()),
            OptionalQuery(None),
            axum::extract::Path(Uuid::new_v4()),
            headers.clone(),
        )
        .await
        .is_err()
    );
    assert!(
        handlers::list(State(state), OptionalQuery(None), HeaderMap::new())
            .await
            .is_err()
    );
}

#[sqlx::test]
async fn one_off_payment_handlers_cover_crud_and_date_range(pool: PgPool) {
    use backend::one_off_payments::{handlers::DateRangeQuery, models::UpdateOneOffPaymentRequest};
    use backend::shared::OptionalQuery;

    let (_, token) = create_test_user(&pool).await;
    let state = AppState::new(pool);
    let headers = auth_headers(&token);
    let date = NaiveDate::from_ymd_opt(2026, 2, 1).unwrap();

    let (status, Json(created)) = backend::one_off_payments::handlers::create(
        State(state.clone()),
        OptionalQuery(None),
        headers.clone(),
        Json(
            backend::one_off_payments::models::CreateOneOffPaymentRequest {
                name: "Handler one_off_payment".into(),
                amount: Decimal::from(5),
                currency: "EUR".into(),
                date,
                account_id: Uuid::nil(),
                category_id: None,
                notes: None,
                logo_url: None,
            },
        ),
    )
    .await
    .unwrap();
    assert_eq!(status, axum::http::StatusCode::CREATED);

    let Json(listed) = backend::one_off_payments::handlers::list(
        State(state.clone()),
        OptionalQuery(None),
        headers.clone(),
    )
    .await
    .unwrap();
    assert_eq!(listed.len(), 1);

    let Json(found) = backend::one_off_payments::handlers::get(
        State(state.clone()),
        OptionalQuery(None),
        axum::extract::Path(created.id),
        headers.clone(),
    )
    .await
    .unwrap();
    assert_eq!(found.id, created.id);

    let Json(updated) = backend::one_off_payments::handlers::update(
        State(state.clone()),
        OptionalQuery(None),
        axum::extract::Path(created.id),
        headers.clone(),
        Json(UpdateOneOffPaymentRequest {
            is_paused: Some(true),
            name: Some("Updated one_off_payment".into()),
            amount: None,
            currency: None,
            date: None,
            account_id: None,
            category_id: None,
            notes: None,
            logo_url: None,
        }),
    )
    .await
    .unwrap();
    assert_eq!(updated.name, "Updated one_off_payment");

    let Json(in_range) = backend::one_off_payments::handlers::by_date_range(
        State(state.clone()),
        OptionalQuery(Some(DateRangeQuery {
            token: None,
            from_date: Some("2026-01-01".into()),
            to_date: Some("2026-03-01".into()),
        })),
        headers.clone(),
    )
    .await
    .unwrap();
    assert!(in_range.first().expect("payment in date range").is_paused);

    let request = serde_json::from_value(serde_json::json!({"is_paused": false}))
        .expect("a resume request only needs the pause field");
    let Json(resumed) = backend::one_off_payments::handlers::update(
        State(state.clone()),
        OptionalQuery(None),
        axum::extract::Path(created.id),
        headers.clone(),
        Json(request),
    )
    .await
    .expect("resume the stored payment");
    assert_eq!((resumed.is_paused, resumed.date), (false, date));

    let status = backend::one_off_payments::handlers::delete(
        State(state.clone()),
        OptionalQuery(None),
        axum::extract::Path(created.id),
        headers.clone(),
    )
    .await
    .unwrap();
    assert_eq!(status, axum::http::StatusCode::NO_CONTENT);
    assert!(
        backend::one_off_payments::handlers::get(
            State(state.clone()),
            OptionalQuery(None),
            axum::extract::Path(created.id),
            headers.clone(),
        )
        .await
        .is_err()
    );
    assert!(
        backend::one_off_payments::handlers::list(
            State(state),
            OptionalQuery(None),
            HeaderMap::new(),
        )
        .await
        .is_err()
    );
}

#[sqlx::test]
async fn subscription_handlers_cover_crud_upcoming_and_calendar(pool: PgPool) {
    use backend::shared::OptionalQuery;
    use backend::subscriptions::handlers::CalendarQuery;
    use backend::subscriptions::models::UpdateSubscriptionRequest;
    use chrono::Datelike;

    let (_, token) = create_test_user(&pool).await;
    let state = AppState::new(pool);
    let headers = auth_headers(&token);
    let today = chrono::Utc::now().date_naive();

    let (status, Json(created)) = backend::subscriptions::handlers::create(
        State(state.clone()),
        OptionalQuery(None),
        headers.clone(),
        Json(CreateSubscriptionRequest {
            name: "Handler subscription".into(),
            amount: Decimal::from(9),
            currency: "EUR".into(),
            frequency: "monthly".into(),
            schedule_day: Some(today.day() as i16),
            schedule_month: None,
            recurrence: None,
            is_active: Some(true),
            payment_anchor: today,
            end_date: None,
            account_id: Uuid::nil(),
            category_id: None,
            notes: None,
            first_payment: None,
            kind: "subscription".to_string(),
            logo_url: None,
        }),
    )
    .await
    .unwrap();
    assert_eq!(status, axum::http::StatusCode::CREATED);

    let Json(listed) = backend::subscriptions::handlers::list(
        State(state.clone()),
        OptionalQuery(None),
        headers.clone(),
    )
    .await
    .unwrap();
    assert_eq!(listed.len(), 1);

    let Json(found) = backend::subscriptions::handlers::get(
        State(state.clone()),
        OptionalQuery(None),
        axum::extract::Path(created.id),
        headers.clone(),
    )
    .await
    .unwrap();
    assert_eq!(found.id, created.id);

    let Json(updated) = backend::subscriptions::handlers::update(
        State(state.clone()),
        OptionalQuery(None),
        axum::extract::Path(created.id),
        headers.clone(),
        Json(UpdateSubscriptionRequest {
            name: Some("Updated subscription".into()),
            amount: None,
            currency: None,
            frequency: None,
            schedule_day: None,
            schedule_month: None,
            recurrence: None,
            payment_anchor: None,
            end_date: None,
            clear_end_date: false,
            next_billing_date: None,
            account_id: None,
            category_id: None,
            is_active: None,
            notes: None,
            logo_url: None,

            kind: None,

            ..Default::default()
        }),
    )
    .await
    .unwrap();
    assert_eq!(updated.name, "Updated subscription");

    let Json(upcoming) = backend::subscriptions::handlers::upcoming(
        State(state.clone()),
        OptionalQuery(None),
        headers.clone(),
    )
    .await
    .unwrap();
    assert_eq!(upcoming.len(), 1);

    let Json(calendar) = backend::subscriptions::handlers::calendar(
        State(state.clone()),
        OptionalQuery(Some(CalendarQuery {
            token: None,
            year: Some(today.year()),
            month: Some(today.month()),
        })),
        headers.clone(),
    )
    .await
    .unwrap();
    assert_eq!(calendar.len(), 1);

    let status = backend::subscriptions::handlers::delete(
        State(state.clone()),
        OptionalQuery(None),
        axum::extract::Path(created.id),
        headers.clone(),
    )
    .await
    .unwrap();
    assert_eq!(status, axum::http::StatusCode::NO_CONTENT);
    assert!(
        backend::subscriptions::handlers::get(
            State(state.clone()),
            OptionalQuery(None),
            axum::extract::Path(created.id),
            headers.clone(),
        )
        .await
        .is_err()
    );
    assert!(
        backend::subscriptions::handlers::list(
            State(state),
            OptionalQuery(None),
            HeaderMap::new(),
        )
        .await
        .is_err()
    );
}

#[sqlx::test]
async fn notification_and_preference_handlers_cover_the_user_flow(pool: PgPool) {
    use backend::notifications::handlers::{self, NotificationQuery};
    use backend::notifications::models::UpdateNotificationPreferencesRequest;
    use backend::preferences::handlers as preference_handlers;
    use backend::preferences::models::UpdatePreferencesRequest;
    use backend::shared::OptionalQuery;

    let (user_id, token) = create_test_user(&pool).await;
    let state = AppState::new(pool.clone());
    let headers = auth_headers(&token);
    let notification_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO notifications (id, user_id, type, title, message, is_read) VALUES ($1, $2, 'reminder', 'Due soon', 'Message', false)",
    )
    .bind(notification_id)
    .bind(user_id)
    .execute(&pool)
    .await
    .unwrap();

    let Json(listed) = handlers::list(
        State(state.clone()),
        OptionalQuery(Some(NotificationQuery { token: None })),
        headers.clone(),
    )
    .await
    .unwrap();
    assert_eq!(listed.unread_count, 1);

    let Json(read) = handlers::mark_read(
        State(state.clone()),
        OptionalQuery(None),
        axum::extract::Path(notification_id.to_string()),
        headers.clone(),
    )
    .await
    .unwrap();
    assert_eq!(read["success"], true);

    let Json(all) =
        handlers::mark_all_read(State(state.clone()), OptionalQuery(None), headers.clone())
            .await
            .unwrap();
    assert!(all["marked_count"].is_number());

    let Json(deleted) = handlers::delete(
        State(state.clone()),
        OptionalQuery(None),
        axum::extract::Path(notification_id.to_string()),
        headers.clone(),
    )
    .await
    .unwrap();
    assert_eq!(deleted["success"], true);

    assert!(
        handlers::mark_read(
            State(state.clone()),
            OptionalQuery(None),
            axum::extract::Path("not-a-uuid".to_string()),
            headers.clone(),
        )
        .await
        .is_err()
    );

    let Json(preferences) = preference_handlers::get_preferences(
        State(state.clone()),
        OptionalQuery(None),
        headers.clone(),
    )
    .await
    .unwrap();
    assert!(!preferences.theme.is_empty());

    let Json(updated) = preference_handlers::update_preferences(
        State(state.clone()),
        OptionalQuery(None),
        headers.clone(),
        Json(UpdatePreferencesRequest {
            theme: Some("dark".into()),
            subscriptions_view: Some("list".into()),
            first_day_of_week: None,
            date_format: None,
        }),
    )
    .await
    .unwrap();
    assert_eq!(updated.theme, "dark");

    let Json(channel_preferences) = handlers::get_notification_preferences(
        State(state.clone()),
        OptionalQuery(None),
        headers.clone(),
    )
    .await
    .unwrap();
    assert!(!channel_preferences.preferences.is_empty());

    let Json(updated_channels) = handlers::update_notification_preferences(
        State(state.clone()),
        OptionalQuery(None),
        headers.clone(),
        Json(UpdateNotificationPreferencesRequest {
            preferences: vec![backend::notifications::models::UpdatePreferenceRequest {
                channel: "email".into(),
                enabled: true,
                reminder_days_before: 2,
            }],
        }),
    )
    .await
    .unwrap();
    assert!(
        updated_channels
            .preferences
            .iter()
            .any(|preference| preference.channel == "email")
    );

    let unauthorized = handlers::list(State(state), OptionalQuery(None), HeaderMap::new()).await;
    assert!(unauthorized.is_err());
}

#[sqlx::test]
async fn report_handler_rejects_invalid_periods_and_auth(pool: PgPool) {
    use backend::reports::handlers::{self, ReportQuery};
    use backend::shared::OptionalQuery;

    let (_, token) = create_test_user(&pool).await;
    let state = AppState::new(pool);
    let headers = auth_headers(&token);

    for (year, month) in [(2024, 0), (2024, 13), (1969, 1), (9999, 12)] {
        assert!(
            handlers::get_report(
                State(state.clone()),
                OptionalQuery(Some(ReportQuery {
                    token: None,
                    year: Some(year),
                    month: Some(month),
                })),
                headers.clone(),
            )
            .await
            .is_err()
        );
    }
    assert!(
        handlers::get_report(State(state), OptionalQuery(None), HeaderMap::new())
            .await
            .is_err()
    );
}

#[sqlx::test]
async fn auth_service_rejects_invalid_credentials_and_profiles(pool: PgPool) {
    use backend::auth::models::{LoginRequest, UpdateSettingsRequest};

    let (user_id, token) = create_test_user(&pool).await;
    let service = SqlxAuthService::new(pool.clone());
    let email: String = sqlx::query_scalar("SELECT email FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_one(&pool)
        .await
        .unwrap();

    assert!(
        service
            .login(LoginRequest {
                email: email.clone(),
                password: "wrong".into(),
            },)
            .await
            .is_err()
    );
    assert!(
        service
            .login(LoginRequest {
                email: "missing@test.com".into(),
                password: "password".into(),
            },)
            .await
            .is_err()
    );
    assert!(service.verify_token("invalid").await.is_err());

    let (other_id, _) = create_test_user(&pool).await;
    let other_email: String = sqlx::query_scalar("SELECT email FROM users WHERE id = $1")
        .bind(other_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(
        service
            .update_settings(
                user_id,
                UpdateSettingsRequest {
                    email: Some(other_email),
                    avatar: None,
                    name: None,
                    currency: None,
                },
            )
            .await
            .is_err()
    );
    assert!(
        service
            .delete_account(user_id, "wrong".to_string(),)
            .await
            .is_err()
    );
    assert!(
        service
            .delete_account(Uuid::new_v4(), "password".to_string())
            .await
            .is_err()
    );
    let _ = token;
}

#[sqlx::test]
async fn notification_service_handles_missing_notifications(pool: PgPool) {
    use backend::notifications::service::{NotificationServiceTrait, SqlxNotificationService};

    let (user_id, _) = create_test_user(&pool).await;
    let service = SqlxNotificationService::new(pool);
    let missing = Uuid::new_v4();
    assert!(service.mark_read(user_id, missing).await.is_err());
    assert!(service.delete(user_id, missing).await.is_err());
    assert_eq!(service.mark_all_read(user_id).await.unwrap(), 0);
    let list = service.list(user_id).await.unwrap();
    assert_eq!(list.notifications.len(), 0);
    assert_eq!(list.unread_count, 0);
}

#[sqlx::test]
async fn ai_chat_surfaces_provider_errors(pool: PgPool) {
    use backend::ai::models::{AiChatRequest, AiMessage};

    let (user_id, _) = create_test_user(&pool).await;
    let service = SqlxAiService::new(pool.clone());

    let (port, server) = ai_provider_server("500 Internal Server Error", "{\"error\":\"boom\"}");
    configure_ai(&pool, user_id, format!("http://127.0.0.1:{port}/v1"), true).await;
    let request = AiChatRequest {
        messages: vec![AiMessage {
            role: "user".into(),
            content: "hello".into(),
        }],
    };
    assert!(service.chat(user_id, request.clone()).await.is_err());
    server.join().unwrap();

    let (port, server) = ai_provider_server("200 OK", "not-json");
    configure_ai(&pool, user_id, format!("http://127.0.0.1:{port}/v1"), true).await;
    assert!(service.chat(user_id, request).await.is_err());
    server.join().unwrap();
}

#[sqlx::test]
async fn ai_settings_validate_base_urls_and_keys(pool: PgPool) {
    let (user_id, _) = create_test_user(&pool).await;
    let service = SqlxAiService::new(pool.clone());

    assert!(
        service
            .update_settings(
                user_id,
                UpdateAiSettingsRequest {
                    enabled: true,
                    provider: Some("openai".to_string()),
                    base_url: Some("not-a-url".to_string()),
                    model: Some("model".to_string()),
                    api_key: Some("key".to_string()),
                    clear_api_key: false,
                },
            )
            .await
            .is_err()
    );

    let disabled = service
        .update_settings(
            user_id,
            UpdateAiSettingsRequest {
                enabled: true,
                provider: Some("ollama".to_string()),
                base_url: Some("http://localhost:11434/v1".to_string()),
                model: Some("llama".to_string()),
                api_key: None,
                clear_api_key: true,
            },
        )
        .await
        .unwrap();
    assert!(!disabled.configured);

    assert!(
        service
            .models(
                user_id,
                AiModelsRequest {
                    base_url: Some("ftp://example.test".to_string()),
                },
            )
            .await
            .is_err()
    );
}

#[sqlx::test]
async fn subscription_service_rejects_invalid_or_missing_records(pool: PgPool) {
    use backend::subscriptions::models::UpdateSubscriptionRequest;

    let (user_id, _) = create_test_user(&pool).await;
    let missing = Uuid::new_v4();
    assert!(
        SubscriptionService::get_by_id(&pool, user_id, missing)
            .await
            .is_err()
    );
    assert!(
        SubscriptionService::update(
            &pool,
            user_id,
            missing,
            UpdateSubscriptionRequest::default()
        )
        .await
        .is_err()
    );
    assert!(
        SubscriptionService::delete(&pool, user_id, missing)
            .await
            .is_err()
    );

    let base = CreateSubscriptionRequest {
        name: "Invalid".into(),
        amount: Decimal::ZERO,
        currency: "EUR".into(),
        frequency: "monthly".into(),
        schedule_day: None,
        schedule_month: None,
        recurrence: None,
        is_active: None,
        payment_anchor: NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(),
        end_date: None,
        account_id: Uuid::nil(),
        category_id: None,
        notes: None,
        first_payment: None,
        kind: "subscription".to_string(),
        logo_url: None,
    };
    let mut invalid = base.clone();
    invalid.amount = Decimal::from(1);
    invalid.account_id = Uuid::new_v4();
    assert!(
        SubscriptionService::create(&pool, user_id, invalid)
            .await
            .is_err()
    );
    let mut invalid = base.clone();
    invalid.amount = Decimal::from(1);
    invalid.category_id = Some(Uuid::new_v4());
    assert!(
        SubscriptionService::create(&pool, user_id, invalid)
            .await
            .is_err()
    );
    let _ = base;
}

#[sqlx::test]
async fn auth_settings_verification_and_resend_flows(pool: PgPool) {
    use backend::auth::models::UpdateSettingsRequest;

    let (user_id, _) = create_test_user(&pool).await;
    let service = SqlxAuthService::new(pool.clone());

    let settings = service.get_settings(user_id).await.unwrap();
    assert_eq!(
        settings.email,
        service.get_user_by_id(user_id).await.unwrap().email
    );
    assert!(service.get_user_by_id(Uuid::new_v4()).await.is_err());

    let updated = service
        .update_settings(
            user_id,
            UpdateSettingsRequest {
                email: None,
                avatar: None,
                name: Some("New name".into()),
                currency: Some("USD".into()),
            },
        )
        .await
        .unwrap();
    assert_eq!(updated.name.as_deref(), Some("New name"));
    assert_eq!(updated.currency, "USD");

    sqlx::query("UPDATE users SET verified = false, verification_code = '123456' WHERE id = $1")
        .bind(user_id)
        .execute(&pool)
        .await
        .unwrap();
    assert!(
        service
            .verify_email(user_id, "000000".into())
            .await
            .is_err()
    );
    let verified = service
        .verify_email(user_id, "123456".into())
        .await
        .unwrap();
    assert!(verified.verified);
    let _ = service.resend_verification(user_id).await;

    sqlx::query("UPDATE users SET verified = false WHERE id = $1")
        .bind(user_id)
        .execute(&pool)
        .await
        .unwrap();
    let _ = service.resend_verification(user_id).await;
}
