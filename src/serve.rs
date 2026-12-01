//! The serving rules shared by every [`Bundle`]: exact files, the `index.html`
//! fallback, `dir/` mapping, `<path>.gz` negotiation, ETag and `304`.

#![cfg_attr(debug_assertions, allow(dead_code))]

use std::time::{Duration, UNIX_EPOCH};

use axum::body::Body;
use axum::extract::Request;
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};

use crate::bundle::Bundle;
use crate::headers::{accepts_gzip, if_none_match, insert_header};

/// Name of the bundle's entry document, served for `/` and for unknown paths.
pub(crate) const INDEX: &str = "index.html";

/// The request fields the serving rules read, copied out of the request so no
/// borrow of it lives across an `.await` (axum's `Body` is not `Sync`).
pub(crate) struct RequestParts {
    method: Method,
    path: String,
    gzip: bool,
    if_none_match: Option<String>,
}

impl From<&Request> for RequestParts {
    fn from(req: &Request) -> Self {
        Self {
            method: req.method().clone(),
            path: req.uri().path().to_owned(),
            gzip: accepts_gzip(req),
            if_none_match: if_none_match(req).map(str::to_owned),
        }
    }
}

/// Serve a GET or HEAD request from `bundle`.
///
/// An exact file is served with its content type, its ETag, and
/// `Last-Modified` when known; a matching `If-None-Match` gets `304`. The
/// root and a trailing-slash path map to `index.html`. Any other unknown path
/// gets `index.html` with `200` (SPA fallback), and a missing `index.html`
/// gets `404`. A path with a `.` or `..` segment gets `404`. When the request
/// accepts `gzip` and the bundle has a `<name>.gz` sibling, the sibling is
/// served with `Content-Encoding: gzip`. Other methods get `405`.
pub(crate) async fn serve_bundle<B: Bundle>(bundle: &B, req: RequestParts) -> Response {
    if !matches!(req.method, Method::GET | Method::HEAD) {
        let mut res = Response::new(Body::from("Method not allowed"));
        *res.status_mut() = StatusCode::METHOD_NOT_ALLOWED;
        res.headers_mut()
            .insert(header::CONTENT_TYPE, HeaderValue::from_static("text/plain"));
        return res;
    }

    let path = req.path.as_str();
    let Some(name) = relative_name(path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let wanted = if name.is_empty() {
        INDEX.to_owned()
    } else if path.ends_with('/') {
        format!("{name}/{INDEX}")
    } else {
        name
    };

    let (name, stat, is_fallback) = match bundle.stat(&wanted).await {
        Some(stat) => (wanted, stat, false),
        None => match bundle.stat(INDEX).await {
            Some(stat) => (INDEX.to_owned(), stat, true),
            None => return StatusCode::NOT_FOUND.into_response(),
        },
    };

    let gz_name = format!("{name}.gz");
    let gzip = if req.gzip {
        bundle.stat(&gz_name).await.map(|stat| (gz_name, stat))
    } else {
        None
    };
    let (served, stat, is_gzip) = match gzip {
        Some((gz_name, stat)) => (gz_name, stat, true),
        None => (name.clone(), stat, false),
    };

    if !is_fallback && req.if_none_match.as_deref() == Some(stat.etag.as_str()) {
        let mut res = Response::new(Body::empty());
        *res.status_mut() = StatusCode::NOT_MODIFIED;
        return res;
    }

    let Some(data) = bundle.read(&served).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let mut res = Response::new(Body::from(data));
    *res.status_mut() = StatusCode::OK;
    let headers = res.headers_mut();
    let content_type = mime_guess::from_path(&name)
        .first_or_octet_stream()
        .to_string();
    insert_header(headers, header::CONTENT_TYPE, &content_type);
    insert_header(headers, header::ETAG, &stat.etag);
    if is_gzip {
        insert_header(headers, header::CONTENT_ENCODING, "gzip");
    }
    if let Some(modified) = stat.last_modified {
        let when = UNIX_EPOCH + Duration::from_secs(modified);
        insert_header(
            headers,
            header::LAST_MODIFIED,
            &httpdate::fmt_http_date(when),
        );
    }
    res
}

/// The bundle name for a request path: its non-empty segments joined by `/`,
/// or `None` when a segment is `.` or `..` (a name that could leave the bundle).
fn relative_name(path: &str) -> Option<String> {
    let mut segments = Vec::new();
    for segment in path.split('/').filter(|segment| !segment.is_empty()) {
        if segment == "." || segment == ".." {
            return None;
        }
        segments.push(segment);
    }
    Some(segments.join("/"))
}

#[cfg(test)]
mod tests {
    use super::relative_name;

    #[test]
    fn relative_name_joins_normal_segments() {
        assert_eq!(relative_name("/a/b.js").as_deref(), Some("a/b.js"));
        assert_eq!(relative_name("//a").as_deref(), Some("a"));
        assert_eq!(relative_name("/").as_deref(), Some(""));
        assert_eq!(relative_name("/a/").as_deref(), Some("a"));
        assert_eq!(relative_name("/../x"), None);
        assert_eq!(relative_name("/a/./b"), None);
    }
}
