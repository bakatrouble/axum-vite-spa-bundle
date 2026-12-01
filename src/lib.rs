#![doc = include_str!("../README.md")]

#[cfg(all(feature = "embed", feature = "dir"))]
compile_error!(
    "axum-vite-spa-bundle: the `embed` and `dir` features are mutually exclusive; \
     enable exactly one (use --no-default-features --features dir for the folder path)"
);
#[cfg(not(any(feature = "embed", feature = "dir")))]
compile_error!(
    "axum-vite-spa-bundle: enable exactly one of the `embed` (default) or `dir` features"
);

mod bundle;
mod config;
#[cfg(feature = "dir")]
mod disk;
#[cfg(feature = "embed")]
mod embedded;
mod headers;
mod router;
mod serve;

pub use bundle::{Bundle, Stat};
pub use config::{SpaConfig, dev_base};
pub use router::spa_router;
