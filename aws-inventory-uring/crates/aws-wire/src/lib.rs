#![forbid(unsafe_code)]

pub mod cbor;
pub mod client;
pub mod creds;
pub mod endpoints;
pub mod error;
pub mod http1;
pub mod http2;
pub mod json;
pub mod pool;
pub mod sigv4;
#[cfg(all(feature = "simd", any(target_arch = "x86_64", target_arch = "aarch64")))]
mod simd;
pub mod xml;
