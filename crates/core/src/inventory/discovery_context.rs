mod codec;
mod projection;

use super::{OperationId, ServiceId};
use crate::{
    catalog::runtime::{ContextProjectionPlan, ContextSource},
    record::{ContentHash, Exclusions, FieldId, Record, RecordError, RecordRead, ValueRef},
};
use std::sync::Arc;

pub const MAX_DISCOVERY_FRAMES: usize = 32;
pub const MAX_DISCOVERY_CONTEXT_BYTES: usize = 1_048_576;

#[derive(Debug, thiserror::Error)]
pub enum ContextError {
    #[error(transparent)]
    Record(#[from] RecordError),
    #[error(transparent)]
    Inventory(#[from] super::InventoryError),
    #[error("discovery context exceeds the frame or serialized byte bound")]
    Bounds,
    #[error("discovery context is malformed or has an unsupported version")]
    Invalid,
    #[error("a required discovery context field is absent or has an incompatible shape")]
    Missing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscoveryFrame {
    service: ServiceId,
    operation: OperationId,
    ordinal: u32,
    branch: Option<Box<str>>,
    selected: Record,
    response: Arc<Record>,
    request: Arc<Record>,
}

#[derive(Clone, Debug)]
pub struct DiscoveryProjection {
    response: Arc<Record>,
    request: Arc<Record>,
}

impl DiscoveryFrame {
    /// Projects a page's first row and returns request/response projections reusable
    /// for subsequent rows from this response.
    pub fn project_first(
        source: (ServiceId, OperationId, Option<&str>),
        ordinal: u32,
        plan: &ContextProjectionPlan,
        selected: &dyn RecordRead,
        response: &Record,
        request: &Record,
    ) -> Result<(Self, DiscoveryProjection), ContextError> {
        // Keep the original per-row error order: row zero's selected projection ran
        // before its response and request projections.
        let frame = Self {
            service: source.0,
            operation: source.1,
            ordinal,
            branch: None,
            selected: projection::project(selected, &plan.selected)?,
            response: Arc::new(projection::project(response, &plan.response)?),
            request: Arc::new(projection::project(request, &plan.request)?),
        }
        .with_branch(source.2)?;
        let projection = DiscoveryProjection {
            response: frame.response.clone(),
            request: frame.request.clone(),
        };
        Ok((frame, projection))
    }

    pub fn project_with(
        source: (ServiceId, OperationId, Option<&str>),
        ordinal: u32,
        plan: &ContextProjectionPlan,
        selected: &dyn RecordRead,
        projection: &DiscoveryProjection,
    ) -> Result<Self, ContextError> {
        Self {
            service: source.0,
            operation: source.1,
            ordinal,
            branch: None,
            selected: projection::project(selected, &plan.selected)?,
            response: projection.response.clone(),
            request: projection.request.clone(),
        }
        .with_branch(source.2)
    }

    pub fn project(
        service: ServiceId,
        operation: OperationId,
        ordinal: u32,
        plan: &ContextProjectionPlan,
        selected: &dyn RecordRead,
        response: &Record,
        request: &Record,
    ) -> Result<Self, ContextError> {
        Ok(Self {
            service,
            operation,
            ordinal,
            branch: None,
            selected: projection::project(selected, &plan.selected)?,
            response: Arc::new(projection::project(response, &plan.response)?),
            request: Arc::new(projection::project(request, &plan.request)?),
        })
    }

    pub fn with_branch(mut self, branch: Option<&str>) -> Result<Self, ContextError> {
        if branch.is_some_and(|name| {
            name.is_empty()
                || name.len() > 64
                || !name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
        }) {
            return Err(ContextError::Invalid);
        }
        self.branch = branch.map(Box::from);
        Ok(self)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscoveryContext {
    tail: Option<Arc<FrameNode>>,
    depth: usize,
    encoded_len: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct FrameNode {
    previous: Option<Arc<FrameNode>>,
    frame: DiscoveryFrame,
}

impl Default for DiscoveryContext {
    fn default() -> Self {
        Self {
            tail: None,
            depth: 0,
            encoded_len: 5,
        }
    }
}

impl DiscoveryContext {
    pub fn empty() -> Self {
        Self::default()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ContextError> {
        if bytes.is_empty() {
            return Ok(Self::empty());
        }
        codec::decode(bytes)
    }

    pub fn encode(&self) -> Result<Vec<u8>, ContextError> {
        codec::encode(self).map(Record::into_bytes)
    }

    pub fn encoded_len(&self) -> Result<usize, ContextError> {
        Ok(self.encoded_len)
    }

    pub fn pushed_encoded_len(&self, frame: &DiscoveryFrame) -> Result<usize, ContextError> {
        codec::pushed_encoded_len(self, frame)
    }

    pub fn push(&self, frame: DiscoveryFrame) -> Result<Self, ContextError> {
        self.push_checked(frame).map(|(context, _)| context)
    }

    /// Adds a frame and returns its already validated serialized length.
    pub fn push_checked(&self, frame: DiscoveryFrame) -> Result<(Self, usize), ContextError> {
        let encoded_len = self.pushed_encoded_len(&frame)?;
        let depth = self.depth.checked_add(1).ok_or(ContextError::Bounds)?;
        Ok((
            Self {
                tail: Some(Arc::new(FrameNode {
                    previous: self.tail.clone(),
                    frame,
                })),
                depth,
                encoded_len,
            },
            encoded_len,
        ))
    }

    pub(super) fn fill_ordered_frames<'a>(
        &'a self,
        frames: &mut [Option<&'a DiscoveryFrame>; MAX_DISCOVERY_FRAMES],
    ) {
        let mut current = self.tail.as_deref();
        for slot in frames.iter_mut().take(self.depth).rev() {
            let Some(node) = current else {
                break;
            };
            *slot = Some(&node.frame);
            current = node.previous.as_deref();
        }
    }

    pub fn discriminator(&self) -> Result<ContentHash, ContextError> {
        self.encode_with_discriminator().map(|(_, digest)| digest)
    }

    pub fn encode_with_discriminator(&self) -> Result<(Vec<u8>, ContentHash), ContextError> {
        let record = codec::encode(self)?;
        let digest = record.content_hash(&Exclusions::default())?;
        Ok((record.into_bytes(), digest))
    }

    pub fn value<'a>(
        &'a self,
        service: &str,
        operation: &str,
        source: ContextSource,
        path: &[FieldId],
    ) -> Result<Option<ValueRef<'a>>, ContextError> {
        let mut current = self.tail.as_deref();
        let frame = loop {
            let Some(node) = current else { break None };
            let frame = &node.frame;
            if frame.service.as_str() == service && frame.operation.as_str() == operation {
                break Some(frame);
            }
            current = node.previous.as_deref();
        };
        let Some(frame) = frame else { return Ok(None) };
        let record = match source {
            ContextSource::SelectedItem => &frame.selected,
            ContextSource::Response => &frame.response,
            ContextSource::Request => &frame.request,
        };
        projection::value(record, path)
    }

    pub fn value_from_branch<'a>(
        &'a self,
        service: &str,
        operation: &str,
        branch: &str,
        source: ContextSource,
        path: &[FieldId],
    ) -> Result<Option<ValueRef<'a>>, ContextError> {
        let mut current = self.tail.as_deref();
        let frame = loop {
            let Some(node) = current else { break None };
            let frame = &node.frame;
            if frame.service.as_str() == service
                && frame.operation.as_str() == operation
                && frame.branch.as_deref() == Some(branch)
            {
                break Some(frame);
            }
            current = node.previous.as_deref();
        };
        let Some(frame) = frame else {
            return Ok(None);
        };
        let record = match source {
            ContextSource::SelectedItem => &frame.selected,
            ContextSource::Response => &frame.response,
            ContextSource::Request => &frame.request,
        };
        projection::value(record, path)
    }
}

#[cfg(test)]
mod tests;
