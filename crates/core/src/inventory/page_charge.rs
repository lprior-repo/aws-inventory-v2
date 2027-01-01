use std::collections::BTreeSet;
use std::fmt;

use super::{
    DiscoveryContext, Edge, Observation, ReferenceTarget, ResourceId, ResourceKey, ScopeKey,
    TagObservation, UnresolvedReference,
};

pub const MAX_PAGE_PAYLOAD_BYTES: usize = 67_108_864;
const MAX_PAGE_OBSERVATIONS: usize = 100_000;
const MAX_PAGE_EDGES: usize = 10_000;
const MAX_PAGE_REFERENCES: usize = 10_000;
const MAX_PAGE_TAG_OBSERVATIONS: usize = 50_000;
const MAX_PAGE_TAGS: usize = 50_000;
const MAX_PAGE_CHILDREN: usize = 10_000;
const MAX_TOKEN_BYTES: usize = 65_536;

const _: () = assert!(MAX_TOKEN_BYTES < MAX_PAGE_PAYLOAD_BYTES);
const _: () = assert!(crate::record::MAX_RECORD_BYTES <= MAX_PAGE_PAYLOAD_BYTES);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageChargeError {
    Bounds,
    TagCountOverflow,
    DuplicateTags,
    Continuation,
    Identity,
    ChildIdentity,
    ChildContext,
    SizeOverflow,
    PathSizeOverflow,
    PayloadLimit,
}

impl PageChargeError {
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Bounds => "page exceeds storage bounds",
            Self::TagCountOverflow => "tag count overflow",
            Self::DuplicateTags => "page contains duplicate resource tag observations",
            Self::Continuation => {
                "page continuation token and digest are inconsistent or out of bounds"
            }
            Self::Identity => "page contains data outside its leased account and region",
            Self::ChildIdentity => "child work is not in the leased sweep and account",
            Self::ChildContext => {
                "child work discovery context is invalid or does not match its scope"
            }
            Self::SizeOverflow => "commit batch size overflow",
            Self::PathSizeOverflow => "commit path size overflow",
            Self::PayloadLimit => "commit batch payload or row counts exceed bounds",
        }
    }
}

impl fmt::Display for PageChargeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::error::Error for PageChargeError {}

pub struct LeaseCharge<'a> {
    pub sweep: &'a str,
    pub scope: &'a ScopeKey,
    pub bindings: &'a [u8],
    pub context: &'a [u8],
    pub generation: i64,
    pub token: Option<&'a [u8]>,
}

impl LeaseCharge<'_> {
    pub fn payload_bytes(&self) -> Result<usize, PageChargeError> {
        let mut size = Size::new(usize::MAX);
        self.charge(&mut size)?;
        Ok(size.bytes)
    }

    fn charge(&self, size: &mut Size) -> Result<(), PageChargeError> {
        size.work(
            self.sweep,
            self.scope,
            self.bindings,
            self.context,
            self.token,
        )
    }
}

#[derive(Clone, Copy)]
pub struct ChildCharge<'a> {
    pub sweep: &'a str,
    pub scope: &'a ScopeKey,
    pub bindings: &'a [u8],
    pub context: &'a [u8],
    pub token: Option<&'a [u8]>,
    pub scope_member: Option<&'a ResourceId>,
    pub region_unavailable: bool,
}

impl ChildCharge<'_> {
    pub fn validate_identity_and_context(
        &self,
        lease: &LeaseCharge<'_>,
    ) -> Result<(), PageChargeError> {
        if self.sweep != lease.sweep || self.scope.account() != lease.scope.account() {
            return Err(PageChargeError::ChildIdentity);
        }
        match (self.context.is_empty(), self.scope.context()) {
            (true, None) => Ok(()),
            (false, Some(expected)) => {
                let actual = DiscoveryContext::decode(self.context)
                    .and_then(|context| context.discriminator())
                    .map_err(|_| PageChargeError::ChildContext)?;
                if actual == expected {
                    Ok(())
                } else {
                    Err(PageChargeError::ChildContext)
                }
            }
            _ => Err(PageChargeError::ChildContext),
        }
    }
}

