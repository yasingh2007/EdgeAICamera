use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use async_stream::stream;
use axum::{
    body::Body,
    extract::{Path as AxumPath, State, WebSocketUpgrade, ws::{Message, WebSocket}},
    http::{header, HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::get,
    Json, Router,
};
use bytes::Bytes;
use edge_core::{AlertEvent, AppConfig};
use tokio::sync::{watch, RwLock};
use tracing::info;

use crate::live::LiveFrame;
use crate::runtime::RuntimeHandle;

const BOUNDARY: &str = "edgeframe";

pub struct AppState {
    pub recent: Arc<RwLock<Vec<AlertEvent>>>,
    pub live_rx: watch::Receiver<LiveFrame>,
    pub runtime: Arc<RuntimeHandle>,
    pub admin_token: String,
}

pub fn spawn_with_addr(listen: String, state: Arc<AppState>) {
    tokio::spawn(async move {
        let app = router(state);
        let listener = match tokio::net::TcpListener::bind(&listen).await {
            Ok(l) => l,
            Err(e) => {
                tracing::error!(addr = %listen, error = %e, "HTTP bind failed");
                return;
            }
        };
        info!(addr = %listen, "local UI: / dashboard, /live MJPEG, /zone-editor");
        if let Err(e) = axum::serve(listener, app).await {
            tracing::error!(error = %e, "HTTP server stopped");
        }
    });
}

fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/", get(dashboard))
        .route("/zone-editor", get(zone_editor))
        .route("/health", get(|| async { Json(serde_json::json!({ "status": "ok" })) }))
        .route("/metrics", get(metrics_handler))
        .route("/events", get(events_handler))
        .route("/live", get(live_mjpeg))
        .route("/live/snapshot", get(live_snapshot))
        .route("/live/ws", get(live_ws_upgrade))
        .route("/snapshots/:file", get(snapshot_file))
        .route("/api/zones", get(get_zones).post(post_zones))
        .route("/admin/reload", axum::routing::post(admin_reload))
        .with_state(state)
}

async fn dashboard() -> Html<&'static str> {
    Html(include_str!("../static/dashboard.html"))
}

async fn zone_editor() -> Html<&'static str> {
    Html(include_str!("../static/zone-editor.html"))
}

async fn metrics_handler(State(state): State<Arc<AppState>>) -> Json<serde_json::Value> {
    Json(state.runtime.metrics.to_json())
}

async fn events_handler(State(state): State<Arc<AppState>>) -> Json<Vec<AlertEvent>> {
    let events = state.recent.read().await.clone();
    Json(events)
}

async fn get_zones(State(state): State<Arc<AppState>>) -> Json<serde_json::Value> {
    let polygon = state.runtime.zones.read().await.clone();
    let cfg = state.runtime.config.read().await;
    Json(serde_json::json!({
        "intruder_polygon": polygon,
        "camera_width": cfg.camera.width,
        "camera_height": cfg.camera.height,
    }))
}

#[derive(serde::Deserialize)]
struct ZoneBody {
    intruder_polygon: Vec<[f32; 2]>,
}

async fn post_zones(
    State(state): State<Arc<AppState>>,
    Json(body): Json<ZoneBody>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    if body.intruder_polygon.len() < 3 {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "polygon needs at least 3 points" })),
        ));
    }
    {
        let mut z = state.runtime.zones.write().await;
        *z = body.intruder_polygon.clone();
    }
    {
        let mut cfg = state.runtime.config.write().await;
        cfg.zones.intruder_polygon = body.intruder_polygon.clone();
    }
    if let Err(e) =
        AppConfig::save_intruder_polygon(state.runtime.path(), &body.intruder_polygon)
    {
        return Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        ));
    }
    Ok(Json(serde_json::json!({
        "ok": true,
        "intruder_polygon": body.intruder_polygon,
    })))
}

async fn admin_reload(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    if !state.admin_token.is_empty() {
        let token = headers
            .get("x-edge-token")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        if token != state.admin_token {
            return Err((
                StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({ "error": "invalid token" })),
            ));
        }
    }
    state.runtime.reload_from_disk().await.map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
    })?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

async fn live_snapshot(State(state): State<Arc<AppState>>) -> Response {
    let frame = state.live_rx.borrow().clone();
    if frame.jpeg.is_empty() {
        return StatusCode::NO_CONTENT.into_response();
    }
    (
        [(header::CONTENT_TYPE, "image/jpeg")],
        frame.jpeg.to_vec(),
    )
        .into_response()
}

async fn live_mjpeg(State(state): State<Arc<AppState>>) -> Response {
    let mut rx = state.live_rx.clone();

    let s = stream! {
        loop {
            let frame = rx.borrow().clone();
            if !frame.jpeg.is_empty() {
                let header = format!(
                    "--{BOUNDARY}\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\n\r\n",
                    frame.jpeg.len()
                );
                yield Ok::<_, std::convert::Infallible>(Bytes::from(header));
                yield Ok(Bytes::from(frame.jpeg.to_vec()));
                yield Ok(Bytes::from("\r\n"));
            }
            if rx.changed().await.is_err() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };

    let body = Body::from_stream(s);
    Response::builder()
        .status(StatusCode::OK)
        .header(
            header::CONTENT_TYPE,
            format!("multipart/x-mixed-replace; boundary={BOUNDARY}"),
        )
        .header(header::CACHE_CONTROL, "no-cache")
        .body(body)
        .unwrap()
}

async fn live_ws_upgrade(ws: WebSocketUpgrade, State(state): State<Arc<AppState>>) -> impl IntoResponse {
    ws.on_upgrade(move |socket| live_ws(socket, state))
}

async fn live_ws(mut socket: WebSocket, state: Arc<AppState>) {
    let mut rx = state.live_rx.clone();
    loop {
        if rx.changed().await.is_err() {
            break;
        }
        let frame = rx.borrow().clone();
        let zone = state.runtime.zones.read().await.clone();
        let meta = frame.meta_json(&zone);
        let text = match serde_json::to_string(&meta) {
            Ok(t) => t,
            Err(_) => continue,
        };
        if socket.send(Message::Text(text)).await.is_err() {
            break;
        }
    }
}

async fn snapshot_file(
    State(state): State<Arc<AppState>>,
    AxumPath(file): AxumPath<String>,
) -> Result<Response, StatusCode> {
    if !safe_snapshot_name(&file) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let snapshot_dir = PathBuf::from(&state.runtime.config.read().await.alerts.snapshot_dir);
    let path = snapshot_dir.join(&file);
    let data = tokio::fs::read(&path).await.map_err(|_| StatusCode::NOT_FOUND)?;
    Ok((
        [(header::CONTENT_TYPE, "image/jpeg")],
        data,
    )
        .into_response())
}

fn safe_snapshot_name(name: &str) -> bool {
    if !name.ends_with(".jpg") && !name.ends_with(".jpeg") {
        return false;
    }
    let p = Path::new(name);
    if p.components().any(|c| matches!(c, Component::ParentDir | Component::RootDir)) {
        return false;
    }
    name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.' || c == '_')
}