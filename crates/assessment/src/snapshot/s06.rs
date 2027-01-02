use minicbor::{Decoder, Encoder};
use thiserror::Error;

#[path = "s06/decision.rs"]
mod decision;
pub use decision::ParentLink;
pub mod restore;
mod rows;
pub use rows::{
    EdgeOwnerCensus, EdgeRetirement, ParentResourceIdentity, ResourceScope, ScopeMember,
    SweepEvidence, SweepOutcome,
};

pub const MAX_RESOURCE_COUNT: u32 = 16_384;
pub const MAX_SCOPES: usize = 64;
pub const MAX_SCOPE_MEMBERS: usize = 256;
pub const MAX_SCOPE_SWEEPS: usize = 16_384;
pub const MAX_PARENT_LINKS: usize = 4_096;
pub const MAX_AUTHORITY_PREFIXES: usize = 64;
pub const MAX_PREFIX_BYTES: usize = 128;
pub const MAX_SCOPE_BYTES: usize = 16_384;
pub const MAX_RETIREMENT_MEMBERS: usize = 16_384;
pub const MAX_AUTHORITY_BYTES: usize = 1_048_576;

const AUTHORITY_WIRE_VERSION: u8 = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum RecordOutcome {
    Complete = 0,
    Partial = 1,
    Inaccessible = 2,
    Unsupported = 3,
    Failed = 4,
    Unobserved = 5,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthorityScope<'a> {
    pub key: &'a [u8],
    pub sweeps: Vec<SweepOutcome<'a>>,
    pub members: Vec<ScopeMember<'a>>,
    pub retired_members: Vec<ScopeMember<'a>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthoritySnapshot<'a> {
    pub resource_count: u32,
    pub scopes: Vec<AuthorityScope<'a>>,
    pub parent_links: Vec<ParentLink>,
    pub retirement_members: Vec<ResourceScope<'a>>,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum AuthorityCodecError {
    #[error("invalid authority snapshot: {0}")]
    Invalid(&'static str),
    #[error("malformed authority CBOR")]
    Cbor,
    #[error("authority CBOR has trailing bytes")]
    TrailingBytes,
}

impl From<minicbor::decode::Error> for AuthorityCodecError {
    fn from(_: minicbor::decode::Error) -> Self {
        Self::Cbor
    }
}

struct AuthorityWriter(Vec<u8>);

impl minicbor::encode::Write for AuthorityWriter {
    type Error = AuthorityCodecError;

    fn write_all(&mut self, bytes: &[u8]) -> Result<(), Self::Error> {
        if bytes.len() > MAX_AUTHORITY_BYTES.saturating_sub(self.0.len()) {
            return Err(AuthorityCodecError::Invalid("encoded bytes exceed limit"));
        }
        self.0
            .try_reserve(bytes.len())
            .map_err(|_| AuthorityCodecError::Invalid("CBOR allocation failed"))?;
        self.0.extend_from_slice(bytes);
        Ok(())
    }
}

impl<'a> AuthoritySnapshot<'a> {
    pub fn validate(&self) -> Result<(), AuthorityCodecError> {
        if self.resource_count > MAX_RESOURCE_COUNT {
            return Err(AuthorityCodecError::Invalid("resource count exceeds limit"));
        }
        let mut account_slots = [""; MAX_SCOPES];
        let accounts = account_slots
            .get_mut(..self.scopes.len())
            .ok_or(AuthorityCodecError::Invalid("scope count exceeds limit"))?;
        if self.parent_links.len() > MAX_PARENT_LINKS {
            return Err(AuthorityCodecError::Invalid(
                "parent link count exceeds limit",
            ));
        }
        if self.retirement_members.len() > MAX_RETIREMENT_MEMBERS {
            return Err(AuthorityCodecError::Invalid(
                "retirement evidence exceeds limit",
            ));
        }
        if self.scopes.iter().any(|scope| {
            scope.sweeps.is_empty()
                || scope.sweeps.len() > MAX_SCOPE_SWEEPS
                || scope.key.len() > MAX_SCOPE_BYTES
                || scope
                    .sweeps
                    .iter()
                    .any(|sweep| sweep.selected_prefixes.len() > MAX_AUTHORITY_PREFIXES)
                || scope.members.len() > MAX_SCOPE_MEMBERS
                || scope.retired_members.len() > MAX_SCOPE_MEMBERS
        }) {
            return Err(AuthorityCodecError::Invalid("scope evidence exceeds limit"));
        }
        self.preflight_remaining_size(self.preflight_scope_and_sweep_size()?)?;

        let scope_count = u32::try_from(self.scopes.len())
            .map_err(|_| AuthorityCodecError::Invalid("scope count exceeds index range"))?;
        for (slot, scope) in accounts.iter_mut().zip(&self.scopes) {
            *slot = persisted_scope_account(scope.key)
                .ok_or(AuthorityCodecError::Invalid("invalid scope evidence"))?;
        }
        for link in &self.parent_links {
            let (parent, child) = decision::parent_link_wire(*link, scope_count).ok_or(
                AuthorityCodecError::Invalid("parent link scope index out of range"),
            )?;
            if scope_account(accounts, parent) != scope_account(accounts, child) {
                return Err(AuthorityCodecError::Invalid("cross-account parent link"));
            }
        }
        let mut linked_scopes = Vec::new();
        linked_scopes
            .try_reserve_exact(self.parent_links.len())
            .map_err(|_| AuthorityCodecError::Invalid("index allocation failed"))?;
        linked_scopes.extend(
            self.parent_links
                .iter()
                .map(|link| (link.parent_scope, link.child_scope)),
        );
        linked_scopes.sort_unstable();
        linked_scopes.dedup();
        let indices = self.validate_scope_evidence(accounts, &linked_scopes)?;
        rows::validate_resource_evidence(self, accounts, &indices, &linked_scopes)
    }

    fn validate_scope_evidence(
        &self,
        accounts: &[&str],
        linked_scopes: &[(u32, u32)],
    ) -> Result<Vec<rows::SweepIndex<'_>>, AuthorityCodecError> {
        let mut indices = Vec::new();
        indices
            .try_reserve_exact(self.scopes.len())
            .map_err(|_| AuthorityCodecError::Invalid("index allocation failed"))?;
        for (parent_ordinal, (scope, &account)) in self.scopes.iter().zip(accounts).enumerate() {
            if scope.sweeps.iter().any(|sweep| !sweep.valid()) {
                return Err(AuthorityCodecError::Invalid("invalid scope evidence"));
            }
            let index = rows::SweepIndex::new(&scope.sweeps)?;
            let parent_scope = u32::try_from(parent_ordinal)
                .map_err(|_| AuthorityCodecError::Invalid("scope count exceeds index range"))?;
            let admitted = |member: &ScopeMember<'_>| {
                scope_account(accounts, member.child_scope) == Some(account)
                    && linked_scopes
                        .binary_search(&(parent_scope, member.child_scope))
                        .is_ok()
                    && member.valid(&index)
            };
            if !scope.members.iter().all(admitted) {
                return Err(AuthorityCodecError::Invalid("invalid scope evidence"));
            }
            if scope
                .retired_members
                .iter()
                .any(|member| member.evidence.missing_complete != 2 || !admitted(member))
            {
                return Err(AuthorityCodecError::Invalid("invalid drained membership"));
            }
            unique(scope.retired_members.iter().map(|member| {
                (
                    member.child_scope,
                    member.member_id,
                    member.evidence.completed_sweeps.last(),
                )
            }))?;
            unique(
                scope
                    .members
                    .iter()
                    .map(|row| (row.child_scope, row.member_id)),
            )?;
            rows::validate_membership_lifetimes(scope, &index)?;
            indices.push(index);
        }
        unique(self.scopes.iter().map(|scope| scope.key))?;
        rows::validate_chronology(&indices)?;
        Ok(indices)
    }

    fn preflight_scope_and_sweep_size(&self) -> Result<usize, AuthorityCodecError> {
        let mut size = cbor_array_size(5)?;
        size = checked_size_add(size, cbor_uint_size(u64::from(AUTHORITY_WIRE_VERSION)))?;
        size = checked_size_add(size, cbor_uint_size(u64::from(self.resource_count)))?;
        size = checked_size_add(size, cbor_array_size(self.scopes.len())?)?;
        for scope in &self.scopes {
            size = checked_size_add(size, cbor_array_size(4)?)?;
            size = checked_size_add(size, cbor_bytes_size(scope.key.len())?)?;
            size = checked_size_add(size, cbor_array_size(scope.sweeps.len())?)?;
            for sweep in &scope.sweeps {
                size = checked_size_add(size, Self::sweep_wire_size(sweep)?)?;
            }
        }
        Ok(size)
    }

    fn sweep_wire_size(sweep: &SweepOutcome<'_>) -> Result<usize, AuthorityCodecError> {
        let mut size = cbor_array_size(7)?;
        size = checked_size_add(size, cbor_uint_size(sweep.sequence))?;
        size = checked_size_add(size, cbor_text_size(sweep.sweep_id.len())?)?;
        size = checked_size_add(size, cbor_uint_size(u64::from(outcome_code(sweep.outcome))))?;
        size = checked_size_add(size, 1)?;
        size = checked_size_add(size, cbor_array_size(sweep.selected_prefixes.len())?)?;
        for prefix in &sweep.selected_prefixes {
            size = checked_size_add(size, cbor_text_size(prefix.len())?)?;
        }
        size = checked_size_add(size, cbor_uint_size(sweep.generation))?;
        checked_size_add(size, cbor_uint_size(sweep.authority_generation))
    }

    fn preflight_remaining_size(&self, mut size: usize) -> Result<(), AuthorityCodecError> {
        for scope in &self.scopes {
            size = checked_size_add(size, cbor_array_size(scope.members.len())?)?;
            size = checked_size_add(size, cbor_array_size(scope.retired_members.len())?)?;
            for member in scope.members.iter().chain(&scope.retired_members) {
                size = checked_size_add(size, cbor_array_size(6)?)?;
                size = checked_size_add(size, cbor_uint_size(u64::from(member.child_scope)))?;
                size = checked_size_add(size, cbor_text_size(member.member_id.len())?)?;
                size = checked_size_add(size, cbor_text_size(member.activated_sweep.len())?)?;
                size = checked_size_add(size, evidence_wire_size(&member.evidence)?)?;
            }
        }
        size = checked_size_add(size, cbor_array_size(self.parent_links.len())?)?;
        for link in &self.parent_links {
            size = checked_size_add(size, cbor_array_size(2)?)?;
            size = checked_size_add(size, cbor_uint_size(u64::from(link.parent_scope)))?;
            size = checked_size_add(size, cbor_uint_size(u64::from(link.child_scope)))?;
        }
        size = checked_size_add(size, cbor_array_size(self.retirement_members.len())?)?;
        for row in &self.retirement_members {
            size = checked_size_add(size, cbor_array_size(row.wire_fields())?)?;
            size = checked_size_add(size, row.ownership_wire_size()?)?;
            size = checked_size_add(size, cbor_uint_size(u64::from(row.scope)))?;
            size = checked_size_add(size, cbor_uint_size(u64::from(row.resource)))?;
            size = checked_size_add(size, cbor_int_size(row.last_seen))?;
            size = checked_size_add(size, evidence_wire_size(&row.evidence)?)?;
        }
        Ok(())
    }

    pub fn encode(&self) -> Result<Vec<u8>, AuthorityCodecError> {
        self.validate()?;
        let scope_count = u32::try_from(self.scopes.len())
            .map_err(|_| AuthorityCodecError::Invalid("scope count exceeds index range"))?;
        let mut encoder = Encoder::new(AuthorityWriter(Vec::new()));
        encoder.array(5)?;
        encoder.u8(AUTHORITY_WIRE_VERSION)?;
        encoder.u32(self.resource_count)?;
        encode_array(&mut encoder, self.scopes.len())?;
        self.scopes
            .iter()
            .try_for_each(|scope| encode_scope(&mut encoder, scope))?;
        encode_array(&mut encoder, self.parent_links.len())?;
        self.parent_links.iter().try_for_each(|link| {
            let wire_link = decision::parent_link_wire_transition(*link, scope_count).ok_or(
                AuthorityCodecError::Invalid("parent link scope index out of range"),
            )?;
            encoder.array(2)?;
            encoder.u32(wire_link.parent_scope)?;
            encoder.u32(wire_link.child_scope)?;
            Ok::<(), AuthorityCodecError>(())
        })?;
        encode_array(&mut encoder, self.retirement_members.len())?;
        self.retirement_members
            .iter()
            .try_for_each(|row| row.encode(&mut encoder))?;
        Ok(encoder.into_writer().0)
    }

    pub fn decode(bytes: &'a [u8]) -> Result<Self, AuthorityCodecError> {
        if bytes.len() > MAX_AUTHORITY_BYTES {
            return Err(AuthorityCodecError::Invalid("encoded bytes exceed limit"));
        }
        let mut decoder = Decoder::new(bytes);
        read_array(&mut decoder, 5)?;
        if decoder.u8()? != AUTHORITY_WIRE_VERSION {
            return Err(AuthorityCodecError::Invalid("unsupported version"));
        }
        let resource_count = decoder.u32()?;
        if resource_count > MAX_RESOURCE_COUNT {
            return Err(AuthorityCodecError::Invalid("resource count exceeds limit"));
        }
        let scopes = read_rows(&mut decoder, MAX_SCOPES, 48, decode_scope)?;
        let scope_count = u32::try_from(scopes.len())
            .map_err(|_| AuthorityCodecError::Invalid("scope count exceeds index range"))?;
        let parent_links = read_rows(&mut decoder, MAX_PARENT_LINKS, 3, |input| {
            decode_parent_link(input, scope_count)
        })?;
        let retirement_members = read_rows(
            &mut decoder,
            MAX_RETIREMENT_MEMBERS,
            8,
            ResourceScope::decode,
        )?;
        if decoder.position() != bytes.len() {
            return Err(AuthorityCodecError::TrailingBytes);
        }
        let snapshot = Self {
            resource_count,
            scopes,
            parent_links,
            retirement_members,
        };
        snapshot.validate()?;
        Ok(snapshot)
    }
}

