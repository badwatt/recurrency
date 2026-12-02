//! Session state, server configuration and the REST calls used by the native
//! login flow.

use nsh_core::{prelude::*, storage::Storage};
use serde::{Deserialize, Serialize};

const TOKEN_KEY: &str = "recurrency.token";
const USER_KEY: &str = "recurrency.user";
const SERVER_KEY: &str = "recurrency.server";
pub const DEFAULT_SERVER: &str = "http://localhost:8080";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AuthUser {
    pub id: String,
    pub email: String,
    #[serde(default)]
    pub avatar: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub currency: String,
    #[serde(default)]
    pub verified: bool,
    #[serde(default)]
    pub is_admin: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AuthSession {
    pub token: String,
    pub user: AuthUser,
    #[serde(default)]
    pub requires_verification: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Session {
    Loading,
    SignedOut,
    SignedIn(AuthSession),
}

#[derive(Serialize)]
struct LoginRequest<'a> {
    email: &'a str,
    password: &'a str,
}

#[derive(Deserialize)]
struct DemoStatus {
    #[serde(default)]
    enabled: bool,
}

#[derive(Deserialize)]
struct DemoCredentials {
    email: String,
    password: String,
}

#[derive(Serialize)]
struct RegisterRequest<'a> {
    email: &'a str,
    password: &'a str,
    name: &'a str,
}

/// The user's currency, or EUR until a session is restored.
pub fn stored_currency() -> String {
    nsh_core::storage::Storage::get_item(USER_KEY)
        .and_then(|value| serde_json::from_str::<AuthUser>(&value).ok())
        .map(|user| user.currency)
        .filter(|currency| !currency.trim().is_empty())
        .unwrap_or_else(|| "EUR".to_string())
}

pub fn stored_server() -> String {
    let stored = Storage::get_item(SERVER_KEY)
        .map(|value| value.trim().trim_end_matches('/').to_string())
        .filter(|value| !value.is_empty());
    if let Some(server) = stored {
        #[cfg(target_arch = "wasm32")]
        if page_is_remote()
            && (server.starts_with("http://localhost")
                || server.starts_with("https://localhost")
                || server.starts_with("http://127.0.0.1")
                || server.starts_with("https://127.0.0.1"))
        {
            return default_server();
        }
        return server;
    }
    default_server()
}

#[cfg(target_arch = "wasm32")]
fn page_is_remote() -> bool {
    crate::web_files::page_host().is_some_and(|host| host != "localhost" && host != "127.0.0.1")
}

/// A page served by another machine reaches the backend on that machine.
pub fn default_server() -> String {
    #[cfg(target_arch = "wasm32")]
    {
        // A page served over TLS cannot call a plain-http API: the browser
        // blocks it as mixed content before the request leaves. There the API
        // is the page's own origin, which is how the all-in-one image serves
        // both; a development host keeps the backend on its own port.
        let page = crate::web_files::page_origin();
        let secure = crate::web_files::page_is_secure();
        if let Some(origin) = page
            && (secure || crate::web_files::page_port().as_deref() == Some("8080"))
            && !origin.contains("localhost")
            && !origin.contains("127.0.0.1")
        {
            return origin;
        }
        if let Some(host) = crate::web_files::page_host()
            && host != "localhost"
            && host != "127.0.0.1"
        {
            return format!("http://{host}:8080");
        }
    }
    DEFAULT_SERVER.to_string()
}

/// The signed-in user already in this device's storage, without asking the
/// server: the app can draw at once and revalidate behind the screen.
pub fn stored_session() -> Option<AuthSession> {
    let token = Storage::get_item(TOKEN_KEY).filter(|token| !token.is_empty())?;
    let user = serde_json::from_str::<AuthUser>(&Storage::get_item(USER_KEY)?).ok()?;
    Some(AuthSession {
        token,
        user,
        requires_verification: false,
    })
}

pub fn store_server(server: &str) {
    let _ = Storage::set_item(SERVER_KEY, server.trim().trim_end_matches('/'));
}

pub fn store_session(session: &AuthSession) {
    let _ = Storage::set_item(TOKEN_KEY, &session.token);
    if let Ok(user) = serde_json::to_string(&session.user) {
        let _ = Storage::set_item(USER_KEY, user);
    }
}

pub fn clear_session() {
    if crate::local::enabled() {
        crate::local::disable();
    }
    Storage::remove_item(TOKEN_KEY);
    Storage::remove_item(USER_KEY);
}

pub fn stored_token() -> String {
    Storage::get_item(TOKEN_KEY).unwrap_or_default()
}

pub fn has_stored_session() -> bool {
    Storage::get_item(TOKEN_KEY).is_some_and(|token| !token.is_empty())
        && Storage::get_item(USER_KEY).is_some()
}

pub async fn restore_session() -> Session {
    if crate::local::enabled() {
        let session = crate::local::session();
        store_session(&session);
        return Session::SignedIn(session);
    }
    let Some(token) = Storage::get_item(TOKEN_KEY).filter(|token| !token.is_empty()) else {
        return Session::SignedOut;
    };
    let Some(user_json) = Storage::get_item(USER_KEY) else {
        clear_session();
        return Session::SignedOut;
    };
    let Ok(user) = serde_json::from_str::<AuthUser>(&user_json) else {
        clear_session();
        return Session::SignedOut;
    };
    // Revalidate against the server. A token that no longer verifies is
    // discarded instead of showing a stale dashboard.
    let request = HttpRequest::get(format!("{}/api/settings", stored_server()))
        .header("Authorization", format!("Bearer {token}"));
    match fetch(request).await {
        Ok(response) if response.ok() => Session::SignedIn(AuthSession {
            token,
            user,
            requires_verification: false,
        }),
        // Only a server that says the token is no good ends the session: a
        // reload while it restarts, or a lost connection, must not.
        Ok(response) if matches!(response.status(), 401 | 403) => {
            clear_session();
            Session::SignedOut
        }
        _ => Session::SignedIn(AuthSession {
            token,
            user,
            requires_verification: false,
        }),
    }
}

