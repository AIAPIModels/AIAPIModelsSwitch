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
