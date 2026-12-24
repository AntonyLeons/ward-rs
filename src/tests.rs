use super::*;
use axum::{
    body::Body,
    body::to_bytes,
    http::{Request, StatusCode},
};
use tower::ServiceExt;

fn test_state() -> (Arc<AppState>, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let state = Arc::new(AppState {
        metrics: SystemMonitor::start(),
        path: dir.path().join("setup.ini"),
        config: Mutex::new(None),
        token: Some("test".into()),
        active_port: 4000,
        port_overridden: false,
    });
    (state, dir)
}

fn test_app() -> (Router, tempfile::TempDir) {
    let (state, dir) = test_state();
    (router(state), dir)
}

#[tokio::test]
async fn test_index_unconfigured() {
    let (app, _dir) = test_app();

    let request = Request::builder().uri("/").body(Body::empty()).unwrap();
    let response = app.oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn test_api_info() {
    let (app, _dir) = test_app();

    let request = Request::builder()
        .uri("/api/info")
        .body(Body::empty())
        .unwrap();
    let response = app.oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn test_api_usage() {
    let (app, _dir) = test_app();

    let request = Request::builder()
        .uri("/api/usage")
        .body(Body::empty())
        .unwrap();
    let response = app.oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn test_api_uptime() {
    let (app, _dir) = test_app();

    let request = Request::builder()
        .uri("/api/uptime")
        .body(Body::empty())
        .unwrap();
    let response = app.oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn test_api_setup() {
    let (app, _dir) = test_app();

    let setup_json = r#"{
            "serverName": "TestServer",
            "theme": "dark",
            "port": 4000,
            "enableFog": true,
            "backgroundColor": "default"
        }"#;

    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/setup")
                .header("content-type", "application/json")
                .header("x-ward-setup-code", "test")
                .body(Body::from(setup_json))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn test_api_setup_validation_error() {
    let (app, _dir) = test_app();

    let setup_json = r#"{
            "serverName": "",
            "theme": "dark",
            "port": 4000,
            "enableFog": true,
            "backgroundColor": "default"
        }"#;

    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/setup")
                .header("content-type", "application/json")
                .header("x-ward-setup-code", "test")
                .body(Body::from(setup_json))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);

    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let dto: ResponseDto = serde_json::from_slice(&body).unwrap();
    assert!(dto.message.contains("serverName"));
}

#[tokio::test]
async fn test_api_setup_body_limit() {
    let (app, _dir) = test_app();

    let big_name = "a".repeat(20 * 1024);
    let setup_json = format!(
        r#"{{
            "serverName": "{big_name}",
            "theme": "dark",
            "port": 4000,
            "enableFog": true,
            "backgroundColor": "default"
        }}"#
    );

    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/setup")
                .header("content-type", "application/json")
                .header("x-ward-setup-code", "test")
                .body(Body::from(setup_json))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
}

fn setup_request(code: &str, name: &str) -> Request<Body> {
    let body = serde_json::json!({"serverName":name,"theme":"dark","port":4200,"enableFog":false,"backgroundColor":"default"});
    Request::post("/api/setup")
        .header("content-type", "application/json")
        .header("x-ward-setup-code", code)
        .body(Body::from(body.to_string()))
        .unwrap()
}

#[tokio::test]
async fn setup_is_authorized_once() {
    let (app, dir) = test_app();
    let path = dir.path().join("setup.ini");
    let denied = app
        .clone()
        .oneshot(setup_request("wrong", "Ward"))
        .await
        .unwrap();
    assert_eq!(denied.status(), StatusCode::FORBIDDEN);
    assert!(!path.exists());
    let (a, b) = tokio::join!(
        app.clone().oneshot(setup_request("test", "First")),
        app.clone().oneshot(setup_request("test", "Second"))
    );
    let results = [a.unwrap().status(), b.unwrap().status()];
    assert!(results.contains(&StatusCode::OK) && results.contains(&StatusCode::CONFLICT));
    let saved = config::read(&path).unwrap().unwrap();
    assert_eq!(
        saved.server_name,
        if results[0].is_success() {
            "First"
        } else {
            "Second"
        }
    );
    let response = app
        .oneshot(Request::get("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    assert!(
        std::str::from_utf8(&body)
            .unwrap()
            .contains(&saved.server_name)
    );
}

#[tokio::test]
async fn assets_revalidate() {
    let (app, _dir) = test_app();
    let req = || Request::get("/js/index.js");
    let first = app
        .clone()
        .oneshot(req().body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(first.status(), StatusCode::OK);
    assert_eq!(first.headers()[header::CACHE_CONTROL], "no-cache");
    let second = app
        .oneshot(
            req()
                .header(header::IF_NONE_MATCH, &first.headers()[header::ETAG])
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(second.status(), StatusCode::NOT_MODIFIED);
}

#[test]
fn cli_port_bounds() {
    for input in ["0", "80", "65536", "bad"] {
        assert!(port_in_range(input).is_err());
    }
    for input in ["1024", "65535"] {
        assert!(port_in_range(input).is_ok());
    }
}

#[tokio::test]
async fn old_snapshots_are_unavailable() {
    let (mut state, _dir) = test_state();
    let mut old = state.metrics.borrow().clone();
    old.sampled -= Duration::from_secs(6);
    Arc::get_mut(&mut state).unwrap().metrics = watch::channel(old).1;
    let app = router(state);
    for endpoint in ["/api/usage", "/api/uptime", "/api/info"] {
        let response = app
            .clone()
            .oneshot(Request::get(endpoint).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    }
}

#[tokio::test]
async fn failed_save_allows_retry() {
    let (app, dir) = test_app();
    let path = dir.path().join("setup.ini");
    std::fs::create_dir(&path).unwrap();
    let result = app
        .clone()
        .oneshot(setup_request("test", "Ward"))
        .await
        .unwrap();
    assert_eq!(result.status(), StatusCode::INTERNAL_SERVER_ERROR);
    std::fs::remove_dir(&path).unwrap();
    let result = app.oneshot(setup_request("test", "Ward")).await.unwrap();
    assert_eq!(result.status(), StatusCode::OK);
}

#[tokio::test]
async fn api_respects_cli_port() {
    let (mut state, _dir) = test_state();
    Arc::get_mut(&mut state).unwrap().port_overridden = true;
    let response = router(state)
        .oneshot(setup_request("test", "Ward"))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}
