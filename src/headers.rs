//! Request and response header helpers shared by the embedded and folder
//! serving paths.
#![cfg_attr(debug_assertions, allow(dead_code))]

use axum::extract::Request;
use axum::http::{HeaderValue, header};

/// Whether the request's `Accept-Encoding` lists `gzip` as one of its
/// comma-separated encodings (`q` weights are not parsed: a non-zero
/// preference for `gzip` is assumed whenever it is named at all, the common
/// case for every real browser and `curl --compressed`).
pub(crate) fn accepts_gzip(req: &Request) -> bool {
    req.headers()
        .get(header::ACCEPT_ENCODING)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.split(',').any(|encoding| encoding.trim() == "gzip"))
}

/// The `If-None-Match` value without quotes, when the header is present.
pub(crate) fn if_none_match(req: &Request) -> Option<&str> {
    req.headers()
        .get(header::IF_NONE_MATCH)
        .and_then(|value| value.to_str().ok())
        .map(|value| value.trim_matches('"'))
}

/// Set a header from a value this crate built; a value that cannot be a
/// header is skipped rather than failing the response.
pub(crate) fn insert_header(
    headers: &mut axum::http::HeaderMap,
    name: header::HeaderName,
    value: &str,
) {
    if let Ok(value) = HeaderValue::from_str(value) {
        headers.insert(name, value);
    }
}
