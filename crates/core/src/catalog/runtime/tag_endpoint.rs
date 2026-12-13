use super::TagPlan;
use crate::{inventory::Kind, record::FieldId};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagEndpointPlan {
    pub parents: Box<[TagEndpointParentPlan]>,
    pub tags: TagPlan,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagEndpointParentPlan {
    pub operation: Box<str>,
    pub request: Option<TagEndpointRequestPlan>,
    /// Kinds emitted by the validated parent plan, including all reviewed variants.
    pub(crate) accepted_kinds: Box<[Kind]>,
}

impl TagEndpointParentPlan {
    pub fn accepts_kind(&self, kind: &Kind) -> bool {
        self.accepted_kinds.binary_search(kind).is_ok()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagEndpointRequestPlan {
    pub input: Box<[FieldId]>,
    pub parent: Box<[FieldId]>,
    pub source: TagEndpointSource,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TagEndpointSource {
    Response,
    Request,
    OwnerIdentity,
}