fn encode_array(
    encoder: &mut Encoder<AuthorityWriter>,
    count: usize,
) -> Result<(), AuthorityCodecError> {
    let converted_count = u64::try_from(count)
        .map_err(|_| AuthorityCodecError::Invalid("array count exceeds CBOR limit"))?;
    encoder.array(converted_count)?;
    Ok(())
}

fn outcome_code(outcome: RecordOutcome) -> u8 {
    match outcome {
        RecordOutcome::Complete => 0,
        RecordOutcome::Partial => 1,
        RecordOutcome::Inaccessible => 2,
        RecordOutcome::Unsupported => 3,
        RecordOutcome::Failed => 4,
        RecordOutcome::Unobserved => 5,
    }
}

fn encode_scope(
    encoder: &mut Encoder<AuthorityWriter>,
    scope: &AuthorityScope<'_>,
) -> Result<(), AuthorityCodecError> {
    encoder.array(4)?;
    encoder.bytes(scope.key)?;
    encode_array(encoder, scope.sweeps.len())?;
    scope
        .sweeps
        .iter()
        .try_for_each(|sweep| sweep.encode(encoder))?;
    for members in [&scope.members, &scope.retired_members] {
        encode_array(encoder, members.len())?;
        members
            .iter()
            .try_for_each(|member| member.encode(encoder))?;
    }
    Ok(())
}

