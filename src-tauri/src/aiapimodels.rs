use crate::{app_config::AppType, error::AppError, store::AppState};
mod catalog;
use crate::provider::Provider;
use crate::services::provider::{provider_exists_in_live_config, ProviderService};
static ACCOUNT_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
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
pub async fn aiapimodels_login(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<Connection, String> {
    let _guard = ACCOUNT_LOCK.try_lock().map_err(|_| "busy".to_owned())?;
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
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || configure_all(&state, &key.secret))
        .await
        .map_err(|_| "configuration".to_owned())
}

pub(crate) const DESKTOP_ID: &str = "aiapimodels-desktop";

pub(crate) fn managed(app: &AppType, row: &Provider) -> bool {
    *app != AppType::Gemini
        && row.id == catalog::id(app)
        && (row.website_url.as_deref() == Some(catalog::SITE)
            || (matches!(app, AppType::Claude | AppType::Codex) && row.name == "AIAPIModels"))
}

#[derive(serde::Serialize, Default)]
pub struct Connection {
    configured: Vec<String>,
    ready: Vec<String>,
    failed: Vec<String>,
}

fn check_ownership(state: &AppState, app: &AppType) -> Result<Option<Provider>, AppError> {
    let row = state.db.get_provider_by_id(catalog::id(app), app)?;
    if row.as_ref().is_some_and(|row| !managed(app, row)) {
        return Err(AppError::InvalidInput("Provider ID already in use".into()));
    }
    if *app == AppType::Codebuddy {
        if let Some(model) = crate::codebuddy_config::get_providers()?.get(catalog::GPT) {
            if model.get("url").and_then(|v| v.as_str()) != Some(catalog::CHAT) {
                return Err(AppError::InvalidInput(
                    "CodeBuddy model already in use".into(),
                ));
            }
        }
    }
    Ok(row)
}

fn configure(
    state: &AppState,
    app: &AppType,
    key: &str,
    installed: bool,
) -> Result<bool, AppError> {
    let old = check_ownership(state, app)?;
    let mut row = catalog::provider(app, key)?;
    let id = catalog::id(app);
    let additive = app.spec().additive;
    let live = additive && provider_exists_in_live_config(app, id)?;
    if old.is_none() && live {
        return Err(AppError::InvalidInput(
            "This provider is owned by another configuration".into(),
        ));
    }
    let apply = installed
        || live
        || (!additive && crate::mode::current::is_referenced(&state.db, app, id)?);
    if let Some(previous) = old {
        row.created_at = previous.created_at;
        row.sort_index = previous.sort_index;
        row.meta = previous.meta;
        row.in_failover_queue = previous.in_failover_queue;
        ProviderService::update(state, app.clone(), Some(id), row)?;
        if additive && apply && !provider_exists_in_live_config(app, id)? {
            if matches!(app, AppType::Qoder | AppType::Kimi | AppType::Copilot) {
                ProviderService::add_to_live_config(state, app.clone(), id)?;
            } else {
                ProviderService::switch(state, app.clone(), id)?;
            }
        }
    } else if additive {
        ProviderService::add(state, app.clone(), row, apply)?;
    } else {
        ProviderService::add_without_switching(state, app.clone(), row)?;
    }
    if !additive && apply {
        ProviderService::switch(state, app.clone(), id)?;
    }
    Ok(apply)
}

fn configure_all(state: &AppState, key: &str) -> Connection {
    let mut result = Connection::default();
    for app in catalog::supported() {
        let destination = match configure(state, &app, key, catalog::installed(state, &app)) {
            Ok(true) => &mut result.configured,
            Ok(false) => &mut result.ready,
            Err(_) => &mut result.failed,
        };
        destination.push(app.display_name().to_owned());
    }
    result
}

