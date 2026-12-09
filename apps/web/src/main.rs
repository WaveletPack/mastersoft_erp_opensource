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
            // ERP Office: the embedded document editor, its file feed and the
            // save callback from the office server.
            .route(
                "/office/editor/{token}",
                dioxus::server::axum::routing::get(api::server::office::editor_page),
            )
            .route(
                "/office/files/{token}",
                dioxus::server::axum::routing::get(api::server::office::download),
            )
            .route(
                "/office/callback/{token}",
                dioxus::server::axum::routing::post(api::server::office::callback),
            )
            .serve_dioxus_application(dioxus::server::ServeConfig::new(), app::App)
            // Question papers can be large; individual handlers cap their
            // own uploads well below this ceiling.
            .layer(dioxus::server::axum::extract::DefaultBodyLimit::max(
                16 * 1024 * 1024,
            ))
            .layer(dioxus::server::axum::middleware::from_fn(security_headers));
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

/// Baseline browser hardening on every response.
///
/// The CSP still allows inline script/style because the SSR document ships
/// Dioxus' hydration bootstrap inline and `document::eval` injects snippets at
/// runtime; everything else is locked to the app origin.
#[cfg(feature = "server")]
async fn security_headers(
    request: dioxus::server::axum::extract::Request,
    next: dioxus::server::axum::middleware::Next,
) -> dioxus::server::axum::response::Response {
    use dioxus::server::axum::http::HeaderValue;
    // The ERP Office editor page is iframed by our own app and loads the
    // office server's scripts, so its policy differs from the rest.
    let embeddable = request.uri().path().starts_with("/office/editor/");
    let office_url = api::server::office::OfficeConfig::from_env()
        .map(|config| config.url)
        .unwrap_or_default();
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    let csp = if embeddable {
        format!(
            "default-src 'self'; script-src 'self' 'unsafe-inline' 'wasm-unsafe-eval' 'unsafe-eval' {office_url}; \
             style-src 'self' 'unsafe-inline' {office_url}; img-src 'self' data: {office_url}; \
             connect-src 'self' ws: wss: {office_url}; font-src 'self' data: {office_url}; \
             frame-src 'self' {office_url}; object-src 'none'; base-uri 'self'; \
             form-action 'self'; frame-ancestors 'self'"
        )
    } else {
        "default-src 'self'; script-src 'self' 'unsafe-inline' 'wasm-unsafe-eval' 'unsafe-eval'; \
         style-src 'self' 'unsafe-inline'; img-src 'self' data:; \
         connect-src 'self' ws: wss:; font-src 'self' data:; \
         object-src 'none'; base-uri 'self'; form-action 'self'; frame-ancestors 'none'"
            .to_string()
    };
    if let Ok(value) = HeaderValue::from_str(&csp) {
        headers.insert("content-security-policy", value);
    }
    headers.insert(
        "x-frame-options",
        HeaderValue::from_static(if embeddable { "SAMEORIGIN" } else { "DENY" }),
    );
    let static_values: [(&str, &'static str); 4] = [
        ("x-content-type-options", "nosniff"),
        ("referrer-policy", "same-origin"),
        (
            "permissions-policy",
            "camera=(), microphone=(), geolocation=()",
        ),
        ("cross-origin-opener-policy", "same-origin"),
    ];
    for (name, value) in static_values {
        headers.insert(name, HeaderValue::from_static(value));
    }
    response
}
