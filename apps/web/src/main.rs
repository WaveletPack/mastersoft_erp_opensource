//! Web entrypoint.
//!
//! Server build: bootstraps the database and serves the SSR app with health
//! and metrics endpoints. Client build (wasm): hydrates the same app.

fn main() {
    #[cfg(feature = "server")]
    server_main();
    #[cfg(all(not(feature = "server"), feature = "web"))]
    dioxus::launch(app::App);
}

#[cfg(feature = "server")]
fn server_main() {
    use dioxus::server::DioxusRouterExt;

    dioxus::serve(|| async {
        let state = api::server::state::state()
            .await
            .map_err(|e| anyhow::anyhow!(e.to_string()))?;
        state
            .bootstrap()
            .await
            .map_err(|e| anyhow::anyhow!(e.to_string()))?;
        // Start the Postgres-backed job worker once per process.
        api::server::jobs::start();
        let router = dioxus::server::axum::Router::new()
            .route("/health", dioxus::server::axum::routing::get(health))
            .route("/metrics", dioxus::server::axum::routing::get(metrics))
            .route("/sw.js", dioxus::server::axum::routing::get(service_worker))
            .serve_dioxus_application(dioxus::server::ServeConfig::new(), app::App);
        Ok(router)
    });
}

#[cfg(feature = "server")]
async fn health() -> (dioxus::server::axum::http::StatusCode, String) {
    use dioxus::server::axum::http::StatusCode;
    let healthy = match api::server::state::state().await {
        Ok(state) => state.db.ping().await.is_ok(),
        Err(_) => false,
    };
    if healthy {
        (StatusCode::OK, "ok".to_string())
    } else {
        (StatusCode::SERVICE_UNAVAILABLE, "unavailable".to_string())
    }
}

#[cfg(feature = "server")]
async fn metrics() -> String {
    let db_up = match api::server::state::state().await {
        Ok(state) => state.db.ping().await.is_ok(),
        Err(_) => false,
    };
    format!(
        "# HELP campusrs_up Process is serving.\n# TYPE campusrs_up gauge\ncampusrs_up 1\n\
         # HELP campusrs_db_up Database reachable.\n# TYPE campusrs_db_up gauge\ncampusrs_db_up {}\n",
        u8::from(db_up)
    )
}

#[cfg(feature = "server")]
async fn service_worker() -> impl dioxus::server::axum::response::IntoResponse {
    (
        [(
            dioxus::server::axum::http::header::CONTENT_TYPE,
            "text/javascript; charset=utf-8",
        )],
        include_str!("../../../public/sw.js"),
    )
}
