//! The languages and web areas the build carries, listed by `build.rs` from the catalog directories (`catalog/draft`, `catalog/web`). See `build.rs`.

include!(concat!(env!("OUT_DIR"), "/languages.rs"));
