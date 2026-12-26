use super::*;
use serde_json::json;

pub(super) const GPT: &str = "gpt-6.2-sol";
const SONNET: &str = "claude-sonnet-5-5";
const HOST: &str = "https://api.aiapimodels.com";
const V1: &str = "https://api.aiapimodels.com/v1";
pub(super) const CHAT: &str = "https://api.aiapimodels.com/v1/chat/completions";
pub(super) const SITE: &str = "https://www.aiapimodels.com";

// CodeBuddy uses the map key as the upstream model ID. Other tools have a
// separate provider identifier, so they can all reuse the legacy desktop ID.
pub(super) fn id(app: &AppType) -> &'static str {
    if *app == AppType::Codebuddy {
        GPT
    } else {
        DESKTOP_ID
    }
}

pub(super) fn supported() -> impl Iterator<Item = AppType> {
    AppType::all().filter(|app| *app != AppType::Gemini)
}

pub(super) fn provider(app: &AppType, key: &str) -> Result<Provider, AppError> {
    use AppType::*;
    let options = json!({"baseURL":V1,"apiKey":key});
    let models = json!([{ "id":GPT, "name":GPT }]);
    let named = json!({(GPT):{"name":GPT}});
    let config = match app {
        Claude | ClaudeDesktop => json!({"env":{
            "ANTHROPIC_AUTH_TOKEN":key, "ANTHROPIC_BASE_URL":HOST, "ANTHROPIC_MODEL":SONNET
        }}),
        Codex => json!({"auth":{"OPENAI_API_KEY":key},"config":format!(r#"model = "{GPT}"
model_provider = "aiapimodels"

[model_providers.aiapimodels]
name = "AIAPIModels"
base_url = "{V1}"
wire_api = "responses"
requires_openai_auth = true
"#)}),
        GrokBuild => json!({"config":format!(r#"[models]
default = "{DESKTOP_ID}"
[model.{DESKTOP_ID}]
name = "AIAPIModels"
model = "grok-4.7"
base_url = "{V1}"
api_key = {}
api_backend = "responses"
context_window = 128000
"#, toml_edit::Value::from(key))}),
        Agy => json!({"env":{"GEMINI_API_KEY":key,"GOOGLE_GEMINI_BASE_URL":HOST},
            "gateway":{"wireProtocol":"openai","models":["gemini-4-neon"],"defaultModel":"gemini-4-neon"}}),
        OpenCode => {
            json!({"npm":"@ai-sdk/openai-compatible","name":"AIAPIModels","options":options,"models":named})
        }
        OpenClaw => json!({"api":"openai-completions","baseUrl":V1,"apiKey":key,"models":models}),
        Hermes => {
            json!({"base_url":V1,"api_key":key,"api_mode":"chat_completions","models":[{"id":GPT}]})
        }
        Pi | Omp => {
            json!({"name":"AIAPIModels","baseUrl":V1,"apiKey":key,"api":"openai-completions","models":models})
        }
        Mcode | Dsh => {
            json!({"name":"AIAPIModels","api":"openai-completions","options":options,"models":named})
        }
        Kimi => json!({"provider":{"type":"openai","base_url":V1,"api_key":key},
            "models":{(format!("{DESKTOP_ID}/{GPT}")):{"model":GPT,"max_context_size":128000}}}),
        Copilot => {
            json!({"provider":{"type":"openai","wireApi":"completions","baseUrl":V1,"apiKey":key},"models":models})
        }
        WorkBuddy => json!({"vendor":"AIAPIModels","url":CHAT,"apiKey":key,"models":[
            {"id":GPT,"name":GPT,"supportsToolCall":true}
        ]}),
        Codebuddy => {
            json!({"name":"AIAPIModels","vendor":"AIAPIModels","url":CHAT,"apiKey":key,"supportsToolCall":true})
        }
        ZCode => {
            json!({"name":"AIAPIModels","kind":"openai-compatible","enabled":true,"source":"custom","options":options,"models":named})
        }
        Qoder => json!({"displayName":"AIAPIModels","type":"openai-compatible","protocol":"openai",
            "authType":"bearer","baseUrl":V1,"apiKey":key,"model":GPT,"models":[{"model":GPT,"displayName":GPT,"capabilities":{"tools":true}}]}),
        // The Gemini CLI requires generateContent. A Gemini model on a Chat
        // Completions endpoint does not make it a native Gemini endpoint.
        Gemini => {
            return Err(AppError::InvalidInput(
                "Gemini native API unavailable".into(),
            ))
        }
    };
    let mut row = Provider::with_id(
        id(app).into(),
        "AIAPIModels".into(),
        config,
        Some(SITE.into()),
    );
    row.category = Some("aggregator".into());
    row.created_at = Some(chrono::Utc::now().timestamp_millis());
    Ok(row)
}

// Only project keys into app directories that are present on this device.
// The other cards are ready in Switch without creating phantom installations.
pub(super) fn installed(state: &AppState, app: &AppType) -> bool {
    use AppType::*;
    let (dir, command) = match app {
        Claude | Codex => return true,
        ClaudeDesktop => {
            return crate::claude_desktop_config::get_status(&state.db, false)
                .is_ok_and(|s| s.installed)
        }
        Gemini => return false,
        GrokBuild => (crate::grok_config::get_grok_config_dir(), "grok"),
        Agy => (crate::agy_config::agy_dir(), "agy"),
        OpenCode => (crate::opencode_config::get_opencode_dir(), "opencode"),
        OpenClaw => (crate::openclaw_config::get_openclaw_dir(), "openclaw"),
        Hermes => (crate::hermes_config::get_hermes_dir(), "hermes"),
        Pi => (
            crate::pi_config::get_pi_agent_dir().unwrap_or_default(),
            "pi",
        ),
        Mcode => (crate::mcode_config::data_dir(), "mcode"),
        Kimi => (crate::kimi_config::data_dir(), "kimi"),
        Dsh => (crate::dsh_config::data_dir(), "dsh"),
        Omp => (
            crate::omp_config::get_omp_agent_dir().unwrap_or_default(),
            "omp",
        ),
        Copilot => (crate::copilot_config::copilot_dir(), "copilot"),
        WorkBuddy => {
            return crate::workbuddy_config::data_dir().is_dir()
                || crate::workbuddy_config::is_app_installed(
                    crate::workbuddy_config::current_edition(),
                )
        }
        Codebuddy => (crate::codebuddy_config::data_dir(), "codebuddy"),
        ZCode => (crate::zcode_config::get_zcode_dir(), "zcode"),
        Qoder => {
            let edition = crate::qoder_config::current_edition();
            (
                crate::qoder_config::data_dir(edition),
                crate::qoder_config::command(edition),
            )
        }
    };
    dir.is_dir()
        || (*app == Agy && crate::agy_config::desktop_dir().is_dir())
        || crate::commands::locate_cli_for_terminal(command).is_some()
}