pub async fn login(server: &str, email: &str, password: &str) -> Result<AuthSession, String> {
    let server = server.trim().trim_end_matches('/');
    let body = serde_json::to_string(&LoginRequest { email, password })
        .map_err(|error| error.to_string())?;
    let request = HttpRequest::post(format!("{server}/api/auth/login"), body)
        .header("Content-Type", "application/json");
    let response = fetch(request).await?;
    if !response.ok() {
        let status = response.status();
        let body = response.text();
        return Err(error_message(status, &body));
    }
    let body = response.text();
    let session = serde_json::from_str::<AuthSession>(&body)
        .map_err(|_| "The server returned an unexpected response".to_string())?;
    store_server(server);
    store_session(&session);
    Ok(session)
}

pub async fn demo_enabled(server: &str) -> bool {
    let server = server.trim().trim_end_matches('/');
    match fetch(format!("{server}/api/demo/status")).await {
        Ok(response) if response.ok() => serde_json::from_str::<DemoStatus>(&response.text())
            .map(|status| status.enabled)
            .unwrap_or(false),
        _ => false,
    }
}

pub async fn demo_login(server: &str) -> Result<AuthSession, String> {
    let server = server.trim().trim_end_matches('/');
    let response = fetch(format!("{server}/api/demo/init")).await?;
    if !response.ok() {
        return Err(error_message(response.status(), &response.text()));
    }
    let credentials: DemoCredentials = serde_json::from_str(&response.text())
        .map_err(|_| "The server returned an unexpected response".to_string())?;
    let session = login(server, &credentials.email, &credentials.password).await?;
    let reset = HttpRequest::post(format!("{server}/api/demo/reset"), "{}")
        .header("Authorization", format!("Bearer {}", session.token))
        .header("Content-Type", "application/json");
    let _ = fetch(reset).await;
    Ok(session)
}

pub async fn register(
    server: &str,
    name: &str,
    email: &str,
    password: &str,
) -> Result<AuthSession, String> {
    let server = server.trim().trim_end_matches('/');
    let body = serde_json::to_string(&RegisterRequest {
        email,
        password,
        name,
    })
    .map_err(|error| error.to_string())?;
    let request = HttpRequest::post(format!("{server}/api/auth/register"), body)
        .header("Content-Type", "application/json");
    let response = fetch(request).await?;
    if !response.ok() {
        let status = response.status();
        let body = response.text();
        return Err(error_message(status, &body));
    }
    let body = response.text();
    let session = serde_json::from_str::<AuthSession>(&body)
        .map_err(|_| "The server returned an unexpected response".to_string())?;
    store_server(server);
    store_session(&session);
    Ok(session)
}

#[derive(Serialize)]
struct VerifyEmailRequest<'a> {
    code: &'a str,
}

pub async fn verify_email(server: &str, token: &str, code: &str) -> Result<AuthUser, String> {
    let server = server.trim().trim_end_matches('/');
    let body =
        serde_json::to_string(&VerifyEmailRequest { code }).map_err(|error| error.to_string())?;
    let request = HttpRequest::post(format!("{server}/api/auth/verify-email"), body)
        .header("Authorization", format!("Bearer {token}"))
        .header("Content-Type", "application/json");
    let response = fetch(request).await?;
    if !response.ok() {
        return Err(error_message(response.status(), &response.text()));
    }
    serde_json::from_str::<AuthUser>(&response.text())
        .map_err(|_| "The server returned an unexpected response".to_string())
}

pub async fn resend_verification(server: &str, token: &str) -> Result<(), String> {
    let server = server.trim().trim_end_matches('/');
    let request = HttpRequest::post(format!("{server}/api/auth/resend-verification"), "{}")
        .header("Authorization", format!("Bearer {token}"))
        .header("Content-Type", "application/json");
    let response = fetch(request).await?;
    if response.ok() {
        Ok(())
    } else {
        Err(error_message(response.status(), &response.text()))
    }
}

fn error_message(status: u16, body: &str) -> String {
    let detail = serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|value| {
            value
                .get("error")
                .or_else(|| value.get("message"))
                .and_then(serde_json::Value::as_str)
                .map(str::to_string)
        });
    match (status, detail) {
        (401, _) => "Email or password is incorrect".to_string(),
        (_, Some(message)) if !message.is_empty() => message,
        _ => format!("The server answered {status}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_defaults_to_localhost() {
        assert_eq!(DEFAULT_SERVER, "http://localhost:8080");
    }

    #[test]
    fn auth_session_roundtrip() {
        let session = AuthSession {
            token: "token".to_string(),
            user: AuthUser {
                id: "id".to_string(),
                email: "user@example.com".to_string(),
                avatar: None,
                name: Some("User".to_string()),
                currency: "EUR".to_string(),
                verified: true,
                is_admin: false,
            },
            requires_verification: false,
        };
        let json = serde_json::to_string(&session).expect("session serializes");
        let back: AuthSession = serde_json::from_str(&json).expect("session parses");
        assert_eq!(session, back);
    }

    #[test]
    fn error_message_uses_api_error() {
        assert_eq!(
            error_message(400, r#"{"error":"Invalid email"}"#),
            "Invalid email"
        );
        assert_eq!(error_message(401, "{}"), "Email or password is incorrect");
    }
}