pub trait ChargeChild {
    fn work_charge(&self) -> ChildCharge<'_>;
}

pub struct PageCharge<'a, C> {
    pub lease: LeaseCharge<'a>,
    pub observations: &'a [Observation],
    pub edges: &'a [Edge],
    pub unresolved: &'a [UnresolvedReference],
    pub tags: &'a [TagObservation],
    pub children: &'a [C],
    pub next_token: Option<&'a [u8]>,
    pub continuation_digest: Option<[u8; 32]>,
    pub done: bool,
    pub observed_at_ms: i64,
}

impl<C: ChargeChild> PageCharge<'_, C> {
    pub fn validate_bounds(&self) -> Result<(), PageChargeError> {
        if self.observed_at_ms < 0
            || self.observations.len() > MAX_PAGE_OBSERVATIONS
            || self.edges.len() > MAX_PAGE_EDGES
            || self.unresolved.len() > MAX_PAGE_REFERENCES
            || self.tags.len() > MAX_PAGE_TAG_OBSERVATIONS
            || self.children.len() > MAX_PAGE_CHILDREN
        {
            return Err(PageChargeError::Bounds);
        }
        self.tags.iter().try_fold(0_usize, |count, observation| {
            if observation.observed_at_ms().is_some_and(|at| at < 0) {
                return Err(PageChargeError::Bounds);
            }
            let inner_count = count
                .checked_add(observation.tags().len())
                .ok_or(PageChargeError::TagCountOverflow)?;
            if inner_count > MAX_PAGE_TAGS {
                return Err(PageChargeError::Bounds);
            }
            Ok(inner_count)
        })?;
        if self.tags.len() > 1 {
            let mut unique = BTreeSet::new();
            if self.tags.iter().any(|tags| !unique.insert(tags.resource())) {
                return Err(PageChargeError::DuplicateTags);
            }
        }
        Ok(())
    }

    pub fn validate_continuation(&self) -> Result<(), PageChargeError> {
        if self.done != self.continuation_digest.is_none()
            || self.done != self.next_token.is_none()
            || self
                .next_token
                .is_some_and(|token| token.len() > MAX_TOKEN_BYTES)
        {
            return Err(PageChargeError::Continuation);
        }
        Ok(())
    }

    pub fn validate_identity(&self) -> Result<(), PageChargeError> {
        let scope = self.lease.scope;
        if self
            .observations
            .iter()
            .map(Observation::key)
            .chain(self.edges.iter().map(|edge| &edge.from))
            .chain(self.unresolved.iter().map(|reference| &reference.from))
            .chain(self.tags.iter().map(TagObservation::resource))
            .any(|key| &key.account != scope.account() || &key.region != scope.region())
        {
            return Err(PageChargeError::Identity);
        }
        Ok(())
    }

    pub fn validate_identity_and_children(&self) -> Result<(), PageChargeError> {
        self.validate_identity()?;
        self.children.iter().try_for_each(|child| {
            child
                .work_charge()
                .validate_identity_and_context(&self.lease)
        })
    }

    pub fn payload_bytes(&self) -> Result<usize, PageChargeError> {
        self.payload_bytes_with_limit(usize::MAX)
    }

    pub fn payload_bytes_with_limit(&self, limit: usize) -> Result<usize, PageChargeError> {
        let mut size = self.non_child_bytes(limit)?;
        for child in self.children {
            size.child(child.work_charge())?;
        }
        Ok(size.bytes)
    }

    pub fn payload_bytes_matching(
        &self,
        limit: usize,
        mut predicate: impl FnMut(ChildCharge<'_>) -> Result<bool, PageChargeError>,
    ) -> Result<Option<usize>, PageChargeError> {
        let mut size = self.non_child_bytes(limit)?;
        for child in self.children {
            let inner_child = child.work_charge();
            size.child(inner_child)?;
            if !predicate(inner_child)? {
                return Ok(None);
            }
        }
        Ok(Some(size.bytes))
    }

    fn non_child_bytes(&self, limit: usize) -> Result<Size, PageChargeError> {
        let mut size = Size::new(limit);
        self.lease.charge(&mut size)?;
        size.add(self.next_token.map_or(0, <[u8]>::len))?;
        for observation in self.observations {
            size.observation(observation)?;
        }
        for edge in self.edges {
            size.resource(&edge.from)?;
            size.resource(&edge.to)?;
            size.text(edge.relation.as_str())?;
        }
        for reference in self.unresolved {
            size.resource(&reference.from)?;
            size.text(reference.relation.as_str())?;
            size.target(&reference.target)?;
        }
        for tags in self.tags {
            size.resource(tags.resource())?;
            if tags.observed_at_ms().is_some() {
                size.add(std::mem::size_of::<i64>())?;
            }
            if let Some(sweep) = tags.observed_sweep() {
                size.text(sweep.as_str())?;
            }
            for tag in tags.tags() {
                size.text(tag.key())?;
                size.text(tag.value())?;
            }
        }
        Ok(size)
    }
}