#[tauri::command]
pub async fn aiapimodels_status(state: tauri::State<'_, AppState>) -> Result<Vec<String>, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        catalog::supported()
            .filter(|app| {
                state
                    .db
                    .get_provider_by_id(catalog::id(app), app)
                    .ok()
                    .flatten()
                    .is_some_and(|row| managed(app, &row))
            })
            .map(|app| app.as_str().to_owned())
            .collect()
    })
    .await
    .map_err(|_| "status".to_string())
}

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
    let id = catalog::id(app);
    if !state.db.provider_exists(id, app)? {
        return Ok(());
    }
    if !state
        .db
        .get_provider_by_id(id, app)?
        .as_ref()
        .is_some_and(|row| managed(app, row))
    {
        return Ok(());
    }
    if app.spec().additive {
        check_ownership(state, app)?;
        return ProviderService::delete_for_signout(state, app.clone(), id).map(|_| ());
    }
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
    let _guard = ACCOUNT_LOCK.try_lock().map_err(|_| "busy".to_owned())?;
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut failed = Vec::new();
        for app in catalog::supported() {
            if disconnect(&state, &app).is_err() {
                failed.push(app.display_name().to_owned());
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
    fn aiapimodels_old_threads_follow_both_routes() {
        let home = crate::test_support::TestHome::new();
        let state = AppState::new(Arc::new(Database::memory().unwrap()));
        state.db.init_default_official_providers().unwrap();
        configure(&state, &AppType::Codex, "test-switch-key", true).unwrap();
        let read = || {
            crate::codex_config::read_codex_config_text()
                .unwrap()
                .parse::<toml_edit::DocumentMut>()
                .unwrap()
        };
        assert_eq!(read()["model_provider"].as_str(), Some("aiapimodels"));
        let mut settings = crate::settings::get_settings();
        settings.unify_codex_session_history = true;
        settings.unify_codex_migrate_existing = Some(true);
        crate::settings::update_settings(settings).unwrap();
        crate::services::provider::reapply_current_codex_official_live(&state).unwrap();
        let check = || {
            let doc = read();
            assert_eq!(doc["model_provider"].as_str(), Some("custom"));
            assert_eq!(
                doc["model_providers"]["custom"]["base_url"].as_str(),
                Some("https://api.aiapimodels.com/v1")
            );
        };
        check();
        let dir = home.path().join(".codex");
        std::fs::create_dir_all(dir.join("sessions")).unwrap();
        let db = rusqlite::Connection::open(dir.join("state_5.sqlite")).unwrap();
        db.execute_batch("create table threads(id text primary key,model_provider text)")
            .unwrap();
        for id in ["openai", "aiapimodels", "other"] {
            db.execute("insert into threads values (?1,?1)", [id])
                .unwrap();
            let line = json!({"type":"session_meta","payload":{"id":id,"model_provider":id}});
            std::fs::write(
                dir.join(format!("sessions/rollout-{id}.jsonl")),
                format!("{line}\nkeep\n"),
            )
            .unwrap();
        }
        crate::codex_history_migration::maybe_migrate_codex_official_history_to_unified_bucket()
            .unwrap();
        for id in ["openai", "aiapimodels", "other"] {
            let expected = if id == "other" { id } else { "custom" };
            assert_eq!(
                db.query_row(
                    "select model_provider from threads where id=?1",
                    [id],
                    |r| r.get::<_, String>(0)
                )
                .unwrap(),
                expected
            );
            let text =
                std::fs::read_to_string(dir.join(format!("sessions/rollout-{id}.jsonl"))).unwrap();
            assert!(text.ends_with("\nkeep\n"));
            assert_eq!(
                serde_json::from_str::<serde_json::Value>(text.lines().next().unwrap()).unwrap()
                    ["payload"]["model_provider"],
                expected
            );
        }
        ProviderService::switch(&state, AppType::Codex, "codex-official").unwrap();
        let doc = read();
        assert_eq!(doc["model_provider"].as_str(), Some("custom"));
        assert!(!doc["model_providers"]["custom"]
            .to_string()
            .contains("test-switch-key"));
        ProviderService::switch(&state, AppType::Codex, DESKTOP_ID).unwrap();
        check();
        disconnect(&state, &AppType::Codex).unwrap();
        assert!(!read().to_string().contains("test-switch-key"));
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
    #[test]
    #[serial_test::serial]
    fn aiapimodels_round_trip_every_adapter() {
        let home = crate::test_support::TempUserHome::new();
        let _vars = crate::test_support::EnvVars::new()
            .remove("MINIMAX_DATA_DIR")
            .remove("MAVIS_DATA_DIR")
            .remove("PI_CODING_AGENT_DIR")
            .remove("PI_CONFIG_DIR")
            .remove("CODEBUDDY_CONFIG_DIR")
            .remove("KIMI_CODE_HOME")
            .remove("COPILOT_HOME")
            .remove("COPILOT_PROVIDERS_CONFIG")
            .remove("QODER_CONFIG_DIR")
            .remove("QODERCN_CONFIG_DIR")
            .remove("HERMES_HOME")
            .remove("OPENCLAW_CONFIG_PATH")
            .remove("OPENCLAW_STATE_DIR")
            .remove("OPENCODE_CONFIG_DIR")
            .remove("OPENCODE_CONFIG")
            .remove("DSH_HOME")
            .remove("CODEX_HOME")
            .remove("XDG_CONFIG_HOME")
            .remove("XDG_DATA_HOME");
        crate::settings::reload_settings().unwrap();
        assert_eq!(crate::config::get_home_dir(), home.path());
        let state = AppState::new(Arc::new(Database::memory().unwrap()));
        state.db.init_default_official_providers().unwrap();
        assert_eq!(catalog::supported().count(), 18);
        let mut errors = Vec::new();
        for app in catalog::supported() {
            let trial = || -> Result<(), AppError> {
                let id = catalog::id(&app);
                configure(&state, &app, "test-switch-a", false)?;
                configure(&state, &app, "test-switch-b", true)?;
                configure(&state, &app, "test-switch-c", true)?;
                let cards = ProviderService::list(&state, app.clone())?;
                let Some(row) = cards.get(id) else {
                    return Err(AppError::Config("missing managed card".into()));
                };
                if !managed(&app, row) || !row.settings_config.to_string().contains("test-switch-c")
                {
                    return Err(AppError::Config("stale card".into()));
                }
                if app.spec().additive && !provider_exists_in_live_config(&app, id)? {
                    return Err(AppError::Config("no live provider".into()));
                }
                assert!(ProviderService::delete(&state, app.clone(), id).is_err());
                disconnect(&state, &app)?;
                disconnect(&state, &app)?;
                if state.db.provider_exists(id, &app)? || provider_exists_in_live_config(&app, id)?
                {
                    return Err(AppError::Config("residual card".into()));
                }
                configure(&state, &app, "test-fresh", true)?;
                disconnect(&state, &app)?;
                Ok(())
            };
            if let Err(e) = trial() {
                errors.push(format!("{app:?}: {e}"));
            }
        }
        assert!(errors.is_empty(), "{errors:#?}");

        let app = AppType::Codebuddy;
        let mut other = catalog::provider(&app, "test-unrelated").unwrap();
        other.website_url = Some("https://example.org".into());
        state.db.save_provider(&app, &other).unwrap();
        assert!(configure(&state, &app, "test-switch", true).is_err());
        disconnect(&state, &app).unwrap();
        let saved = state
            .db
            .get_provider_by_id(&other.id, &app)
            .unwrap()
            .unwrap();
        assert_eq!(saved.website_url, other.website_url);
        assert!(catalog::provider(&AppType::Gemini, "test").is_err());
    }
}
