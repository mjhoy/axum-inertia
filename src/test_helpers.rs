use axum::Router;
use reqwest::StatusCode;
use tokio::net::TcpListener;

use crate::config::InertiaConfig;

/// Starts a test server, sends a GET request to `path` and returns the response.
pub(crate) async fn get(app: Router, path: &str, headers: &[(&str, &str)]) -> reqwest::Response {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("Could not bind ephemeral socket");
    let addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        axum::serve(listener, app).await.expect("server error");
    });

    let mut req = reqwest::Client::new().get(format!("http://{addr}{path}"));
    for (name, value) in headers {
        req = req.header(*name, *value);
    }
    req.send().await.unwrap()
}

/// Like [get] and also asserts a 200 response.
pub(crate) async fn get_ok(app: Router, path: &str, headers: &[(&str, &str)]) {
    let res = get(app, path, headers).await;
    assert_eq!(res.status(), StatusCode::OK);
}

/// Simple test config with an inertia version "123". The layout includes props JSON in a `data-page` attribute.
pub(crate) fn test_config() -> InertiaConfig {
    let layout =
        Box::new(|props| format!(r#"<html><body><div id="app" data-page='{props}'></div>"#));
    InertiaConfig::new(Some("123".to_string()), layout)
}