fn decode_outcome_record(input: &mut Decoder<'_>) -> Result<RecordOutcome, AuthorityCodecError> {
    decode_outcome(input.u8()?)
}

fn decode_outcome(code: u8) -> Result<RecordOutcome, AuthorityCodecError> {
    if !decision::outcome_code_valid(code) {
        return Err(AuthorityCodecError::Invalid("unknown record outcome"));
    }
    Ok(match code {
        0 => RecordOutcome::Complete,
        1 => RecordOutcome::Partial,
        2 => RecordOutcome::Inaccessible,
        3 => RecordOutcome::Unsupported,
        4 => RecordOutcome::Failed,
        5 => RecordOutcome::Unobserved,
        _ => return Err(AuthorityCodecError::Invalid("unknown record outcome")),
    })
}

fn cbor_head_size(value: u64) -> usize {
    match value {
        0..=23 => 1,
        24..=0xff => 2,
        0x100..=0xffff => 3,
        0x1_0000..=0xffff_ffff => 5,
        _ => 9,
    }
}

fn cbor_uint_size(value: u64) -> usize {
    cbor_head_size(value)
}

fn cbor_array_size(count: usize) -> Result<usize, AuthorityCodecError> {
    let converted_count = u64::try_from(count)
        .map_err(|_| AuthorityCodecError::Invalid("array count exceeds CBOR limit"))?;
    Ok(cbor_head_size(converted_count))
}

