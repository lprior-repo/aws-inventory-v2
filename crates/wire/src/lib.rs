pub mod decode;
pub mod encode;
pub mod ir;
pub mod services;

use inventory_core::catalog::CatalogError;
use inventory_sdk_runtime::SdkServiceError;

pub use ir::{
    Binding, ElementIr, ErrorIr, HostSegment, ListIr, MapIr, MemberIr, OperationIr, QueryLiteral,
    ServiceIr, ShapeId, ShapeIr, ShapeKind, UriPattern, UriSegment, XmlNamespaceIr,
};
pub use services::Services;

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
    Uri { operation: Box<str>, detail: Box<str> },
    #[error("member {shape}.{member} binds an invalid HTTP header name")]
    Header { shape: Box<str>, member: Box<str> },
    #[error("member {shape}.{member} carries an unreadable default value")]
    Default { shape: Box<str>, member: Box<str> },
    #[error("service shape table exceeds the wire index capacity")]
    Capacity,
}

impl From<WireError> for SdkServiceError {
    fn from(error: WireError) -> Self {
        Self::internal(error.to_string())
    }
}