struct Size {
    bytes: usize,
    limit: usize,
}

impl Size {
    const fn new(limit: usize) -> Self {
        Self { bytes: 0, limit }
    }

    fn add(&mut self, bytes: usize) -> Result<(), PageChargeError> {
        let total = self
            .bytes
            .checked_add(bytes)
            .ok_or(PageChargeError::SizeOverflow)?;
        if total > self.limit {
            return Err(PageChargeError::PayloadLimit);
        }
        self.bytes = total;
        Ok(())
    }

    fn text(&mut self, value: &str) -> Result<(), PageChargeError> {
        self.add(value.len())
    }

    fn path(&mut self, length: usize) -> Result<(), PageChargeError> {
        self.add(
            length
                .checked_mul(4)
                .ok_or(PageChargeError::PathSizeOverflow)?,
        )
    }

    fn resource(&mut self, key: &ResourceKey) -> Result<(), PageChargeError> {
        resource_parts(key)
            .into_iter()
            .try_for_each(|part| self.text(part))
    }

    fn scope(&mut self, scope: &ScopeKey) -> Result<(), PageChargeError> {
        for part in scope_parts(scope) {
            self.text(part)?;
        }
        if let Some(parent) = scope.parent() {
            self.resource(parent)?;
        }
        if let Some(branch) = scope.branch() {
            self.text(branch)?;
        }
        if scope.context().is_some() {
            self.add(32)?;
        }
        Ok(())
    }

    fn work(
        &mut self,
        sweep: &str,
        scope: &ScopeKey,
        bindings: &[u8],
        context: &[u8],
        cursor: Option<&[u8]>,
    ) -> Result<(), PageChargeError> {
        self.text(sweep)?;
        self.scope(scope)?;
        self.add(bindings.len())?;
        self.add(context.len())?;
        self.add(cursor.map_or(0, <[u8]>::len))
    }

    fn child(&mut self, child: ChildCharge<'_>) -> Result<(), PageChargeError> {
        self.work(
            child.sweep,
            child.scope,
            child.bindings,
            child.context,
            child.token,
        )?;
        if let Some(member) = child.scope_member {
            self.text(member.as_str())?;
        }
        Ok(())
    }

    fn observation(&mut self, observation: &Observation) -> Result<(), PageChargeError> {
        self.resource(observation.key())?;
        self.add(observation.record().as_bytes().len())?;
        if let Some(name) = observation.name() {
            self.text(name)?;
        }
        for path in observation.hash_exclusions().paths() {
            self.path(path.len())?;
        }
        for exclusion in observation.hash_exclusions().map_keys() {
            self.path(exclusion.path().len())?;
            self.text(exclusion.key())?;
        }
        Ok(())
    }

    fn target(&mut self, target: &ReferenceTarget) -> Result<(), PageChargeError> {
        for part in [
            target.account().as_str(),
            target.region().as_str(),
            target.kind().as_str(),
            target.value().as_str(),
        ] {
            self.text(part)?;
        }
        self.path(target.path().len())?;
        for kind in target.candidate_kinds() {
            self.text(kind.as_str())?;
        }
        for term in target.components() {
            self.path(term.path.len())?;
            self.text(term.value.as_str())?;
        }
        Ok(())
    }
}

