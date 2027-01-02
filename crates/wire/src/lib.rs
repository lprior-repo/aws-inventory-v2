#![cfg_attr(
    test,
    allow(
        warnings,
        clippy::all,
        clippy::panic_in_result_fn,
        clippy::indexing_slicing,
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::arithmetic_side_effects,
        clippy::as_conversions,
        clippy::string_slice,
        clippy::panic,
        clippy::todo,
        clippy::unimplemented,
        clippy::dbg_macro,
        reason = "tests are checked for behavior separately from production lint policy"
    )
)]

pub mod decode;
pub mod encode;
pub mod error;
mod invoke;
pub mod ir;
pub mod mirror;
pub mod request;
pub mod services;
pub mod sign;

use inventory_core::catalog::CatalogError;
use inventory_sdk_runtime::SdkServiceError;

pub use invoke::{OperationTarget, invoke, invoke_at, supports};
pub use ir::{
    Binding, ElementIr, ErrorIr, HostSegment, ListIr, MapIr, MemberIr, OperationIr, QueryLiteral,
    ServiceIr, ShapeId, ShapeIr, ShapeKind, UriPattern, UriSegment, XmlNamespaceIr,
};
pub use services::{Gate, Services};

pub const MAX_DEPTH: usize = 32;

#[derive(Clone, Debug, thiserror::Error)]
#[non_exhaustive]
pub enum WireError {
    #[error(transparent)]
    Catalog(#[from] CatalogError),
    #[error("service {service} is absent from the catalog")]
    UnknownService { service: Box<str> },
    #[error("service {service} declares no supported protocol")]
    Protocol { service: Box<str> },
    #[error("shape reference {shape} is outside the service shape table")]
    ShapeReference { shape: u32 },
    #[error("operation {operation} has an unusable HTTP pattern: {detail}")]
    Uri {
        operation: Box<str>,
        detail: Box<str>,
    },
    #[error("member {shape}.{member} binds an invalid HTTP header name")]
    Header { shape: Box<str>, member: Box<str> },
    #[error("member {shape}.{member} carries an unreadable default value")]
    Default { shape: Box<str>, member: Box<str> },
    #[error("service shape table exceeds the wire index capacity")]
    Capacity,
    #[error("operation {operation} produced an unusable request: {detail}")]
    Request {
        operation: Box<str>,
        detail: Box<str>,
    },
    #[error("endpoint {endpoint} is not an absolute URI")]
    Endpoint { endpoint: Box<str> },
    #[error("bucket {bucket} needs endpoint rules that path-style addressing cannot express")]
    BucketAddressing { bucket: Box<str> },
    #[error("service {service} declares no SigV4 signing name")]
    SigningName { service: Box<str> },
    #[error("call scope carries no endpoint URL")]
    MissingEndpoint,
    #[error("operation {operation} is absent from service {service}")]
    UnknownOperation {
        service: Box<str>,
        operation: Box<str>,
    },
    #[error("operation {operation} on service {service} has no read gate")]
    UngatedOperation {
        service: Box<str>,
        operation: Box<str>,
    },
}

impl From<WireError> for SdkServiceError {
    fn from(error: WireError) -> Self {
        Self::internal(error.to_string())
    }
}