fn cbor_bytes_size(length: usize) -> Result<usize, AuthorityCodecError> {
    let converted_length = u64::try_from(length)
        .map_err(|_| AuthorityCodecError::Invalid("encoded bytes exceed limit"))?;
    let size = usize::try_from(converted_length)
        .map_err(|_| AuthorityCodecError::Invalid("encoded bytes exceed limit"))?;
    cbor_head_size(converted_length)
        .checked_add(size)
        .ok_or(AuthorityCodecError::Invalid("encoded bytes exceed limit"))
}

fn cbor_text_size(length: usize) -> Result<usize, AuthorityCodecError> {
    cbor_bytes_size(length)
}

fn cbor_int_size(value: i64) -> usize {
    cbor_head_size(if value < 0 { !value } else { value }.unsigned_abs())
}

fn checked_size_add(left: usize, right: usize) -> Result<usize, AuthorityCodecError> {
    let size = left
        .checked_add(right)
        .ok_or(AuthorityCodecError::Invalid("encoded bytes exceed limit"))?;
    if size > MAX_AUTHORITY_BYTES {
        return Err(AuthorityCodecError::Invalid("encoded bytes exceed limit"));
    }
    Ok(size)
}

fn evidence_wire_size(evidence: &SweepEvidence<'_>) -> Result<usize, AuthorityCodecError> {
    if evidence.completed_sweeps.len() > 2 {
        return Err(AuthorityCodecError::Invalid("invalid scope evidence"));
    }
    let mut size = cbor_text_size(evidence.observed_sweep.len())?;
    size = checked_size_add(size, cbor_array_size(evidence.completed_sweeps.len())?)?;
    for sweep in &evidence.completed_sweeps {
        size = checked_size_add(size, cbor_text_size(sweep.len())?)?;
    }
    checked_size_add(size, cbor_uint_size(u64::from(evidence.missing_complete)))
}

