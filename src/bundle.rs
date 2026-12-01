//! The source of the files a release build serves.
//!
//! The `embed` feature implements [`Bundle`] for every [`rust_embed::RustEmbed`]
//! type, reading the files compiled into the binary. The `dir` feature
//! implements it for every `Clone + Send + Sync` type, reading the folder named
//! by the `SPA_DIST_DIR` environment variable at runtime. The router takes any
//! `Bundle` and serves it the same way in both builds.

use std::future::Future;

/// Metadata the serving rules need for one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stat {
    /// The entity tag, unquoted: the `ETag` value, and what `If-None-Match`
    /// is compared against.
    pub etag: String,
    /// Last modification, in seconds since the Unix epoch, when known.
    pub last_modified: Option<u64>,
}

/// A set of files served by a release build.
///
/// Names are `/`-separated paths relative to the bundle root, with no leading
/// slash and no `.` or `..` segments. Both methods return `None` when the file
/// is absent.
pub trait Bundle: Clone + Send + Sync + 'static {
    /// Metadata of the file `name`.
    fn stat(&self, name: &str) -> impl Future<Output = Option<Stat>> + Send;

    /// The contents of the file `name`.
    fn read(&self, name: &str) -> impl Future<Output = Option<Vec<u8>>> + Send;
}
