pub mod config;
pub mod models;
pub mod system;

use askama::Template;
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
};
use clap::Parser;
use rust_embed::RustEmbed;
use std::{path::PathBuf, sync::Arc, time::Duration};
use tokio::sync::{Mutex, watch};
use tower_http::set_header::SetResponseHeaderLayer;

#[derive(RustEmbed)]
#[folder = "assets/"]
struct Assets;

use crate::models::{InfoDto, ResponseDto, SetupDto, Theme, UptimeDto, UsageDto};
use crate::system::{Snapshot, SystemMonitor};

struct AppState {
    metrics: watch::Receiver<Snapshot>,
    config: Mutex<Option<SetupDto>>,
    path: PathBuf,
    token: Option<String>,
    active_port: u16,
    port_overridden: bool,
}

#[derive(Parser, Debug)]
#[command(author, version, about = "Ward dashboard")]
struct Args {
    /// Port to run the server on (1024-65535)
    #[arg(short, long, value_parser = port_in_range)]
    port: Option<u16>,
}

fn port_in_range(s: &str) -> Result<u16, String> {
    models::validate_port(s.parse().map_err(|_| format!("Invalid port: {s}"))?)
}

#[tokio::main]
async fn main() -> Result<(), String> {
    tracing_subscriber::fmt::init();
    let args = Args::parse();
    let path = PathBuf::from("setup.ini");
    let config = if let Some(dto) = config::environment()? {
        if let Err(e) = config::write(&path, &dto) {
            tracing::warn!("Using environment settings without persisting setup.ini: {e}");
        }
        Some(dto)
    } else {
        config::read(&path).map_err(|e| format!("Cannot load setup.ini: {e}"))?
    };
    let port = args
        .port
        .or_else(|| config.as_ref().map(|c| c.port))
        .unwrap_or(4000);
    let addr = format!("0.0.0.0:{port}");
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .map_err(|e| format!("Cannot listen on {addr}: {e}"))?;
    let token = if config.is_none() {
        let mut bytes = [0u8; 16];
        getrandom::getrandom(&mut bytes).map_err(|e| e.to_string())?;
        let code = format!("{:032x}", u128::from_be_bytes(bytes));
        eprintln!("One-time Ward setup code: {code}");
        Some(code)
    } else {
        None
    };
    let app = router(Arc::new(AppState {
        metrics: SystemMonitor::start(),
        config: Mutex::new(config),
        path,
        token,
        active_port: port,
        port_overridden: args.port.is_some(),
    }));
    tracing::info!("Listening on {addr}");
    axum::serve(listener, app).await.map_err(|e| e.to_string())
}

fn router(app_state: Arc<AppState>) -> Router {
    Router::new()
        .route("/", get(index_handler))
        .route("/api/info", get(info_handler))
        .route("/api/usage", get(usage_handler))
        .route("/api/uptime", get(uptime_handler))
        .route("/api/setup", post(setup_handler))
        .route("/css/{*file}", get(static_handler))
        .route("/js/{*file}", get(static_handler))
        .route("/img/{*file}", get(static_handler))
        .route("/fonts/{*file}", get(static_handler))
        .layer(DefaultBodyLimit::max(16 * 1024))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_FRAME_OPTIONS,
            HeaderValue::from_static("DENY"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            header::CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        ))
        .with_state(app_state)
}

#[derive(Template)]
#[template(path = "index.html")]
struct IndexTemplate {
    theme: Theme,
    enable_fog: bool,
    background_color: String,
    server_name: String,
    version: String,
    info: InfoDto,
    uptime: UptimeDto,
}

#[derive(Template)]
#[template(path = "setup.html")]
struct SetupTemplate {
    port: String,
    port_overridden: bool,
}

