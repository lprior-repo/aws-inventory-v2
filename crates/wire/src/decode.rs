pub mod defaults;
pub mod json;
pub mod xml;

use inventory_core::record::{MemberExclusions, RecordError};
use inventory_sdk_runtime::SdkServiceError;

use crate::ir::{MemberIr, ServiceIr, ShapeId, ShapeIr, ShapeKind};
use crate::{MAX_DEPTH, WireError};

#[derive(Clone, Debug, thiserror::Error)]
#[non_exhaustive]
pub enum DecodeError {
    #[error("output nesting exceeds record depth limit")]
    Depth,
    #[error("output nesting depth overflow")]
    DepthOverflow,
    #[error("document nesting exceeds record depth limit")]
    DocumentDepth,
    #[error("document nesting depth overflow")]
    DocumentDepthOverflow,
    #[error("document integer exceeds inventory range")]
    DocumentInteger,
    #[error("unknown union variant in {0}")]
    UnknownUnion(Box<str>),
    #[error("{0}")]
    Malformed(String),
    #[error("unsupported output shape {shape} of kind {kind}")]
    Unsupported { shape: Box<str>, kind: &'static str },
    #[error(transparent)]
    Record(#[from] RecordError),
    #[error(transparent)]
    Wire(#[from] WireError),
}

impl DecodeError {
    pub fn malformed(detail: impl Into<String>) -> Self {
        Self::Malformed(detail.into())
    }

    pub fn unsupported(shape: &ShapeIr) -> Self {
        Self::Unsupported {
            shape: shape.name.clone(),
            kind: shape.kind.name(),
        }
    }

    pub fn into_service_error(self) -> SdkServiceError {
        match self {
            Self::Malformed(detail) => {
                SdkServiceError::invalid_input(format!("response decode failure: {detail}"))
            }
            Self::Record(error) => SdkServiceError::from_record_error(error),
            Self::Wire(error) => SdkServiceError::from(error),
            other => SdkServiceError::invalid_input(other.to_string()),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DecodeContext<'a> {
    pub service: &'a ServiceIr,
    pub exclusions: MemberExclusions,
}

impl<'a> DecodeContext<'a> {
    pub fn new(service: &'a ServiceIr, exclusions: MemberExclusions) -> Self {
        Self {
            service,
            exclusions,
        }
    }

    pub fn shape(&self, id: ShapeId) -> Result<&'a ShapeIr, DecodeError> {
        Ok(self.service.shape(id)?)
    }

    pub fn excluded(&self, member: &MemberIr) -> bool {
        self.exclusions.contains(member.field)
    }

    pub fn enter(&self, depth: usize) -> Result<(), DecodeError> {
        if depth > MAX_DEPTH {
            return Err(DecodeError::Depth);
        }
        Ok(())
    }

    pub fn enter_member(&self, target: &ShapeIr, depth: usize) -> Result<(), DecodeError> {
        if matches!(target.kind, ShapeKind::String) {
            return Ok(());
        }
        self.enter(depth)
    }

    pub fn deeper(&self, depth: usize) -> Result<usize, DecodeError> {
        depth.checked_add(1).ok_or(DecodeError::DepthOverflow)
    }

    pub fn enter_document(&self, depth: usize) -> Result<(), DecodeError> {
        if depth > MAX_DEPTH {
            return Err(DecodeError::DocumentDepth);
        }
        Ok(())
    }

    pub fn deeper_document(&self, depth: usize) -> Result<usize, DecodeError> {
        depth
            .checked_add(1)
            .ok_or(DecodeError::DocumentDepthOverflow)
    }
}

pub fn single(value: f64) -> f64 {
    if value.is_nan() {
        return f64::NAN;
    }
    match inventory_sdk_runtime::narrow_f32(value) {
        Some(narrowed) => f64::from(narrowed),
        None if value.is_sign_negative() => f64::NEG_INFINITY,
        None => f64::INFINITY,
    }
}
