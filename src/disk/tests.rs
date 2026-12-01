use super::*;
use crate::serve::{RequestParts, serve_bundle};
use axum::body::{Body, to_bytes};
use axum::extract::Request;
use axum::http::{Method, StatusCode, header};
use axum::response::Response;

/// A throwaway folder under the system temp dir. It is the folder the current
/// test thread reads, and it is removed on drop.
struct TempDist {
    root: PathBuf,
}

impl TempDist {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("axum-spa-dir-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("nested")).expect("create test folder");
        std::fs::write(root.join(INDEX), "<html>app</html>").expect("write index");
        std::fs::write(root.join("app.js"), "console.log(1);").expect("write js");
        std::fs::write(root.join("app.js.gz"), "gzipped-bytes").expect("write gz");
        std::fs::write(root.join("nested").join(INDEX), "<html>nested</html>")
            .expect("write nested index");
        TEST_ROOT.with(|slot| *slot.borrow_mut() = Some(root.clone()));
        Self { root }
    }
}

impl Drop for TempDist {
    fn drop(&mut self) {
        TEST_ROOT.with(|slot| *slot.borrow_mut() = None);
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

const INDEX: &str = "index.html";

fn request(method: Method, path: &str, headers: &[(header::HeaderName, &str)]) -> Request {
    let mut builder = axum::http::Request::builder().method(method).uri(path);
    for (name, value) in headers {
        builder = builder.header(name.clone(), *value);
    }
    builder.body(Body::empty()).expect("test request builds")
}

/// Serve from the folder bundle (the value is ignored: the folder is the root).
async fn serve(req: Request) -> Response {
    serve_bundle(&(), RequestParts::from(&req)).await
}

async fn body_text(res: Response) -> String {
    let bytes = to_bytes(res.into_body(), usize::MAX)
        .await
        .expect("body reads");
    String::from_utf8(bytes.to_vec()).expect("utf-8 body")
}

#[tokio::test]
async fn root_and_trailing_slash_serve_index() {
    let _dist = TempDist::new("root");
    let res = serve(request(Method::GET, "/", &[])).await;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(res.headers()[header::CONTENT_TYPE], "text/html");
    assert_eq!(body_text(res).await, "<html>app</html>");

    let res = serve(request(Method::GET, "/nested/", &[])).await;
    assert_eq!(body_text(res).await, "<html>nested</html>");
}

#[tokio::test]
async fn exact_file_is_served_with_its_type() {
    let _dist = TempDist::new("file");
    let res = serve(request(Method::GET, "/app.js", &[])).await;
    assert_eq!(res.status(), StatusCode::OK);
    assert!(
        res.headers()[header::CONTENT_TYPE]
            .to_str()
            .expect("ascii")
            .starts_with("text/javascript")
    );
    assert!(res.headers().get(header::ETAG).is_some());
    assert_eq!(body_text(res).await, "console.log(1);");
}

#[tokio::test]
async fn unknown_path_falls_back_to_index_with_200() {
    let _dist = TempDist::new("fallback");
    let res = serve(request(Method::GET, "/room/abc", &[])).await;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(body_text(res).await, "<html>app</html>");
}

#[tokio::test]
async fn missing_index_is_404() {
    let dist = TempDist::new("noindex");
    std::fs::remove_file(dist.root.join(INDEX)).expect("remove index");
    let res = serve(request(Method::GET, "/room/abc", &[])).await;
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn gzip_sibling_is_served_to_a_gzip_client() {
    let _dist = TempDist::new("gzip");
    let plain = serve(request(
        Method::GET,
        "/app.js",
        &[(header::ACCEPT_ENCODING, "br")],
    ))
    .await;
    assert!(plain.headers().get(header::CONTENT_ENCODING).is_none());

    let gz = serve(request(
        Method::GET,
        "/app.js",
        &[(header::ACCEPT_ENCODING, "gzip, br")],
    ))
    .await;
    assert_eq!(gz.headers()[header::CONTENT_ENCODING], "gzip");
    assert_eq!(body_text(gz).await, "gzipped-bytes");
}

#[tokio::test]
async fn matching_etag_gets_304() {
    let _dist = TempDist::new("etag");
    let first = serve(request(Method::GET, "/app.js", &[])).await;
    let etag = first.headers()[header::ETAG]
        .to_str()
        .expect("ascii")
        .to_owned();
    let res = serve(request(
        Method::GET,
        "/app.js",
        &[(header::IF_NONE_MATCH, &etag)],
    ))
    .await;
    assert_eq!(res.status(), StatusCode::NOT_MODIFIED);
}

#[tokio::test]
async fn other_methods_get_405() {
    let _dist = TempDist::new("method");
    let res = serve(request(Method::POST, "/", &[])).await;
    assert_eq!(res.status(), StatusCode::METHOD_NOT_ALLOWED);
}

#[tokio::test]
async fn paths_that_escape_the_folder_get_404() {
    let _dist = TempDist::new("escape");
    for path in ["/../secret", "/nested/../../secret", "/./app.js"] {
        let res = serve(request(Method::GET, path, &[])).await;
        assert_eq!(res.status(), StatusCode::NOT_FOUND, "path {path}");
    }
}

#[tokio::test]
async fn dist_root_defaults_to_web_dist() {
    // The override is absent here, so the environment decides; the default
    // applies only when `SPA_DIST_DIR` is unset in the test process.
    if std::env::var_os(DIST_DIR_ENV).is_none() {
        assert_eq!(dist_root(), PathBuf::from("web/dist"));
    }
}