async fn static_handler(headers: HeaderMap, uri: axum::http::Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let Some(content) = Assets::get(path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let etag = format!(
        "\"{}\"",
        content
            .metadata
            .sha256_hash()
            .map(|b| format!("{b:02x}"))
            .concat()
    );
    let cache = [
        (header::ETAG, etag.as_str()),
        (header::CACHE_CONTROL, "no-cache"),
    ];
    if headers
        .get_all(header::IF_NONE_MATCH)
        .iter()
        .filter_map(|h| h.to_str().ok())
        .flat_map(|value| value.split(','))
        .map(str::trim)
        .any(|v| v == "*" || v.trim_start_matches("W/") == etag)
    {
        return (StatusCode::NOT_MODIFIED, cache).into_response();
    }
    let mime = mime_guess::from_path(path).first_or_octet_stream();
    (cache, [(header::CONTENT_TYPE, mime.as_ref())], content.data).into_response()
}

fn render(template: impl Template) -> Response {
    match template.render() {
        Ok(body) => Html(body).into_response(),
        Err(e) => {
            tracing::error!("Template error: {e}");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

async fn index_handler(State(state): State<Arc<AppState>>) -> Response {
    let Some(config) = state.config.lock().await.clone() else {
        return render(SetupTemplate {
            port: state.active_port.to_string(),
            port_overridden: state.port_overridden,
        });
    };
    let metrics = state.metrics.borrow();
    let page = IndexTemplate {
        theme: config.theme,
        enable_fog: config.enable_fog,
        background_color: config.background_color,
        server_name: config.server_name,
        version: env!("CARGO_PKG_VERSION").to_string(),
        info: metrics.info.clone(),
        uptime: metrics.uptime.clone(),
    };
    drop(metrics);
    render(page)
}

impl AppState {
    fn metric<T>(&self, select: impl FnOnce(&Snapshot) -> T) -> Result<Json<T>, StatusCode> {
        let snapshot = self.metrics.borrow();
        if snapshot.sampled.elapsed() > Duration::from_secs(5) {
            return Err(StatusCode::SERVICE_UNAVAILABLE);
        }
        Ok(Json(select(&snapshot)))
    }
}

async fn info_handler(State(state): State<Arc<AppState>>) -> Result<Json<InfoDto>, StatusCode> {
    state.metric(|m| m.info.clone())
}

async fn usage_handler(State(state): State<Arc<AppState>>) -> Result<Json<UsageDto>, StatusCode> {
    state.metric(|m| m.usage.clone())
}

async fn uptime_handler(State(state): State<Arc<AppState>>) -> Result<Json<UptimeDto>, StatusCode> {
    state.metric(|m| m.uptime.clone())
}

fn reply(status: StatusCode, message: impl Into<String>) -> Response {
    (
        status,
        Json(ResponseDto {
            message: message.into(),
        }),
    )
        .into_response()
}

async fn setup_handler(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(mut payload): Json<SetupDto>,
) -> Response {
    let supplied = headers
        .get("x-ward-setup-code")
        .and_then(|v| v.to_str().ok());
    if supplied.is_none() || supplied != state.token.as_deref() {
        return reply(
            StatusCode::FORBIDDEN,
            "Check the setup code in the Ward terminal.",
        );
    }
    if let Err(message) = payload.normalize_and_validate() {
        return reply(StatusCode::BAD_REQUEST, message);
    }
    if state.port_overridden && payload.port != state.active_port {
        return reply(StatusCode::BAD_REQUEST, "Port is set by the command line.");
    }
    // Keep the check, durable write and state transition together even if the client disconnects.
    tokio::task::spawn_blocking(move || {
        let mut config = state.config.blocking_lock();
        if config.is_some() {
            return reply(StatusCode::CONFLICT, "Application already configured");
        }
        if let Err(e) = config::write(&state.path, &payload) {
            tracing::error!("Cannot save setup.ini: {e}");
            return reply(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not save setup.ini. Check server logs.",
            );
        }
        *config = Some(payload);
        reply(StatusCode::OK, "Settings saved")
    })
    .await
    .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

#[cfg(test)]
mod tests;
