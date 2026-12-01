//! Minimal app for the `dir` feature: one API route plus the SPA folder.
//!
//! Run with `cargo run --no-default-features --features dir --example serve_dir`,
//! after `bun run build` in `examples/vite-app`. The folder is `SPA_DIST_DIR`
//! (default `web/dist`) and is read per request, so rebuilding the frontend
//! needs no Rust rebuild. `PORT` (default 3000) is the listening port; the
//! address is `0.0.0.0` so the example runs in a container.
//!
//! The router code is the same as in the `embed` example; only the feature
//! selects where the files come from.

use axum::{Json, Router, routing::get};
use axum_vite_spa_bundle::{SpaConfig, spa_router};

/// Marker for the web bundle. With the `dir` feature no files are embedded,
/// so this needs no `rust_embed::Embed` derive.
#[derive(Clone, Copy)]
struct Web;

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let app = Router::new()
        .route("/api/hello", get(|| async { Json("hello") }))
        // Merged last so the API route above keeps priority.
        .merge(spa_router(SpaConfig::new(
            Web,
            "WEB_DEV_URL",
            "http://127.0.0.1:5173",
            ["/api/"],
        )));

    let port = std::env::var("PORT").unwrap_or_else(|_| "3000".to_owned());
    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{port}")).await?;
    println!("listening on port {port}");
    axum::serve(listener, app).await
}
