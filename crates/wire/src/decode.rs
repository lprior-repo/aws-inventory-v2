pub mod cbor;
pub mod defaults;
pub mod json;
pub mod rest;
pub mod xml;

use inventory_core::record::{MemberExclusions, RecordError};
use inventory_sdk_runtime::{SdkServiceError, WireResponse};

use crate::ir::{MemberIr, ServiceIr, ShapeId, ShapeIr, ShapeKind};
use crate::mirror::Detail;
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

    #[must_use]
    pub fn unsupported(shape: &ShapeIr) -> Self {
        Self::Unsupported {
            shape: shape.name.clone(),
            kind: shape.kind.name(),
        }
    }

    pub fn into_service_error(self, response: WireResponse, legacy: bool) -> SdkServiceError {
        let Self::Malformed(detail) = self else {
            return self.into_input_error();
        };
        if legacy {
            response.undecodable()
        } else {
            response.malformed(Box::new(Detail(detail)))
        }
    }

    pub(crate) fn into_input_error(self) -> SdkServiceError {
        match self {
            Self::Record(error) => SdkServiceError::from_record_error(error),
            Self::Wire(error) => SdkServiceError::from(error),
            Self::Depth
            | Self::DepthOverflow
            | Self::DocumentDepth
            | Self::DocumentDepthOverflow
            | Self::DocumentInteger
            | Self::UnknownUnion(_)
            | Self::Malformed(_)
            | Self::Unsupported { .. } => SdkServiceError::invalid_input(self.to_string()),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DecodeContext<'a> {
    pub service: &'a ServiceIr,
    pub exclusions: MemberExclusions,
    pub plan: MemberExclusions,
}

impl<'a> DecodeContext<'a> {
    #[must_use]
    pub fn new(service: &'a ServiceIr, exclusions: MemberExclusions) -> Self {
        Self {
            service,
            exclusions,
            plan: MemberExclusions::default(),
        }
    }

    #[must_use]
    pub fn with_plan(self, plan: MemberExclusions) -> Self {
        Self { plan, ..self }
    }

    pub fn shape(&self, id: ShapeId) -> Result<&'a ShapeIr, DecodeError> {
        Ok(self.service.shape(id)?)
    }

    pub fn excluded(&self, member: &MemberIr) -> bool {
        self.exclusions.contains(member.field) || self.plan.contains(member.field)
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

#[must_use]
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