fn scope_account<'a>(accounts: &[&'a str], scope: u32) -> Option<&'a str> {
    accounts.get(usize::try_from(scope).ok()?).copied()
}

pub(crate) fn persisted_scope_identity(bytes: &[u8]) -> Option<(&str, &str)> {
    persisted_scope_operation_identity(bytes).map(|(account, region, _, _)| (account, region))
}

pub(crate) fn persisted_root_operation_identity(bytes: &[u8]) -> Option<(&str, &str, &str, &str)> {
    let (identity, is_root) = persisted_scope_operation_identity_with_parent(bytes)?;
    is_root.then_some(identity)
}

pub(crate) fn root_operation_identity_matches(
    actual: &(&str, &str, &str, &str),
    expected: &(&str, &str, &str, &str),
) -> bool {
    actual == expected
}

fn persisted_scope_operation_identity(bytes: &[u8]) -> Option<(&str, &str, &str, &str)> {
    persisted_scope_operation_identity_with_parent(bytes).map(|(identity, _)| identity)
}

type ScopeOperationIdentity<'a> = (&'a str, &'a str, &'a str, &'a str);
type PersistedScopeIdentityWithParent<'a> = (ScopeOperationIdentity<'a>, bool);

fn persisted_scope_operation_identity_with_parent(
    bytes: &[u8],
) -> Option<PersistedScopeIdentityWithParent<'_>> {
    use inventory_core::inventory::{AccountId, OperationId, Region, ServiceId};

    let mut cursor = ScopeKeyCursor { bytes, offset: 0 };
    let account = cursor.text().filter(|value| AccountId::is_valid(value))?;
    let region = cursor.text().filter(|value| Region::is_valid(value))?;
    let service = cursor.text().filter(|value| ServiceId::is_valid(value))?;
    let operation = cursor.text().filter(|value| OperationId::is_valid(value))?;
    let is_root = match cursor.byte() {
        Some(0) => true,
        Some(1) => {
            let valid = cursor.parent_valid(account);
            if !valid {
                return None;
            }
            false
        }
        _ => return None,
    };
    (cursor.finished() || cursor.suffix_valid())
        .then_some(((account, region, service, operation), is_root))
}

pub(crate) fn persisted_scope_account(bytes: &[u8]) -> Option<&str> {
    persisted_scope_identity(bytes).map(|(account, _)| account)
}

struct ScopeKeyCursor<'a> {
    bytes: &'a [u8],
    offset: usize,
}

impl<'a> ScopeKeyCursor<'a> {
    fn byte(&mut self) -> Option<u8> {
        let byte = *self.bytes.get(self.offset)?;
        self.offset = self.offset.checked_add(1)?;
        Some(byte)
    }

    fn take(&mut self, length: usize) -> Option<&'a [u8]> {
        let end = self.offset.checked_add(length)?;
        let bytes = self.bytes.get(self.offset..end)?;
        self.offset = end;
        Some(bytes)
    }

    fn text(&mut self) -> Option<&'a str> {
        let length = u32::from_be_bytes([self.byte()?, self.byte()?, self.byte()?, self.byte()?]);
        let converted_length = usize::try_from(length).ok()?;
        std::str::from_utf8(self.take(converted_length)?).ok()
    }

    fn parent_valid(&mut self, account: &str) -> bool {
        use inventory_core::inventory::{Kind, Region, ResourceId};

        self.text() == Some(account)
            && self.text().is_some_and(Region::is_valid)
            && self.text().is_some_and(Kind::is_valid)
            && self.text().is_some_and(ResourceId::is_valid)
    }

    fn suffix_valid(&mut self) -> bool {
        if self.byte() != Some(1) {
            return false;
        }
        let Some(branch) = self.text() else {
            return false;
        };
        if branch.len() > 64
            || !branch
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
        {
            return false;
        }
        let populated = match self.byte() {
            Some(0) => !branch.is_empty(),
            Some(1) => self.take(32).is_some(),
            _ => false,
        };
        populated && self.finished()
    }

    fn finished(&self) -> bool {
        self.offset == self.bytes.len()
    }
}

fn decode_parent_link(
    decoder: &mut Decoder<'_>,
    scope_count: u32,
) -> Result<ParentLink, AuthorityCodecError> {
    read_array(decoder, 2)?;
    let link = ParentLink {
        parent_scope: decoder.u32()?,
        child_scope: decoder.u32()?,
    };
    decision::parent_link_wire_transition(link, scope_count).ok_or(AuthorityCodecError::Invalid(
        "parent link scope index out of range",
    ))
}

