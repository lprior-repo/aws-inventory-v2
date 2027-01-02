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

const _: () = assert!(MAX_DISCOVERY_FRAMES > 0);
const _: () = assert!(MAX_DISCOVERY_CONTEXT_BYTES <= crate::record::MAX_RECORD_BYTES);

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

#[derive(Clone, Debug)]
pub struct DiscoveryFrameIdentity<'a> {
    pub service: ServiceId,
    pub operation: OperationId,
    pub ordinal: u32,
    pub branch: Option<&'a str>,
}

#[derive(Clone, Copy, Debug)]
pub struct DiscoveryValueQuery<'a> {
    pub service: &'a str,
    pub operation: &'a str,
    pub branch: Option<&'a str>,
    pub source: ContextSource,
    pub path: &'a [FieldId],
}

impl DiscoveryFrame {
    pub fn project_first(
        identity: &DiscoveryFrameIdentity<'_>,
        plan: &ContextProjectionPlan,
        selected: &dyn RecordRead,
        response: &Record,
        request: &Record,
    ) -> Result<(Self, DiscoveryProjection), ContextError> {
        let DiscoveryFrameIdentity {
            service,
            operation,
            ordinal,
            branch,
        } = identity;
        let frame = Self {
            service: service.clone(),
            operation: operation.clone(),
            ordinal: *ordinal,
            branch: None,
            selected: projection::project(selected, &plan.selected)?,
            response: Arc::new(projection::project(response, &plan.response)?),
            request: Arc::new(projection::project(request, &plan.request)?),
        }
        .with_branch(*branch)?;
        let projection = DiscoveryProjection {
            response: Arc::clone(&frame.response),
            request: Arc::clone(&frame.request),
        };
        Ok((frame, projection))
    }

    pub fn project_with(
        identity: &DiscoveryFrameIdentity<'_>,
        plan: &ContextProjectionPlan,
        selected: &dyn RecordRead,
        projection: &DiscoveryProjection,
    ) -> Result<Self, ContextError> {
        let DiscoveryFrameIdentity {
            service,
            operation,
            ordinal,
            branch,
        } = identity;
        Self {
            service: service.clone(),
            operation: operation.clone(),
            ordinal: *ordinal,
            branch: None,
            selected: projection::project(selected, &plan.selected)?,
            response: Arc::clone(&projection.response),
            request: Arc::clone(&projection.request),
        }
        .with_branch(*branch)
    }

    pub fn project(
        identity: &DiscoveryFrameIdentity<'_>,
        plan: &ContextProjectionPlan,
        selected: &dyn RecordRead,
        response: &Record,
        request: &Record,
    ) -> Result<Self, ContextError> {
        let DiscoveryFrameIdentity {
            service,
            operation,
            ordinal,
            branch,
        } = identity;
        Self {
            service: service.clone(),
            operation: operation.clone(),
            ordinal: *ordinal,
            branch: None,
            selected: projection::project(selected, &plan.selected)?,
            response: Arc::new(projection::project(response, &plan.response)?),
            request: Arc::new(projection::project(request, &plan.request)?),
        }
        .with_branch(*branch)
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
    previous: Option<Arc<Self>>,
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
    #[must_use]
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

    pub const fn encoded_len(&self) -> Result<usize, ContextError> {
        Ok(self.encoded_len)
    }

    pub fn pushed_encoded_len(&self, frame: &DiscoveryFrame) -> Result<usize, ContextError> {
        codec::pushed_encoded_len(self, frame)
    }

    pub fn push(&self, frame: DiscoveryFrame) -> Result<Self, ContextError> {
        self.push_checked(frame).map(|(context, _)| context)
    }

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
        query: &DiscoveryValueQuery<'_>,
    ) -> Result<Option<ValueRef<'a>>, ContextError> {
        let mut current = self.tail.as_deref();
        for _ in 0..MAX_DISCOVERY_FRAMES {
            let Some(node) = current else { return Ok(None) };
            match frame_value(node, query)? {
                FrameValue::NotMatching => {}
                FrameValue::Missing => return Ok(None),
                FrameValue::Found(found) => return Ok(Some(found)),
            }
            current = node.previous.as_deref();
        }
        if current.is_some() {
            return Err(ContextError::Bounds);
        }
        Ok(None)
    }
}

enum FrameValue<'a> {
    NotMatching,
    Missing,
    Found(ValueRef<'a>),
}

fn frame_value<'a>(
    node: &'a FrameNode,
    query: &DiscoveryValueQuery<'_>,
) -> Result<FrameValue<'a>, ContextError> {
    let frame = &node.frame;
    if frame.service.as_str() != query.service
        || frame.operation.as_str() != query.operation
        || (query.branch.is_some() && frame.branch.as_deref() != query.branch)
    {
        return Ok(FrameValue::NotMatching);
    }
    let record = match query.source {
        ContextSource::SelectedItem => &frame.selected,
        ContextSource::Response => &frame.response,
        ContextSource::Request => &frame.request,
    };
    Ok(match projection::value(record, query.path)? {
        Some(value) => FrameValue::Found(value),
        None => FrameValue::Missing,
    })
}

#[cfg(test)]
mod tests;
