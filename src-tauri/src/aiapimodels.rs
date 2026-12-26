use crate::{app_config::AppType, error::AppError, store::AppState};
use axum::{extract::Query, routing::get, Router};
use sha2::{Digest, Sha256};
use std::time::Duration;
use tokio::{net::TcpListener, sync::mpsc, time::timeout};
use uuid::Uuid;

#[derive(serde::Deserialize)]
struct Callback {
    code: String,
}

#[derive(serde::Deserialize)]
struct Credentials {
    secret: String,
}

#[tauri::command]
pub async fn aiapimodels_login(app: tauri::AppHandle) -> Result<String, String> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|_| "localhost")?;
    let port = listener.local_addr().map_err(|_| "localhost")?.port();
    let verifier = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    let challenge = format!("{:x}", Sha256::digest(verifier.as_bytes()));
    let (tx, mut rx) = mpsc::channel::<String>(1);
    let router = Router::new().route(
        &format!("/return/{challenge}"),
        get(move |Query(callback): Query<Callback>| async move {
            if callback.code.len() != 64 || !callback.code.bytes().all(|b| b.is_ascii_hexdigit()) {
                return "Invalid code";
            }
            let _ = tx.try_send(callback.code);
            "授权码已送达。请返回 AIAPIModelsSwitch 查看结果。 Return to AIAPIModelsSwitch to finish."
        }),
    );
    crate::host_open::open_url(
        &app,
        &format!("https://www.aiapimodels.com/console?cc={challenge}&port={port}#keys"),
    )?;
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let server = axum::serve(listener, router).with_graceful_shutdown(async {
        let _ = stopped.await;
    });
    let task = tokio::spawn(async move {
        let _ = server.await;
    });
    let result = timeout(Duration::from_secs(300), rx.recv()).await;
    let _ = stop.send(());
    if timeout(Duration::from_secs(2), task).await.is_err() {
        return Err("localhost".into());
    }
    let code = result.ok().flatten().ok_or("timeout")?;
    let response = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| "network")?
        .post("https://www.aiapimodels.com/api/cc-switch")
        .json(&serde_json::json!({"action":"exchange","code":code,"verifier":verifier}))
        .send()
        .await
        .map_err(|_| "network")?
        .error_for_status()
        .map_err(|_| "authorization")?;
    let key = response
        .json::<Credentials>()
        .await
        .map_err(|_| "authorization")?;
    if key.secret.is_empty() {
        return Err("authorization".into());
    }
    Ok(key.secret)
}

pub(crate) const DESKTOP_ID: &str = "aiapimodels-desktop";

// Codex preserves named routes for resumable sessions, even on switch to native
// login. Only remove the desktop-generated route if it still holds our key.
fn clear_codex_route(key: &str) -> Result<(), AppError> {
    use crate::codex_config::{get_codex_config_path, read_codex_config_text};
    let before = read_codex_config_text()?;
    let mut doc = before
        .parse::<toml_edit::DocumentMut>()
        .map_err(|_| AppError::Message("Invalid Codex configuration".into()))?;
    let Some(routes) = doc
        .get_mut("model_providers")
        .and_then(|t| t.as_table_like_mut())
    else {
        return Ok(());
    };
    let Some(route) = routes.get("aiapimodels").and_then(|t| t.as_table_like()) else {
        return Ok(());
    };
    if route.get("base_url").and_then(|v| v.as_str()) != Some("https://api.aiapimodels.com/v1")
        || route
            .get("experimental_bearer_token")
            .and_then(|v| v.as_str())
            != Some(key)
    {
        return Ok(());
    }
    routes.remove("aiapimodels");
    if routes.is_empty() {
        doc.remove("model_providers");
    }
    if doc.get("model_provider").and_then(|v| v.as_str()) == Some("aiapimodels") {
        doc.remove("model_provider");
    }
    if read_codex_config_text()? != before {
        return Err(AppError::Message(
            "Codex configuration changed during sign-out".into(),
        ));
    }
    crate::config::write_text_file_private(&get_codex_config_path(), &doc.to_string())
}