fn resource_parts(key: &ResourceKey) -> [&str; 4] {
    [
        key.account.as_str(),
        key.region.as_str(),
        key.kind.as_str(),
        key.id.as_str(),
    ]
}

fn scope_parts(scope: &ScopeKey) -> [&str; 4] {
    [
        scope.account().as_str(),
        scope.region().as_str(),
        scope.service().as_str(),
        scope.operation().as_str(),
    ]
}

pub fn encode_scope_key(scope: &ScopeKey) -> Result<Vec<u8>, PageChargeError> {
    const MAX_SCOPE_KEY_BYTES: usize = 16_384;
    let mut size = Size::new(MAX_SCOPE_KEY_BYTES);
    for part in scope_parts(scope) {
        size.add(4)?;
        u32::try_from(part.len()).map_err(|_| PageChargeError::Identity)?;
        size.text(part)?;
    }
    size.add(1)?;
    if let Some(parent) = scope.parent() {
        for part in resource_parts(parent) {
            size.add(4)?;
            u32::try_from(part.len()).map_err(|_| PageChargeError::Identity)?;
            size.text(part)?;
        }
    }
    let encoded_branch = match (scope.branch(), scope.context()) {
        (Some(branch), _) => Some(branch),
        (None, Some(_)) => Some(""),
        (None, None) => None,
    };
    if let Some(branch) = encoded_branch {
        size.add(2)?;
        size.add(4)?;
        u32::try_from(branch.len()).map_err(|_| PageChargeError::Identity)?;
        size.text(branch)?;
        if scope.context().is_some() {
            size.add(32)?;
        }
    }
    let mut encoded = Vec::new();
    encoded
        .try_reserve_exact(size.bytes)
        .map_err(|_| PageChargeError::Identity)?;
    for part in scope_parts(scope) {
        put_scope_text(&mut encoded, part)?;
    }
    match scope.parent() {
        Some(parent) => {
            encoded.push(1);
            for part in resource_parts(parent) {
                put_scope_text(&mut encoded, part)?;
            }
        }
        None => encoded.push(0),
    }
    if let Some(branch) = encoded_branch {
        encoded.push(1);
        put_scope_text(&mut encoded, branch)?;
        match scope.context() {
            Some(context) => {
                encoded.push(1);
                encoded.extend(context.as_bytes());
            }
            None => encoded.push(0),
        }
    }
    if matches_encoded_scope(scope, &encoded) {
        Ok(encoded)
    } else {
        Err(PageChargeError::Identity)
    }
}

pub fn put_scope_text(encoded: &mut Vec<u8>, value: &str) -> Result<(), PageChargeError> {
    let length = u32::try_from(value.len()).map_err(|_| PageChargeError::Identity)?;
    encoded.extend_from_slice(&length.to_be_bytes());
    encoded.extend_from_slice(value.as_bytes());
    Ok(())
}
pub fn matches_encoded_scope(scope: &ScopeKey, encoded: &[u8]) -> bool {
    strip_scope(encoded, scope).is_some_and(<[u8]>::is_empty)
}

fn strip_scope<'a>(encoded: &'a [u8], scope: &ScopeKey) -> Option<&'a [u8]> {
    let inner_encoded = scope_parts(scope)
        .into_iter()
        .try_fold(encoded, strip_text)?;
    let inner_encoded_2 = match scope.parent() {
        Some(parent) => resource_parts(parent)
            .into_iter()
            .try_fold(inner_encoded.strip_prefix(&[1])?, strip_text)?,
        None => inner_encoded.strip_prefix(&[0])?,
    };
    let context = scope.context();
    let branch = match scope.branch() {
        Some(branch) => branch,
        None if context.is_none() => return Some(inner_encoded_2),
        None => "",
    };
    let resolved_encoded = strip_text(inner_encoded_2.strip_prefix(&[1])?, branch)?;
    match context {
        Some(present_context) => resolved_encoded
            .strip_prefix(&[1])?
            .strip_prefix(present_context.as_bytes()),
        None => resolved_encoded.strip_prefix(&[0]),
    }
}