fn decode_scope<'a>(decoder: &mut Decoder<'a>) -> Result<AuthorityScope<'a>, AuthorityCodecError> {
    read_array(decoder, 4)?;
    let key = decoder.bytes()?;
    if key.is_empty() || key.len() > MAX_SCOPE_BYTES {
        return Err(AuthorityCodecError::Invalid("invalid scope evidence"));
    }
    let sweeps = read_rows(decoder, MAX_SCOPE_SWEEPS, 9, SweepOutcome::decode)?;
    let members = read_rows(decoder, MAX_SCOPE_MEMBERS, 9, ScopeMember::decode)?;
    Ok(AuthorityScope {
        key,
        sweeps,
        members,
        retired_members: read_rows(decoder, MAX_SCOPE_MEMBERS, 9, ScopeMember::decode)?,
    })
}

fn read_rows<'a, T>(
    decoder: &mut Decoder<'a>,
    maximum: usize,
    minimum_row_bytes: usize,
    mut decode: impl FnMut(&mut Decoder<'a>) -> Result<T, AuthorityCodecError>,
) -> Result<Vec<T>, AuthorityCodecError> {
    let count = read_count(decoder, maximum)?;
    let remaining = decoder.input().len().saturating_sub(decoder.position());
    if count.saturating_mul(minimum_row_bytes) > remaining {
        return Err(AuthorityCodecError::Cbor);
    }
    let mut rows = Vec::new();
    rows.try_reserve_exact(count)
        .map_err(|_| AuthorityCodecError::Invalid("row allocation failed"))?;
    for _ in 0..count {
        rows.push(decode(decoder)?);
    }
    Ok(rows)
}

fn unique<T: Ord>(
    keys: impl ExactSizeIterator<Item = T> + Clone,
) -> Result<(), AuthorityCodecError> {
    if keys.clone().is_sorted_by(|a, b| a < b) {
        return Ok(());
    }
    let mut sorted = Vec::new();
    sorted
        .try_reserve_exact(keys.len())
        .map_err(|_| AuthorityCodecError::Invalid("index allocation failed"))?;
    sorted.extend(keys);
    sorted.sort_unstable();
    if sorted
        .windows(2)
        .any(|pair| matches!(pair, [a, b] if a == b))
    {
        return Err(AuthorityCodecError::Invalid("duplicate authority key"));
    }
    Ok(())
}

fn read_count(decoder: &mut Decoder<'_>, maximum: usize) -> Result<usize, AuthorityCodecError> {
    let count = decoder
        .array()?
        .ok_or(AuthorityCodecError::Invalid("indefinite array"))?;
    let converted_count = usize::try_from(count)
        .map_err(|_| AuthorityCodecError::Invalid("array count exceeds platform limit"))?;
    if converted_count > maximum {
        return Err(AuthorityCodecError::Invalid("array count exceeds limit"));
    }
    Ok(converted_count)
}

fn read_array(decoder: &mut Decoder<'_>, expected: u64) -> Result<(), AuthorityCodecError> {
    match decoder.array()? {
        Some(count) if count == expected => Ok(()),
        _ => Err(AuthorityCodecError::Invalid("unexpected array shape")),
    }
}

impl From<minicbor::encode::Error<AuthorityCodecError>> for AuthorityCodecError {
    fn from(error: minicbor::encode::Error<Self>) -> Self {
        match error.into_write() {
            Some(present_error) => present_error,
            None => Self::Invalid("CBOR encoding failed"),
        }
    }
}

#[cfg(kani)]
mod proofs;

#[cfg(test)]
mod resource_identity_cases {
    use super::restore::{AuthoritySlot, restore_into};
    use super::*;

