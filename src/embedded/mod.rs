//! The embedded bundle (`embed` feature): files compiled into the binary by
//! `rust-embed`. Serving rules live in [`crate::serve`].

use crate::bundle::{Bundle, Stat};

impl<E: rust_embed::RustEmbed + Clone + Send + Sync + 'static> Bundle for E {
    async fn stat(&self, name: &str) -> Option<Stat> {
        E::get(name).map(|file| Stat {
            etag: hex(&file.metadata.sha256_hash()),
            last_modified: file.metadata.last_modified(),
        })
    }

    async fn read(&self, name: &str) -> Option<Vec<u8>> {
        E::get(name).map(|file| file.data.into_owned())
    }
}

/// Lowercase hex of a 32-byte digest: the ETag of an embedded file.
fn hex(digest: &[u8; 32]) -> String {
    use std::fmt::Write as _;
    digest
        .iter()
        .fold(String::with_capacity(64), |mut out, byte| {
            let _ = write!(out, "{byte:02x}");
            out
        })
}

#[cfg(test)]
mod tests;