fn strip_text<'a>(encoded: &'a [u8], text: &str) -> Option<&'a [u8]> {
    let Ok(length) = u32::try_from(text.len()) else {
        return None;
    };
    encoded
        .strip_prefix(&length.to_be_bytes())?
        .strip_prefix(text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::{AccountId, InventoryError, Kind, OperationId, Region, ServiceId};
    use crate::record::ContentHash;

    impl ChargeChild for ChildCharge<'_> {
        fn work_charge(&self) -> ChildCharge<'_> {
            *self
        }
    }

    #[test]
    fn shared_context_is_charged_per_child_before_projection() -> Result<(), InventoryError> {
        let scope = ScopeKey::new(
            AccountId::parse("123456789012")?,
            Region::Global,
            ServiceId::parse("example")?,
            OperationId::parse("ListRoot")?,
            None,
        )?;
        static CONTEXT: [u8; 65_536] = [0; 65_536];
        let children = vec![
            ChildCharge {
                sweep: "sweep",
                scope: &scope,
                bindings: b"",
                context: &CONTEXT,
                token: None,
                scope_member: None,
                region_unavailable: false,
            };
            1024
        ];
        let charge = PageCharge {
            lease: LeaseCharge {
                sweep: "sweep",
                scope: &scope,
                bindings: b"",
                context: b"",
                generation: 1,
                token: None,
            },
            observations: &[],
            edges: &[],
            unresolved: &[],
            tags: &[],
            children: &children,
            next_token: None,
            continuation_digest: None,
            done: true,
            observed_at_ms: 1,
        };
        assert_eq!(charge.payload_bytes(), Ok(67_147_814));
        assert_eq!(
            charge.payload_bytes_matching(67_147_814, |_| Ok(true)),
            Ok(Some(67_147_814))
        );
        assert_eq!(
            charge.payload_bytes_matching(MAX_PAGE_PAYLOAD_BYTES, |_| Ok(true)),
            Err(PageChargeError::PayloadLimit)
        );
        let mut seen = false;
        assert_eq!(
            charge.payload_bytes_matching(MAX_PAGE_PAYLOAD_BYTES, |_| {
                assert!(!seen);
                seen = true;
                Ok(false)
            }),
            Ok(None)
        );
        assert!(seen);
        seen = false;
        assert_eq!(
            charge.payload_bytes_matching(65_611, |_| {
                seen = true;
                Ok(false)
            }),
            Err(PageChargeError::PayloadLimit)
        );
        assert!(!seen);
        Ok(())
    }

    #[test]
    fn encoded_scope_requires_the_exact_parent_branch_and_context() -> Result<(), InventoryError> {
        let account = AccountId::parse("123456789012")?;
        let parent = ResourceKey {
            account: account.clone(),
            region: Region::Global,
            kind: Kind::parse("AWS::Example::Thing")?,
            id: ResourceId::parse("r")?,
        };
        let scope = ScopeKey::new(
            account,
            Region::Global,
            ServiceId::parse("example")?,
            OperationId::parse("ListRoot")?,
            Some(parent),
        )?
        .with_branch("b".to_owned())?;
        let encoded = b"\0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x07example\0\0\0\x08ListRoot\x01\0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x13AWS::Example::Thing\0\0\0\x01r\x01\0\0\0\x01b";
        let without_context = [encoded.as_slice(), &[0]].concat();
        assert!(matches_encoded_scope(&scope, &without_context));
        let with_context = [encoded.as_slice(), &[1], &[7; 32]].concat();
        assert!(!matches_encoded_scope(&scope, &with_context));
        let inner_scope = scope.with_context(ContentHash::from_bytes([7; 32]));
        assert!(matches_encoded_scope(&inner_scope, &with_context));
        assert!(!matches_encoded_scope(&inner_scope, &without_context));
        assert!(!matches_encoded_scope(&inner_scope, encoded));
        let trailing = [with_context.as_slice(), &[0]].concat();
        assert!(!matches_encoded_scope(&inner_scope, &trailing));
        Ok(())
    }
}