fn disconnect(state: &AppState, app: &AppType) -> Result<(), AppError> {
    let _guard = crate::mode::controller::lock_settled_blocking(state, app)?;
    if !state.db.provider_exists(DESKTOP_ID, app)? {
        return Ok(());
    }
    let providers = state.db.get_provider_rows(app)?.readable;
    let desktop = providers
        .get(DESKTOP_ID)
        .ok_or_else(|| AppError::Message("Cannot read desktop connection".into()))?;
    let codex_key = if *app == AppType::Codex {
        let config = &desktop.settings_config;
        crate::codex_config::extract_codex_api_key(
            config.get("auth"),
            config.get("config").and_then(|v| v.as_str()),
        )
    } else {
        None
    };
    crate::services::provider::official_account_cards::release_provider_references(
        state,
        app,
        providers,
        &[DESKTOP_ID.to_owned()],
    )?;
    if let Some(key) = codex_key {
        clear_codex_route(&key)?;
    }
    state.db.delete_provider(app, DESKTOP_ID)
}

#[tauri::command]
pub async fn aiapimodels_logout(state: tauri::State<'_, AppState>) -> Result<Vec<String>, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut failed = Vec::new();
        for (app, name) in [(AppType::Claude, "Claude Code"), (AppType::Codex, "Codex")] {
            if disconnect(&state, &app).is_err() {
                failed.push(name.to_owned());
            }
        }
        failed
    })
    .await
    .map_err(|_| "logout".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{database::Database, provider::Provider, services::provider::ProviderService};
    use serde_json::json;
    use std::sync::Arc;

    #[test]
    #[serial_test::serial]
    fn aiapimodels_logout_preserves_unrelated_codex_routes() {
        let _home = crate::test_support::TestHome::new();
        let path = crate::codex_config::get_codex_config_path();
        let other =
            "model_provider = \"another\"\n[model_providers.another]\nname = \"Unrelated\"\n";
        let named = "[model_providers.aiapimodels]\nbase_url = \"https://api.aiapimodels.com/v1\"\nexperimental_bearer_token = \"test-switch-key\"\n";
        let original = format!("{other}{named}");
        crate::config::write_text_file_private(&path, &original).unwrap();
        clear_codex_route("different-key").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), original);
        clear_codex_route("test-switch-key").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), other);
    }

    #[test]
    #[serial_test::serial]
    fn aiapimodels_logout_clears_live_keys_and_preserves_other_cards() {
        let _home = crate::test_support::TestHome::new();
        let state = AppState::new(Arc::new(Database::memory().unwrap()));
        state.db.init_default_official_providers().unwrap();
        for (app, config, path) in [
            (
                AppType::Claude,
                json!({"env":{"ANTHROPIC_AUTH_TOKEN":"test-switch-key","ANTHROPIC_BASE_URL":"https://api.aiapimodels.com"}}),
                crate::config::get_claude_settings_path(),
            ),
            (
                AppType::Codex,
                json!({"auth":{"OPENAI_API_KEY":"test-switch-key"},"config":"model_provider = \"aiapimodels\"\n[model_providers.aiapimodels]\nname = \"AIAPIModels\"\nbase_url = \"https://api.aiapimodels.com/v1\"\nwire_api = \"responses\"\nrequires_openai_auth = true\n"}),
                crate::codex_config::get_codex_config_path(),
            ),
        ] {
            let mut row = Provider::with_id(DESKTOP_ID.into(), "AIAPIModels".into(), config, None);
            row.category = Some("aggregator".into());
            state.db.save_provider(&app, &row).unwrap();
            row.id = "other".into();
            row.name = "Existing provider".into();
            state.db.save_provider(&app, &row).unwrap();
            // Protected even if the user selects a different provider.
            assert!(ProviderService::delete(&state, app.clone(), DESKTOP_ID).is_err());
            ProviderService::switch(&state, app.clone(), DESKTOP_ID).unwrap();
            assert!(std::fs::read_to_string(&path)
                .unwrap()
                .contains("api.aiapimodels.com"));
            assert!(ProviderService::delete(&state, app.clone(), DESKTOP_ID).is_err());
            disconnect(&state, &app).unwrap();
            disconnect(&state, &app).unwrap();
            assert!(!state.db.provider_exists(DESKTOP_ID, &app).unwrap());
            assert!(state.db.provider_exists("other", &app).unwrap());
            let live = std::fs::read_to_string(path).unwrap_or_default();
            assert!(
                !live.contains("test-switch-key") && !live.contains("api.aiapimodels.com"),
                "residual login in {app:?}"
            );
            if app == AppType::Codex {
                let auth = std::fs::read_to_string(crate::codex_config::get_codex_auth_path())
                    .unwrap_or_default();
                assert!(!auth.contains("test-switch-key"));
            }
            assert!(!crate::mode::current::is_referenced(&state.db, &app, DESKTOP_ID).unwrap());
        }
    }
}
