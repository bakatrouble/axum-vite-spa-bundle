//! The folder bundle (`dir` feature): files read from disk at runtime.
//!
//! The folder is named by the `SPA_DIST_DIR` environment variable (default
//! `web/dist`, relative to the working directory). Files are read per request,
//! so a rebuilt frontend is served without rebuilding the Rust binary. Serving
//! rules live in [`crate::serve`].
//!
//! Only release builds serve files; debug builds proxy to the dev server, so
//! this code is unused there.
#![cfg_attr(debug_assertions, allow(dead_code))]

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::bundle::{Bundle, Stat};

/// Environment variable naming the folder to serve.
pub const DIST_DIR_ENV: &str = "SPA_DIST_DIR";
/// Folder served when [`DIST_DIR_ENV`] is unset, relative to the working directory.
const DEFAULT_DIST_DIR: &str = "web/dist";

/// Every `Clone + Send + Sync` type is a folder bundle: the folder comes from
/// the environment, so the value itself carries no data.
impl<B: Clone + Send + Sync + 'static> Bundle for B {
    async fn stat(&self, name: &str) -> Option<Stat> {
        let meta = regular_file(&root().join(name)).await?;
        Some(Stat {
            etag: etag_tag(&meta),
            last_modified: meta.modified().ok().and_then(last_modified_secs),
        })
    }

    async fn read(&self, name: &str) -> Option<Vec<u8>> {
        tokio::fs::read(root().join(name)).await.ok()
    }
}

/// The folder to serve: `$SPA_DIST_DIR`, or `web/dist` when unset.
pub fn dist_root() -> PathBuf {
    std::env::var_os(DIST_DIR_ENV).map_or_else(|| PathBuf::from(DEFAULT_DIST_DIR), PathBuf::from)
}

#[cfg(test)]
thread_local! {
    /// Test-only folder override for the current test thread, so folder tests
    /// do not change the process environment.
    pub(crate) static TEST_ROOT: std::cell::RefCell<Option<PathBuf>> =
        const { std::cell::RefCell::new(None) };
}

/// The folder read by the bundle: the test override, else [`dist_root`].
fn root() -> PathBuf {
    #[cfg(test)]
    {
        if let Some(root) = TEST_ROOT.with(|slot| slot.borrow().clone()) {
            return root;
        }
    }
    dist_root()
}

/// The metadata of `path` when it is a regular file.
async fn regular_file(path: &Path) -> Option<std::fs::Metadata> {
    tokio::fs::metadata(path)
        .await
        .ok()
        .filter(std::fs::Metadata::is_file)
}

/// Seconds since the Unix epoch of a modification time, when it is after it.
fn last_modified_secs(time: SystemTime) -> Option<u64> {
    time.duration_since(UNIX_EPOCH)
        .ok()
        .map(|since| since.as_secs())
}

/// The unquoted ETag value: the modification time (nanoseconds) and length.
fn etag_tag(meta: &std::fs::Metadata) -> String {
    let modified = meta
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |since| since.as_nanos());
    format!("{modified:x}-{:x}", meta.len())
}

#[cfg(test)]
mod tests;