    fn native_snapshot() -> AuthoritySnapshot<'static> {
        let scopes = [
            b"\0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x02s3\0\0\0\x04List\0".as_slice(),
            b"\0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x02s3\0\0\0\x06Lookup\0".as_slice(),
        ]
        .into_iter()
        .map(|key| AuthorityScope {
            key,
            sweeps: vec![SweepOutcome {
                sweep_id: "seen",
                sequence: 1,
                outcome: RecordOutcome::Failed,
                authority_complete: false,
                selected_prefixes: Vec::new(),
                generation: 1,
                authority_generation: 1,
            }],
            members: Vec::new(),
            retired_members: Vec::new(),
        })
        .collect();
        let retirement_members = [(0, 0, "alpha"), (1, 0, "alpha"), (1, 1, "bravo")]
            .into_iter()
            .map(|(scope, resource, id)| ResourceScope {
                scope,
                resource,
                last_seen: 1,
                evidence: SweepEvidence {
                    observed_sweep: "seen",
                    completed_sweeps: Vec::new(),
                    missing_complete: 0,
                },
                edge_retirement: None,
                parent_identity: Some(ParentResourceIdentity {
                    account: "123456789012",
                    region: "global",
                    kind: "AWS::S3::Bucket",
                    id,
                }),
            })
            .collect();
        AuthoritySnapshot {
            resource_count: 2,
            scopes,
            parent_links: Vec::new(),
            retirement_members,
        }
    }

    #[test]
    fn restore_binds_native_identity_keys_ordinals_and_accounts_without_edges()
    -> Result<(), AuthorityCodecError> {
        let expected = native_snapshot();
        let valid = expected.encode()?;
        let mutations: [(&[u8], &[u8]); 3] = [
            (b"\x65alpha", b"\x65other"),
            (b"\x65bravo", b"\x65alpha"),
            (
                b"\x6c123456789012\x66global\x6fAWS::S3::Bucket\x65bravo",
                b"\x6c123456789013\x66global\x6fAWS::S3::Bucket\x65bravo",
            ),
        ];
        for (original, replacement) in mutations {
            let mut invalid = valid.clone();
            let start = valid
                .windows(original.len())
                .position(|field| field == original)
                .ok_or(AuthorityCodecError::Invalid("fixture identity not found"))?;
            let end = start
                .checked_add(replacement.len())
                .ok_or(AuthorityCodecError::Invalid("fixture offset overflow"))?;
            invalid
                .get_mut(start..end)
                .ok_or(AuthorityCodecError::Invalid("fixture identity not found"))?
                .copy_from_slice(replacement);

            let mut slot = AuthoritySlot::default();
            restore_into(&valid, &mut slot)?;
            assert_eq!(slot.as_ref(), Some(&expected));
            assert_eq!(
                restore_into(&invalid, &mut slot),
                Err(AuthorityCodecError::Invalid(
                    "invalid resource scope evidence"
                ))
            );
            assert_eq!(slot.as_ref(), Some(&expected));
            restore_into(&valid, &mut slot)?;
            assert_eq!(slot.as_ref(), Some(&expected));
        }
        Ok(())
    }
}

#[cfg(any(test, kani))]
mod membership_lifetime_cases {
    use super::*;

