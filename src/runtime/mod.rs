//! Runtime adapters (`serve` for native HTTP, `workers` for Cloudflare Workers).

#[cfg(feature = "serve")]
pub mod serve;

#[cfg(feature = "workers")]
pub mod workers;