    fn fixture(
        activation: &'static str,
        archived: bool,
        reobserved: bool,
    ) -> AuthoritySnapshot<'static> {
        let sweep = |sweep_id, sequence, complete| SweepOutcome {
            sweep_id,
            sequence,
            outcome: if complete {
                RecordOutcome::Complete
            } else {
                RecordOutcome::Failed
            },
            authority_complete: complete,
            selected_prefixes: if complete { vec!["p"] } else { Vec::new() },
            generation: 1,
            authority_generation: 1,
        };
        let alternative = ScopeMember {
            child_scope: 1,
            member_id: "alternative",
            activated_sweep: activation,
            evidence: SweepEvidence {
                observed_sweep: "refresh",
                completed_sweeps: if archived {
                    vec!["after", "final"]
                } else {
                    Vec::new()
                },
                missing_complete: if archived { 2 } else { 0 },
            },
        };
        let mut parent = AuthorityScope {
            key: b"\0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x02s3\0\0\0\x04List\0",
            sweeps: vec![
                sweep("after", 8, true),
                sweep("final", 9, true),
                sweep("seen", 4, false),
                sweep("drain", 6, true),
                sweep("refresh", 7, true),
                sweep("first", 5, true),
            ],
            members: Vec::new(),
            retired_members: vec![ScopeMember {
                child_scope: 1,
                member_id: "target",
                activated_sweep: "seen",
                evidence: SweepEvidence {
                    observed_sweep: "seen",
                    completed_sweeps: vec!["first", "drain"],
                    missing_complete: 2,
                },
            }],
        };
        if archived {
            parent.retired_members.push(alternative);
        } else {
            parent.members.push(alternative);
        }
        AuthoritySnapshot {
            resource_count: 1,
            scopes: vec![
                parent,
                AuthorityScope {
                    key: b"\0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x03ec2\0\0\0\x08Describe\0",
                    sweeps: vec![
                        sweep("restored", 10, false),
                        sweep("refresh", 7, false),
                        sweep("seen", 4, false),
                    ],
                    members: Vec::new(),
                    retired_members: Vec::new(),
                },
            ],
            parent_links: vec![ParentLink {
                parent_scope: 0,
                child_scope: 1,
            }],
            retirement_members: vec![ResourceScope {
                scope: 1,
                resource: 0,
                last_seen: if reobserved { 10 } else { 4 },
                edge_retirement: None,
                parent_identity: None,
                evidence: SweepEvidence {
                    observed_sweep: if reobserved { "restored" } else { "seen" },
                    completed_sweeps: vec!["drain"],
                    missing_complete: if reobserved { 0 } else { 2 },
                },
            }],
        }
    }

    const INVALID_RESOURCE: AuthorityCodecError =
        AuthorityCodecError::Invalid("invalid resource scope evidence");

    #[cfg(test)]
    #[test]
    fn inherited_drain_uses_live_and_archived_activations_not_latest_observations()
    -> Result<(), AuthorityCodecError> {
        for archived in [false, true] {
            for reobserved in [false, true] {
                let admitted = fixture("refresh", archived, reobserved);
                let encoded = admitted.encode()?;
                assert_eq!(AuthoritySnapshot::decode(&encoded)?, admitted);
                for activation in ["seen", "drain"] {
                    assert_eq!(
                        fixture(activation, archived, reobserved).encode(),
                        Err(INVALID_RESOURCE)
                    );
                }
            }
        }
        Ok(())
    }

    #[cfg(test)]
    #[test]
    fn native_identity_does_not_replace_current_or_archived_membership_links()
    -> Result<(), AuthorityCodecError> {
        for archived in [false, true] {
            let mut snapshot = fixture("refresh", archived, true);
            let row = snapshot
                .retirement_members
                .first_mut()
                .ok_or(INVALID_RESOURCE)?;
            row.evidence.completed_sweeps.clear();
            row.evidence.missing_complete = 0;
            row.parent_identity = Some(ParentResourceIdentity {
                account: "123456789012",
                region: "global",
                kind: "AWS::EC2::Instance",
                id: "child",
            });
            let image = snapshot.encode()?;
            assert_eq!(AuthoritySnapshot::decode(&image)?, snapshot);

            snapshot.parent_links.clear();
            let reason = if archived {
                "invalid drained membership"
            } else {
                "invalid scope evidence"
            };
            assert_eq!(
                snapshot.validate(),
                Err(AuthorityCodecError::Invalid(reason))
            );
        }
        Ok(())
    }

    #[cfg(test)]
    #[test]
    fn reobservation_before_the_final_archived_drain_cannot_restore_a_live_row()
    -> Result<(), AuthorityCodecError> {
        let mut snapshot = fixture("refresh", true, true);
        let row = snapshot
            .retirement_members
            .first_mut()
            .ok_or(INVALID_RESOURCE)?;
        row.evidence.observed_sweep = "refresh";
        row.last_seen = 7;
        assert_eq!(snapshot.validate(), Err(INVALID_RESOURCE));
        Ok(())
    }

    #[test]
    fn sweep_sequence_conflicts_are_not_resolved_by_wire_position() {
        let invalid = || AuthorityCodecError::Invalid("inconsistent sweep sequence");
        let mut id_conflict = fixture("refresh", false, true);
        if let Some(sweep) = id_conflict
            .scopes
            .get_mut(1)
            .and_then(|scope| scope.sweeps.first_mut())
        {
            sweep.sequence = 9;
        }
        assert_eq!(id_conflict.validate(), Err(invalid()));

        let mut sequence_conflict = fixture("refresh", false, true);
        if let Some(scope) = sequence_conflict.scopes.get_mut(1) {
            scope.sweeps.push(SweepOutcome {
                sweep_id: "distinct-sweep",
                sequence: 6,
                outcome: RecordOutcome::Failed,
                authority_complete: false,
                selected_prefixes: Vec::new(),
                generation: 1,
                authority_generation: 1,
            });
        }
        assert_eq!(sequence_conflict.validate(), Err(invalid()));
    }

    #[cfg(kani)]
    #[kani::proof]
    #[kani::unwind(64)]
    fn production_inherited_drain_uses_lifetime_for_live_and_archived_memberships() {
        let archived: bool = kani::any();
        let reobserved: bool = kani::any();
        let activation: [bool; 2] = kani::any();
        let id = match activation {
            [false, false] => "seen",
            [false, true] => "first",
            [true, false] => "drain",
            [true, true] => "refresh",
        };
        let decision = fixture(id, archived, reobserved).validate();
        assert_eq!(
            decision,
            if activation == [true, true] {
                Ok(())
            } else {
                Err(INVALID_RESOURCE)
            }
        );
        kani::cover!(archived && reobserved && activation == [false, false] && decision.is_err());
        kani::cover!(!archived && reobserved && activation == [true, false] && decision.is_err());
        kani::cover!(archived && !reobserved && activation == [false, true] && decision.is_err());
        kani::cover!(archived && reobserved && decision.is_ok());
        kani::cover!(!archived && !reobserved && decision.is_ok());
    }
}
