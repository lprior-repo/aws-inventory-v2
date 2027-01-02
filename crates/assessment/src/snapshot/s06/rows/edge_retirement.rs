use super::{
    AuthorityWriter, Error, MembershipInterval, ResourceScope, RetirementIndex, SweepIndex,
};
use crate::snapshot::codec::resource_key_valid;
use crate::snapshot::s06::{
    AuthorityScope, AuthoritySnapshot, MAX_SCOPE_BYTES, MAX_SCOPES, ScopeKeyCursor,
    cbor_array_size, cbor_text_size, cbor_uint_size, checked_size_add,
};
use inventory_core::inventory::ResourceKey;
use minicbor::{Decoder, Encoder};

const INVALID_RESOURCE_EVIDENCE: Error = Error::Invalid("invalid resource scope evidence");
const _: () = assert!(MAX_SCOPES <= 64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ParentResourceIdentity<'a> {
    pub account: &'a str,
    pub region: &'a str,
    pub kind: &'a str,
    pub id: &'a str,
}

impl<'a> ParentResourceIdentity<'a> {
    pub(super) fn wire_size(&self) -> Result<usize, Error> {
        if !resource_key_valid(self.account, self.region, self.kind, self.id) {
            return Err(INVALID_RESOURCE_EVIDENCE);
        }
        self.fields()
            .into_iter()
            .try_fold(cbor_array_size(4)?, |size, field| {
                checked_size_add(size, cbor_text_size(field.len())?)
            })
    }

    pub(super) fn encode(&self, out: &mut Encoder<AuthorityWriter>) -> Result<(), Error> {
        out.array(4)?;
        for field in self.fields() {
            out.str(field)?;
        }
        Ok(())
    }

    pub(in crate::snapshot::s06) fn decode(input: &mut Decoder<'a>) -> Result<Self, Error> {
        if input.array()? != Some(4) {
            return Err(Error::Invalid("unexpected array shape"));
        }
        Ok(Self {
            account: input.str()?,
            region: input.str()?,
            kind: input.str()?,
            id: input.str()?,
        })
    }

    fn fields(&self) -> [&'a str; 4] {
        [self.account, self.region, self.kind, self.id]
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EdgeRetirement<'a> {
    pub parent_scope: u32,
    pub parent_region: &'a str,
    pub parent_kind: &'a str,
    pub parent_id: &'a str,
    pub parent_observed_sweep: &'a str,
    pub parent_first_miss: &'a str,
    pub owner_census: EdgeOwnerCensus<'a>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EdgeOwnerCensus<'a> {
    pub parent_account: &'a str,
    pub parent_region: &'a str,
    pub parent_kind: &'a str,
    pub parent_id: &'a str,
    pub drain_sweep: &'a str,
    pub parent_resource: u32,
    pub child_scope: u32,
    pub child_resource: u32,
    pub parent_source_count: u32,
    pub live_alternate_owners: u32,
    pub complete_at_drain: bool,
}

impl<'a> EdgeOwnerCensus<'a> {
    fn texts(&self) -> [&'a str; 5] {
        [
            self.parent_account,
            self.parent_region,
            self.parent_kind,
            self.parent_id,
            self.drain_sweep,
        ]
    }

    fn counts_and_indices(&self) -> [u32; 5] {
        [
            self.parent_resource,
            self.child_scope,
            self.child_resource,
            self.parent_source_count,
            self.live_alternate_owners,
        ]
    }

    fn wire_size(&self) -> Result<usize, Error> {
        let size = checked_size_add(cbor_array_size(11)?, 1)?;
        let inner_size = self
            .counts_and_indices()
            .into_iter()
            .try_fold(size, |item_size, value| {
                checked_size_add(item_size, cbor_uint_size(u64::from(value)))
            })?;
        self.texts()
            .into_iter()
            .try_fold(inner_size, |item_size, field| {
                checked_size_add(item_size, cbor_text_size(field.len())?)
            })
    }

    fn encode(&self, out: &mut Encoder<AuthorityWriter>) -> Result<(), Error> {
        out.array(11)?;
        for value in self.texts() {
            out.str(value)?;
        }
        for value in self.counts_and_indices() {
            out.u32(value)?;
        }
        out.bool(self.complete_at_drain)?;
        Ok(())
    }

    fn decode(input: &mut Decoder<'a>) -> Result<Self, Error> {
        if input.array()? != Some(11) {
            return Err(Error::Invalid("unexpected array shape"));
        }
        Ok(Self {
            parent_account: input.str()?,
            parent_region: input.str()?,
            parent_kind: input.str()?,
            parent_id: input.str()?,
            drain_sweep: input.str()?,
            parent_resource: input.u32()?,
            child_scope: input.u32()?,
            child_resource: input.u32()?,
            parent_source_count: input.u32()?,
            live_alternate_owners: input.u32()?,
            complete_at_drain: input.bool()?,
        })
    }

    fn admits(
        &self,
        row: &ResourceScope<'_>,
        edge: &EdgeRetirement<'_>,
        parent: &ParentResourceIdentity<'_>,
        sweep: &str,
    ) -> bool {
        self.complete_at_drain
            && self.texts() == [parent.account, parent.region, parent.kind, parent.id, sweep]
            && [edge.parent_region, edge.parent_kind, edge.parent_id]
                == [parent.region, parent.kind, parent.id]
            && self.child_scope == row.scope
            && self.child_resource == row.resource
            && self.parent_resource != row.resource
            && self.parent_source_count != 0
            && self.live_alternate_owners == 0
    }
}

impl<'a> EdgeRetirement<'a> {
    pub(super) fn wire_size(&self) -> Result<usize, Error> {
        let size = checked_size_add(
            cbor_array_size(7)?,
            cbor_uint_size(u64::from(self.parent_scope)),
        )?;
        let resolved_size = checked_size_add(size, self.owner_census.wire_size()?)?;
        self.text_fields()
            .into_iter()
            .try_fold(resolved_size, |item_size, field| {
                checked_size_add(item_size, cbor_text_size(field.len())?)
            })
    }

    fn text_fields(&self) -> [&'a str; 5] {
        [
            self.parent_region,
            self.parent_kind,
            self.parent_id,
            self.parent_observed_sweep,
            self.parent_first_miss,
        ]
    }

    pub(super) fn encode(&self, out: &mut Encoder<AuthorityWriter>) -> Result<(), Error> {
        out.array(7)?;
        out.u32(self.parent_scope)?;
        for field in self.text_fields() {
            out.str(field)?;
        }
        self.owner_census.encode(out)
    }

    pub(in crate::snapshot::s06) fn decode(input: &mut Decoder<'a>) -> Result<Self, Error> {
        if input.array()? != Some(7) {
            return Err(Error::Invalid("unexpected array shape"));
        }
        Ok(Self {
            parent_scope: input.u32()?,
            parent_region: input.str()?,
            parent_kind: input.str()?,
            parent_id: input.str()?,
            parent_observed_sweep: input.str()?,
            parent_first_miss: input.str()?,
            owner_census: EdgeOwnerCensus::decode(input)?,
        })
    }

    fn names_retired_source(&self, source: &Source<'_>, drain: u64) -> bool {
        source.row.evidence.observed_sweep == self.parent_observed_sweep
            && source.chronology.as_ref().is_some_and(|history| {
                history.retired == Some(drain)
                    && history.named_first_miss == Some(self.parent_first_miss)
            })
    }
}

struct MembershipLifetime<'a> {
    key: ((u32, &'a str), u64),
    prefix_end: Option<u64>,
}

impl<'a> MembershipLifetime<'a> {
    fn index(
        scopes: &[AuthorityScope<'a>],
        indices: &[SweepIndex<'_>],
    ) -> Result<Vec<Self>, Error> {
        let mut entries = Vec::new();
        for (scope, index) in scopes.iter().zip(indices) {
            entries
                .try_reserve(
                    scope
                        .members
                        .len()
                        .saturating_add(scope.retired_members.len()),
                )
                .map_err(|_| Error::Invalid("index allocation failed"))?;
            for member in scope.members.iter().chain(&scope.retired_members) {
                let start = index
                    .sequence(member.activated_sweep)
                    .ok_or(INVALID_RESOURCE_EVIDENCE)?;
                entries.push(Self {
                    key: ((member.child_scope, member.member_id), start),
                    prefix_end: member.retirement(index)?.map(|(_, end)| end),
                });
            }
        }
        entries.sort_unstable_by_key(|entry| entry.key);
        for child in entries.chunk_by_mut(|a, b| a.key.0 == b.key.0) {
            let mut latest = Some(0_u64);
            for entry in child {
                latest = latest.zip(entry.prefix_end).map(|(a, b)| a.max(b));
                entry.prefix_end = latest;
            }
        }
        Ok(entries)
    }

    fn any_live(entries: &[Self], scope: u32, member: &str, drain: u64) -> bool {
        let owner = (scope, member);
        let end = entries.partition_point(|entry| entry.key <= (owner, drain));
        let Some(entry) = entries.get(..end).and_then(|prefix| prefix.last()) else {
            return false;
        };
        entry.key.0 == owner && entry.prefix_end.is_none_or(|item_end| drain < item_end)
    }
}

struct ScopeContext<'a> {
    account: &'a str,
    parent: Option<ParentResourceIdentity<'a>>,
    parent_resource: Option<u32>,
    parent_bit: u64,
}

impl<'a> ScopeContext<'a> {
    fn parse(key: &'a [u8]) -> Option<Self> {
        let mut cursor = ScopeKeyCursor {
            bytes: key,
            offset: 0,
        };
        let account = cursor.text()?;
        cursor.text()?;
        cursor.text()?;
        cursor.text()?;
        let parent = match cursor.byte()? {
            0 => None,
            1 if cursor.text()? == account => Some(ParentResourceIdentity {
                account,
                region: cursor.text()?,
                kind: cursor.text()?,
                id: cursor.text()?,
            }),
            _ => return None,
        };
        Some(Self {
            account,
            parent,
            parent_resource: None,
            parent_bit: 0,
        })
    }

    fn resolve_parents(scopes: &mut [Option<Self>; MAX_SCOPES], sources: &[Source<'a>]) {
        let mut parents: [_; MAX_SCOPES] =
            std::array::from_fn(|ordinal| Some((scopes.get(ordinal)?.as_ref()?.parent?, ordinal)));
        parents.sort_unstable();
        let mut named = sources
            .iter()
            .filter_map(|source| Some((source.row.parent_identity.as_ref()?, source.row.resource)))
            .peekable();
        for group in parents.chunk_by(|a, b| a.map(|entry| entry.0) == b.map(|entry| entry.0)) {
            let Some((parent, ordinal)) = group.first().copied().flatten() else {
                continue;
            };
            while let Some((_, _)) = named.next_if(|(identity, _)| *identity < &parent) {}
            let resource = named.next_if(|(identity, _)| *identity == &parent);
            let bit = u32::try_from(ordinal)
                .ok()
                .and_then(|item_ordinal| 1_u64.checked_shl(item_ordinal));
            let Some(((_, present_resource), present_bit)) = resource.zip(bit) else {
                continue;
            };
            Self::apply_parent_resolution(scopes, group, present_resource, present_bit);
        }
    }

    fn apply_parent_resolution(
        scopes: &mut [Option<Self>; MAX_SCOPES],
        group: &[Option<(ParentResourceIdentity<'_>, usize)>],
        present_resource: u32,
        present_bit: u64,
    ) {
        for &(_, current_ordinal) in group.iter().flatten() {
            if let Some(Some(scope)) = scopes.get_mut(current_ordinal) {
                scope.parent_resource = Some(present_resource);
                scope.parent_bit = present_bit;
            }
        }
    }
}

pub(super) struct EdgeRetirementIndex<'a, 'i> {
    indices: &'i [SweepIndex<'a>],
    links: &'i [(u32, u32)],
    scopes: [Option<ScopeContext<'a>>; MAX_SCOPES],
    memberships: Vec<MembershipLifetime<'a>>,
    sources: Vec<Source<'a>>,
}

fn validate_identity_order(sources: &[Source<'_>]) -> Result<(), Error> {
    let named = sources
        .iter()
        .filter_map(|source| Some((source.row.resource, source.row.parent_identity.as_ref()?)));
    named
        .is_sorted_by(|(left, a), (right, b)| if left == right { a == b } else { a < b })
        .then_some(())
        .ok_or(INVALID_RESOURCE_EVIDENCE)
}

impl<'a> AuthoritySnapshot<'a> {
    pub fn decode_native(
        bytes: &'a [u8],
        resources: &[ResourceKey],
        sources: &[(u32, &[u8])],
    ) -> Result<Self, Error> {
        let snapshot = Self::decode(bytes)?;
        snapshot.validate_native_table(resources, sources)?;
        Ok(snapshot)
    }

    pub fn validate_native(
        &self,
        resources: &[ResourceKey],
        sources: &[(u32, &[u8])],
    ) -> Result<(), Error> {
        self.validate()?;
        self.validate_native_table(resources, sources)
    }

    fn validate_native_table(
        &self,
        resources: &[ResourceKey],
        sources: &[(u32, &[u8])],
    ) -> Result<(), Error> {
        if u32::try_from(resources.len()) != Ok(self.resource_count)
            || sources.len() != self.retirement_members.len()
            || !resources.is_sorted_by(|a, b| a < b)
            || sources.iter().any(|(_, key)| key.len() > MAX_SCOPE_BYTES)
            || !sources.is_sorted_by(|a, b| a < b)
        {
            return Err(INVALID_RESOURCE_EVIDENCE);
        }
        self.retirement_members.iter().try_for_each(|row| {
            let ordinal = usize::try_from(row.resource).map_err(|_| INVALID_RESOURCE_EVIDENCE)?;
            let scope = usize::try_from(row.scope).map_err(|_| INVALID_RESOURCE_EVIDENCE)?;
            let key = resources.get(ordinal).ok_or(INVALID_RESOURCE_EVIDENCE)?;
            let source = self.scopes.get(scope).ok_or(INVALID_RESOURCE_EVIDENCE)?.key;
            let account = key.account.as_str();
            let mut cursor = ScopeKeyCursor {
                bytes: source,
                offset: 0,
            };
            let fields = [
                account,
                key.region.as_str(),
                key.kind.as_str(),
                key.id.as_str(),
            ];
            if cursor.text() != Some(account)
                || row
                    .parent_identity
                    .is_some_and(|named| named.fields() != fields)
                || sources.binary_search(&(row.resource, source)).is_err()
            {
                return Err(INVALID_RESOURCE_EVIDENCE);
            }
            Ok(())
        })
    }
}

struct Source<'a> {
    row: &'a ResourceScope<'a>,
    chronology: Option<SourceChronology<'a>>,
}

impl Source<'_> {
    fn key(&self) -> (u32, u32) {
        (self.row.resource, self.row.scope)
    }

    fn closed_for_parent_census(&self, drain: u64) -> bool {
        self.chronology
            .as_ref()
            .and_then(|history| history.retired)
            .is_some_and(|cut| cut < drain || (cut == drain && self.row.edge_retirement.is_none()))
    }
}

pub(super) struct InheritedDrains(Vec<(u32, u64)>);

impl InheritedDrains {
    pub(super) fn index(
        alternatives: &[MembershipInterval],
        retired: &[(u32, &str, u64)],
    ) -> Result<Self, Error> {
        let mut drains = Vec::new();
        for &(scope, _, drain) in retired {
            if !MembershipInterval::any_live(alternatives, scope, drain) {
                drains
                    .try_reserve(1)
                    .map_err(|_| Error::Invalid("index allocation failed"))?;
                drains.push((scope, drain));
            }
        }
        drains.sort_unstable();
        Ok(Self(drains))
    }

    pub(super) fn first_after(&self, scope: u32, seen: u64) -> Option<u64> {
        let next = self.0.partition_point(|&key| key <= (scope, seen));
        let &(child, drain) = self.0.get(next)?;
        (child == scope).then_some(drain)
    }
}

struct SourceChronology<'a> {
    seen: u64,
    retired: Option<u64>,
    named_first_miss: Option<&'a str>,
}

impl<'a> SourceChronology<'a> {
    fn new(
        row: &ResourceScope<'a>,
        index: &SweepIndex<'_>,
        inherited: Option<&RetirementIndex<'_>>,
        drains: &InheritedDrains,
        native: &[u64],
    ) -> Option<Self> {
        let evidence = &row.evidence;
        let seen = index.observation_sequence(evidence.observed_sweep)?;
        let (retired, named_first_miss) = match evidence.missing_complete {
            0 | 1 if row.valid_without_edge(index, inherited, native) => (None, None),
            2 => {
                let (recorded, first) =
                    Self::recorded_retirement(row, index, inherited, seen, native)?;
                match drains.first_after(row.scope, seen) {
                    Some(drain) if drain < recorded => (Some(drain), None),
                    _ => (Some(recorded), Some(first)),
                }
            }
            _ => return None,
        };
        Some(Self {
            seen,
            retired,
            named_first_miss,
        })
    }

    fn edge_cut(
        row: &ResourceScope<'a>,
        edge: &EdgeRetirement<'_>,
        index: &SweepIndex<'_>,
    ) -> Option<(Self, u64)> {
        let drain = edge.owner_census.drain_sweep;
        let seen = index.observation_sequence(row.evidence.observed_sweep)?;
        let outcome = index.outcome(drain)?;
        let cut = outcome.sequence;
        let first_native = index
            .sweeps
            .iter()
            .filter(|sweep| {
                sweep.sequence > seen && sweep.is_authoritative_completion(sweep.sweep_id)
            })
            .min_by_key(|sweep| sweep.sequence)?;
        let latest = index
            .sweeps
            .iter()
            .filter(|sweep| {
                sweep.sequence > cut && sweep.is_authoritative_completion(sweep.sweep_id)
            })
            .max_by_key(|sweep| sweep.sequence);
        let completion_matches = match row.evidence.completed_sweeps.as_slice() {
            [first] => *first == drain && latest.is_none(),
            [first, last] => {
                *first == drain
                    && latest.is_some_and(|sweep| *last == sweep.sweep_id)
                    && row.evidence.valid_for(index, seen, 0)
            }
            _ => false,
        };
        (row.evidence.missing_complete == 2
            && seen < cut
            && outcome.is_authoritative_completion(drain)
            && first_native.sweep_id == drain
            && completion_matches)
            .then_some((
                Self {
                    seen,
                    retired: Some(cut),
                    named_first_miss: None,
                },
                cut,
            ))
    }

    fn recorded_retirement(
        row: &ResourceScope<'a>,
        index: &SweepIndex<'_>,
        inherited: Option<&RetirementIndex<'_>>,
        seen: u64,
        native: &[u64],
    ) -> Option<(u64, &'a str)> {
        let evidence = &row.evidence;
        let (last, earlier) = evidence.completed_sweeps.split_last()?;
        if let Some(memberships) = inherited
            && let &[first] = earlier
            && memberships.inherited_drain_then_native(row, index, &(first, last), seen)
        {
            let drain = memberships.completion(row.scope, first)?;
            let first_native = native.partition_point(|&cut| cut <= drain);
            if native.get(first_native).copied() != index.sequence(last) {
                return None;
            }
            return Some((drain, ""));
        }
        let recorded = if evidence.valid_for(index, seen, 0) {
            index.sequence(last)?
        } else {
            let memberships = inherited?;
            if !memberships.permits(row, index, seen, native) {
                return None;
            }
            memberships.completion(row.scope, last)?
        };
        let Some(&first) = earlier.first() else {
            return Some((recorded, ""));
        };
        let second = if evidence.valid_for(index, seen, 0) {
            let first_native = native.partition_point(|&cut| cut <= seen);
            let first_cut = *native.get(first_native)?;
            if index.sequence(first) != Some(first_cut) {
                return None;
            }
            first_native
                .checked_add(1)
                .and_then(|ordinal| native.get(ordinal))
                .copied()
        } else {
            index
                .outcome(first)
                .filter(|outcome| outcome.is_authoritative_completion(first))
                .and_then(|outcome| {
                    native.get(native.partition_point(|&cut| cut <= outcome.sequence))
                })
                .copied()
        };
        Some((second.map_or(recorded, |cut| cut.min(recorded)), first))
    }

    fn live_at(&self, drain: u64) -> bool {
        self.seen <= drain && self.retired.is_none_or(|when| drain < when)
    }
}

pub(super) fn native_sequences<'i>(
    cache: &'i mut Option<Vec<u64>>,
    index: &SweepIndex<'_>,
    row: &ResourceScope<'_>,
) -> Result<&'i [u64], Error> {
    if row.evidence.missing_complete != 2
        || !matches!(row.evidence.completed_sweeps.as_slice(), [_, _])
    {
        return Ok(&[]);
    }
    match cache {
        Some(sequences) => Ok(sequences),
        vacant => {
            let mut sequences = Vec::new();
            for sweep in index
                .sweeps
                .iter()
                .filter(|sweep| sweep.is_authoritative_completion(sweep.sweep_id))
            {
                sequences
                    .try_reserve(1)
                    .map_err(|_| Error::Invalid("index allocation failed"))?;
                sequences.push(sweep.sequence);
            }
            sequences.sort_unstable();
            Ok(vacant.insert(sequences))
        }
    }
}

impl<'a, 'i> EdgeRetirementIndex<'a, 'i> {
    pub(super) fn new(
        snapshot: &'a AuthoritySnapshot<'a>,
        indices: &'i [SweepIndex<'a>],
        links: &'i [(u32, u32)],
        inherited: Option<&RetirementIndex<'_>>,
    ) -> Result<Self, Error> {
        let mut sources = Vec::new();
        sources
            .try_reserve_exact(snapshot.retirement_members.len())
            .map_err(|_| Error::Invalid("index allocation failed"))?;
        let rows = &snapshot.retirement_members;
        let has_edges = rows.iter().any(|row| row.edge_retirement.is_some());
        sources.extend(rows.iter().map(|row| Source {
            row,
            chronology: None,
        }));
        sources.sort_unstable_by_key(Source::key);
        if sources
            .array_windows::<2>()
            .any(|[a, b]| a.key() == b.key())
        {
            return Err(Error::Invalid("duplicate authority key"));
        }
        validate_identity_order(&sources)?;
        let mut scopes = [const { None }; MAX_SCOPES];
        let memberships = if has_edges {
            for (entry, scope) in scopes.iter_mut().zip(&snapshot.scopes) {
                *entry = Some(ScopeContext::parse(scope.key).ok_or(INVALID_RESOURCE_EVIDENCE)?);
            }
            ScopeContext::resolve_parents(&mut scopes, &sources);
            MembershipLifetime::index(&snapshot.scopes, indices)?
        } else {
            Vec::new()
        };
        let mut index = Self {
            indices,
            links,
            scopes,
            memberships,
            sources,
        };
        if has_edges {
            index.verify_edges(inherited)?;
        }
        Ok(index)
    }

    fn verify_edges(&mut self, inherited: Option<&RetirementIndex<'_>>) -> Result<(), Error> {
        let empty = InheritedDrains(Vec::new());
        let drains = inherited.map_or(&empty, |index| &index.drains);
        let mut native = [const { None }; MAX_SCOPES];
        let mut pending = Vec::new();
        for (ordinal, source) in self.sources.iter_mut().enumerate() {
            let row = source.row;
            if row.parent_identity.is_none() && row.edge_retirement.is_none() {
                continue;
            }
            let scope = usize::try_from(row.scope).map_err(|_| INVALID_RESOURCE_EVIDENCE)?;
            let index = self.indices.get(scope).ok_or(INVALID_RESOURCE_EVIDENCE)?;
            if let Some(edge) = row.edge_retirement.as_ref() {
                let (history, cut) = SourceChronology::edge_cut(row, edge, index)
                    .ok_or(INVALID_RESOURCE_EVIDENCE)?;
                source.chronology = Some(history);
                pending
                    .try_reserve(1)
                    .map_err(|_| Error::Invalid("index allocation failed"))?;
                pending.push((cut, ordinal));
            } else {
                let cache = native.get_mut(scope).ok_or(INVALID_RESOURCE_EVIDENCE)?;
                let resolved_native = native_sequences(cache, index, row)?;
                source.chronology =
                    SourceChronology::new(row, index, inherited, drains, resolved_native);
            }
        }
        pending.sort_unstable();
        for (cut, ordinal) in pending {
            let row = self
                .sources
                .get(ordinal)
                .ok_or(INVALID_RESOURCE_EVIDENCE)?
                .row;
            let (Some(edge), Some(sweep)) = (
                row.edge_retirement.as_ref(),
                row.evidence.completed_sweeps.first(),
            ) else {
                return Err(INVALID_RESOURCE_EVIDENCE);
            };
            if !self.proven_edge(row, edge, sweep, cut) {
                return Err(INVALID_RESOURCE_EVIDENCE);
            }
        }
        Ok(())
    }

    pub(super) fn permits(
        &self,
        row: &ResourceScope<'_>,
        _child: &SweepIndex<'_>,
        edge: &EdgeRetirement<'_>,
    ) -> bool {
        self.sources
            .binary_search_by_key(&(row.resource, row.scope), Source::key)
            .ok()
            .and_then(|ordinal| self.sources.get(ordinal))
            .is_some_and(|source| {
                std::ptr::eq(source.row, row)
                    && source
                        .row
                        .edge_retirement
                        .as_ref()
                        .is_some_and(|verified| std::ptr::eq(verified, edge))
            })
    }

    fn proven_edge(
        &self,
        row: &ResourceScope<'_>,
        edge: &EdgeRetirement<'_>,
        sweep: &str,
        drain: u64,
    ) -> bool {
        if self
            .links
            .binary_search(&(edge.parent_scope, row.scope))
            .is_err()
        {
            return false;
        }
        let Some((scope, _)) = self.scope(row.scope) else {
            return false;
        };
        let (Some(parent), Some(child)) = (&scope.parent, &row.parent_identity) else {
            return false;
        };
        child.account == scope.account
            && edge.owner_census.admits(row, edge, parent, sweep)
            && !MembershipLifetime::any_live(&self.memberships, row.scope, child.id, drain)
            && self.parent_retired(edge, parent, drain)
            && self.survived(row.resource, child, sweep, drain)
    }

    fn resource_sources(&self, resource: u32) -> Option<&[Source<'a>]> {
        let start = self
            .sources
            .partition_point(|source| source.row.resource < resource);
        let end = self
            .sources
            .partition_point(|source| source.row.resource <= resource);
        self.sources.get(start..end)
    }

    fn parent_retired(
        &self,
        edge: &EdgeRetirement<'_>,
        identity: &ParentResourceIdentity<'_>,
        drain: u64,
    ) -> bool {
        let census = &edge.owner_census;
        let Some(sources) = self.resource_sources(census.parent_resource) else {
            return false;
        };
        if u32::try_from(sources.len()) != Ok(census.parent_source_count) {
            return false;
        }
        let named = sources
            .binary_search_by_key(&edge.parent_scope, |source| source.row.scope)
            .ok()
            .and_then(|index| sources.get(index));
        named.is_some_and(|source| edge.names_retired_source(source, drain))
            && sources.iter().all(|source| {
                source.closed_for_parent_census(drain)
                    && source.row.parent_identity.as_ref() == Some(identity)
                    && self
                        .scope(source.row.scope)
                        .is_some_and(|(scope, _)| scope.account == identity.account)
            })
    }

    fn survived(
        &self,
        resource: u32,
        identity: &ParentResourceIdentity<'_>,
        sweep: &str,
        drain: u64,
    ) -> bool {
        let mut pending = 0_u64;
        if self.survival_step((resource, identity), sweep, drain, &mut pending) {
            return true;
        }
        let mut visited = 0_u64;
        for _ in 0..MAX_SCOPES {
            let next = (pending & !visited).trailing_zeros();
            let Some(bit) = 1_u64.checked_shl(next) else {
                break;
            };
            visited |= bit;
            if let Some((scope, _)) = self.scope(next)
                && let Some((parent_resource, parent)) =
                    scope.parent_resource.zip(scope.parent.as_ref())
                && parent_resource != resource
                && self.survival_step((parent_resource, parent), sweep, drain, &mut pending)
            {
                return true;
            }
        }
        false
    }

    fn survival_step(
        &self,
        (resource, identity): (u32, &ParentResourceIdentity<'_>),
        sweep: &str,
        drain: u64,
        pending: &mut u64,
    ) -> bool {
        let Some(sources) = self.resource_sources(resource) else {
            return false;
        };
        sources.iter().any(|source| {
            let Some(((scope, index), history)) =
                self.scope(source.row.scope).zip(source.chronology.as_ref())
            else {
                return false;
            };
            if source.row.parent_identity.as_ref() != Some(identity)
                || scope.account != identity.account
                || !history.live_at(drain)
            {
                return false;
            }
            if history.seen == drain
                || !index
                    .outcome(sweep)
                    .is_some_and(|outcome| outcome.is_authoritative_completion(sweep))
            {
                return true;
            }
            if source.row.evidence.completed_sweeps.first().copied() != Some(sweep) {
                return false;
            }
            if scope.parent.is_none() {
                return true;
            }
            *pending |= scope.parent_bit;
            false
        })
    }

    fn scope(&self, scope: u32) -> Option<(&ScopeContext<'a>, &SweepIndex<'a>)> {
        let converted_scope = usize::try_from(scope).ok()?;
        Some((
            self.scopes.get(converted_scope)?.as_ref()?,
            self.indices.get(converted_scope)?,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::{
        EdgeOwnerCensus, EdgeRetirement, INVALID_RESOURCE_EVIDENCE as INVALID,
        ParentResourceIdentity,
    };
    use crate::snapshot::s06::restore::{AuthoritySlot, restore_into};
    use crate::snapshot::s06::{
        AuthorityCodecError, AuthorityScope, AuthoritySnapshot, ParentLink, RecordOutcome,
        ResourceScope, SweepEvidence, SweepOutcome,
    };
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

    mod history;

    const PARENT: &[u8] = b"\0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x02s3\0\0\0\x04List\0";
    const CHILD: &[u8] =
        b"\0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x02s3\0\0\0\x08Describe\x01\
        \0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x0fAWS::S3::Bucket\0\0\0\x06parent\
        \x01\0\0\0\0\x01abcdefghijklmnopqrstuvwxABCDEFGH";
    const OTHER: &[u8] = b"\0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x02s3\0\0\0\x06Lookup\0";
    const OTHER_CHILD: &[u8] =
        b"\0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x02s3\0\0\0\x06Lookup\x01\
        \0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x0fAWS::S3::Bucket\0\0\0\x06second\
        \x01\0\0\0\0\x01abcdefghijklmnopqrstuvwxABCDEFGH";
    const FOREIGN: &[u8] = b"\0\0\0\x0c123456789013\0\0\0\x06global\0\0\0\x02s3\0\0\0\x06Lookup\0";

    fn sweep(id: &'static str, sequence: u64) -> SweepOutcome<'static> {
        SweepOutcome {
            sweep_id: id,
            sequence,
            outcome: RecordOutcome::Complete,
            authority_complete: true,
            selected_prefixes: vec!["p"],
            generation: 1,
            authority_generation: 1,
        }
    }

    fn scope(key: &'static [u8], sweeps: Vec<SweepOutcome<'static>>) -> AuthorityScope<'static> {
        AuthorityScope {
            key,
            sweeps,
            members: Vec::new(),
            retired_members: Vec::new(),
        }
    }

    fn identity(id: &'static str) -> ParentResourceIdentity<'static> {
        ParentResourceIdentity {
            account: "123456789012",
            region: "global",
            kind: "AWS::S3::Bucket",
            id,
        }
    }

    fn retired_parent(resource: u32, id: &'static str) -> ResourceScope<'static> {
        ResourceScope {
            scope: 0,
            resource,
            last_seen: 3,
            evidence: SweepEvidence {
                observed_sweep: "seen",
                completed_sweeps: vec!["first", "cut"],
                missing_complete: 2,
            },
            edge_retirement: None,
            parent_identity: Some(identity(id)),
        }
    }

    fn detached_child(
        scope: u32,
        parent_resource: u32,
        parent_id: &'static str,
    ) -> ResourceScope<'static> {
        ResourceScope {
            scope,
            resource: 0,
            last_seen: 3,
            evidence: SweepEvidence {
                observed_sweep: "seen",
                completed_sweeps: vec!["cut"],
                missing_complete: 2,
            },
            edge_retirement: Some(EdgeRetirement {
                parent_scope: 0,
                parent_region: "global",
                parent_kind: "AWS::S3::Bucket",
                parent_id,
                parent_observed_sweep: "seen",
                parent_first_miss: "first",
                owner_census: EdgeOwnerCensus {
                    parent_account: "123456789012",
                    parent_region: "global",
                    parent_kind: "AWS::S3::Bucket",
                    parent_id,
                    drain_sweep: "cut",
                    parent_resource,
                    child_scope: scope,
                    child_resource: 0,
                    parent_source_count: 1,
                    live_alternate_owners: 0,
                    complete_at_drain: true,
                },
            }),
            parent_identity: Some(identity("child")),
        }
    }

    fn observed(sweep: &'static str) -> SweepEvidence<'static> {
        SweepEvidence {
            observed_sweep: sweep,
            completed_sweeps: Vec::new(),
            missing_complete: 0,
        }
    }

    fn fixture() -> AuthoritySnapshot<'static> {
        AuthoritySnapshot {
            resource_count: 3,
            scopes: vec![
                scope(
                    PARENT,
                    vec![sweep("seen", 1), sweep("first", 2), sweep("cut", 3)],
                ),
                scope(CHILD, vec![sweep("seen", 1), sweep("cut", 3)]),
                scope(OTHER, vec![sweep("cut", 3), sweep("later", 4)]),
            ],
            parent_links: vec![ParentLink {
                parent_scope: 0,
                child_scope: 1,
            }],
            retirement_members: vec![
                retired_parent(1, "parent"),
                detached_child(1, 1, "parent"),
                ResourceScope {
                    scope: 2,
                    resource: 0,
                    last_seen: 3,
                    evidence: observed("cut"),
                    edge_retirement: None,
                    parent_identity: Some(identity("child")),
                },
            ],
        }
    }

    fn fixture_edge<'a>(
        snapshot: &'a mut AuthoritySnapshot<'static>,
    ) -> Result<&'a mut EdgeRetirement<'static>, AuthorityCodecError> {
        let row = snapshot.retirement_members.get_mut(1).ok_or(INVALID)?;
        row.edge_retirement.as_mut().ok_or(INVALID)
    }

    fn replace<const N: usize>(
        bytes: &mut [u8],
        original: &[u8; N],
        new: &[u8; N],
    ) -> Result<(), AuthorityCodecError> {
        let offset = bytes.windows(N).position(|window| window == original);
        let start = offset.ok_or(INVALID)?;
        let field = bytes
            .get_mut(start..)
            .and_then(|tail| tail.first_chunk_mut::<N>());
        *field.ok_or(INVALID)? = *new;
        Ok(())
    }

    #[test]
    fn surviving_child_restores_with_one_native_completion() -> Result<(), AuthorityCodecError> {
        let expected = fixture();
        let image = expected.encode()?;
        let mut invalid = expected.encode()?;
        replace(
            &mut invalid,
            b"\x66parent\x64seen\x65first",
            b"\x66absent\x64seen\x65first",
        )?;

        let mut slot = AuthoritySlot::default();
        restore_into(&image, &mut slot)?;
        assert_eq!(slot.as_ref(), Some(&expected));
        assert_eq!(restore_into(&invalid, &mut slot), Err(INVALID));
        assert_eq!(slot.as_ref(), Some(&expected));
        restore_into(&image, &mut slot)?;
        assert_eq!(slot.as_ref(), Some(&expected));
        Ok(())
    }

    #[test]
    fn singleton_requires_edge_and_same_account_survivor() -> Result<(), AuthorityCodecError> {
        let mut snapshot = fixture();
        let detached = snapshot.retirement_members.get_mut(1).ok_or(INVALID)?;
        let edge = detached.edge_retirement.take();
        assert_eq!(snapshot.validate(), Err(INVALID));
        let resolved_detached = snapshot.retirement_members.get_mut(1).ok_or(INVALID)?;
        resolved_detached.evidence.missing_complete = 1;
        assert_eq!(snapshot.validate(), Ok(()));
        let [_, next_detached, survivor] = snapshot.retirement_members.as_mut_slice() else {
            return Err(INVALID);
        };
        next_detached.evidence.missing_complete = 2;
        next_detached.edge_retirement = edge;
        survivor.resource = 2;
        survivor.parent_identity = Some(identity("sibling"));
        assert_eq!(snapshot.validate(), Err(INVALID));
        let resolved_survivor = snapshot.retirement_members.last_mut().ok_or(INVALID)?;
        resolved_survivor.resource = 0;
        resolved_survivor.parent_identity = Some(identity("child"));
        resolved_survivor.evidence.observed_sweep = "later";
        assert_eq!(snapshot.validate(), Err(INVALID));
        let surviving_member = snapshot.retirement_members.last_mut().ok_or(INVALID)?;
        surviving_member.evidence.observed_sweep = "cut";
        snapshot.scopes.last_mut().ok_or(INVALID)?.key = FOREIGN;
        assert_eq!(snapshot.validate(), Err(INVALID));
        Ok(())
    }

    #[test]
    fn restore_checks_named_parent_and_exclusive_ownership() -> Result<(), AuthorityCodecError> {
        let snapshot = fixture();
        let image = snapshot.encode()?;
        let original = b"\x66parent\x63cut\x01\x01\x00\x01\x00\xf5";
        for replacement in [
            b"\x66second\x63cut\x01\x01\x00\x01\x00\xf5",
            b"\x66parent\x63old\x01\x01\x00\x01\x00\xf5",
            b"\x66parent\x63cut\x02\x01\x00\x01\x00\xf5",
            b"\x66parent\x63cut\x01\x01\x02\x01\x00\xf5",
            b"\x66parent\x63cut\x01\x01\x00\x02\x00\xf5",
            b"\x66parent\x63cut\x01\x01\x00\x01\x01\xf5",
            b"\x66parent\x63cut\x01\x01\x00\x01\x00\xf4",
        ] {
            let mut bad = snapshot.encode()?;
            replace(&mut bad, original, replacement)?;
            let mut slot = AuthoritySlot::default();
            restore_into(&image, &mut slot)?;
            assert_eq!(restore_into(&bad, &mut slot), Err(INVALID));
            assert_eq!(slot.as_ref(), Some(&snapshot));
        }
        Ok(())
    }

    #[test]
    fn restore_uses_the_original_native_cut_after_the_latest_completion_advances()
    -> Result<(), AuthorityCodecError> {
        let mut snapshot = fixture();
        let [root, child, alternate] = snapshot.scopes.as_mut_slice() else {
            return Err(INVALID);
        };
        root.sweeps.last_mut().ok_or(INVALID)?.sequence = 4;
        root.sweeps.push(sweep("latest", 5));
        child.sweeps.last_mut().ok_or(INVALID)?.sequence = 4;
        child.sweeps.push(sweep("latest", 5));
        alternate.sweeps = vec![
            sweep("latest", 5),
            SweepOutcome {
                outcome: RecordOutcome::Partial,
                authority_complete: false,
                ..sweep("early", 3)
            },
            sweep("seen", 1),
            sweep("first", 2),
        ];
        let [parent, detached, survivor] = snapshot.retirement_members.as_mut_slice() else {
            return Err(INVALID);
        };
        detached.evidence.completed_sweeps = vec!["cut", "latest"];
        for source in [parent, survivor] {
            source.evidence = SweepEvidence {
                observed_sweep: "seen",
                completed_sweeps: vec!["first", "latest"],
                missing_complete: 2,
            };
        }
        let image = snapshot.encode()?;
        let mut invalid = image.clone();
        replace(
            &mut invalid,
            b"\x87\x65early\x01\xf4\x81\x61p\x01\x01\x03",
            b"\x87\x65early\x00\xf5\x81\x61p\x01\x01\x03",
        )?;
        let mut slot = AuthoritySlot::default();
        restore_into(&image, &mut slot)?;
        assert_eq!(slot.as_ref(), Some(&snapshot));
        assert_eq!(restore_into(&invalid, &mut slot), Err(INVALID));
        assert_eq!(slot.as_ref(), Some(&snapshot));

        let resolved_detached = snapshot.retirement_members.get_mut(1).ok_or(INVALID)?;
        resolved_detached
            .edge_retirement
            .as_mut()
            .ok_or(INVALID)?
            .owner_census
            .drain_sweep = "latest";
        assert_eq!(snapshot.validate(), Err(INVALID));
        let detached_member = snapshot.retirement_members.get_mut(1).ok_or(INVALID)?;
        detached_member
            .edge_retirement
            .as_mut()
            .ok_or(INVALID)?
            .owner_census
            .drain_sweep = "cut";
        detached_member.evidence.completed_sweeps = vec!["cut"];
        assert_eq!(snapshot.validate(), Err(INVALID));
        let resolved_snapshot = snapshot.retirement_members.get_mut(1).ok_or(INVALID)?;
        resolved_snapshot.evidence.completed_sweeps = vec!["cut", "latest"];
        snapshot
            .scopes
            .get_mut(1)
            .ok_or(INVALID)?
            .sweeps
            .push(sweep("newest", 6));
        assert_eq!(snapshot.validate(), Err(INVALID));
        snapshot.scopes.get_mut(1).ok_or(INVALID)?.sweeps.pop();

        let early = snapshot.scopes.get_mut(2).ok_or(INVALID)?;
        *early
            .sweeps
            .iter_mut()
            .find(|sweep| sweep.sweep_id == "early")
            .ok_or(INVALID)? = sweep("early", 3);
        snapshot
            .retirement_members
            .get_mut(2)
            .ok_or(INVALID)?
            .evidence
            .completed_sweeps = vec!["early", "latest"];
        assert_eq!(snapshot.validate(), Err(INVALID));
        Ok(())
    }

    #[test]
    fn native_restore_derives_first_two_misses_from_observed_history()
    -> Result<(), AuthorityCodecError> {
        let mut snapshot = fixture();
        let [root, child, alternate] = snapshot.scopes.as_mut_slice() else {
            return Err(INVALID);
        };
        root.sweeps.last_mut().ok_or(INVALID)?.sequence = 4;
        root.sweeps.push(sweep("latest", 5));
        child.sweeps.last_mut().ok_or(INVALID)?.sequence = 4;
        child.sweeps.push(sweep("latest", 5));
        alternate.sweeps = vec![
            sweep("latest", 5),
            SweepOutcome {
                outcome: RecordOutcome::Partial,
                authority_complete: false,
                ..sweep("early", 3)
            },
            sweep("seen", 1),
            sweep("first", 2),
        ];
        let [parent, detached, survivor] = snapshot.retirement_members.as_mut_slice() else {
            return Err(INVALID);
        };
        detached.evidence.completed_sweeps = vec!["cut", "latest"];
        for source in [parent, survivor] {
            source.evidence = SweepEvidence {
                observed_sweep: "seen",
                completed_sweeps: vec!["first", "latest"],
                missing_complete: 2,
            };
        }
        let key = |id: &str| -> Result<_, AuthorityCodecError> {
            Ok(ResourceKey {
                account: AccountId::parse("123456789012").map_err(|_| INVALID)?,
                region: Region::Global,
                kind: Kind::parse("AWS::S3::Bucket").map_err(|_| INVALID)?,
                id: ResourceId::parse(id).map_err(|_| INVALID)?,
            })
        };
        let resources = [key("child")?, key("parent")?, key("second")?];
        let sources = [(0, OTHER), (0, CHILD), (1, PARENT)];
        let image = snapshot.encode()?;
        assert_eq!(
            AuthoritySnapshot::decode_native(&image, &resources, &sources)?,
            snapshot,
        );

        *snapshot
            .scopes
            .get_mut(2)
            .ok_or(INVALID)?
            .sweeps
            .iter_mut()
            .find(|sweep| sweep.sweep_id == "early")
            .ok_or(INVALID)? = sweep("early", 3);
        snapshot
            .retirement_members
            .get_mut(2)
            .ok_or(INVALID)?
            .evidence
            .completed_sweeps = vec!["early", "latest"];
        assert_eq!(snapshot.validate_native(&resources, &sources), Err(INVALID));
        Ok(())
    }

    #[test]
    fn staggered_edges_restore_in_both_row_orders_but_cannot_support_a_peer_at_the_same_cut()
    -> Result<(), AuthorityCodecError> {
        let mut snapshot = fixture();
        snapshot
            .scopes
            .first_mut()
            .ok_or(INVALID)?
            .sweeps
            .push(sweep("between", 4));
        *snapshot.scopes.get_mut(2).ok_or(INVALID)? =
            scope(OTHER_CHILD, vec![sweep("cut", 3), sweep("later", 5)]);
        snapshot.scopes.push(scope(
            OTHER,
            vec![sweep("seen", 1), sweep("first", 2), sweep("later", 5)],
        ));
        snapshot.parent_links.push(ParentLink {
            parent_scope: 3,
            child_scope: 2,
        });
        let mut relay = detached_child(2, 2, "second");
        relay.evidence.observed_sweep = "cut";
        relay.evidence.completed_sweeps = vec!["later"];
        let edge = relay.edge_retirement.as_mut().ok_or(INVALID)?;
        edge.parent_scope = 3;
        edge.owner_census.drain_sweep = "later";
        *snapshot.retirement_members.last_mut().ok_or(INVALID)? = relay;
        let mut second = retired_parent(2, "second");
        second.scope = 3;
        second.evidence.completed_sweeps = vec!["first", "later"];
        snapshot.retirement_members.push(second);
        snapshot.retirement_members.push(ResourceScope {
            scope: 0,
            resource: 0,
            last_seen: 4,
            evidence: observed("between"),
            edge_retirement: None,
            parent_identity: Some(identity("child")),
        });

        for _ in 0..2 {
            let image = snapshot.encode()?;
            let mut invalid = image.clone();
            let mut slot = AuthoritySlot::default();
            replace(
                &mut invalid,
                b"\x66second\x65later\x02\x02\x00\x01\x00\xf5",
                b"\x66second\x65later\x02\x02\x00\x01\x00\xf4",
            )?;
            restore_into(&image, &mut slot)?;
            assert_eq!(slot.as_ref(), Some(&snapshot));
            assert_eq!(restore_into(&invalid, &mut slot), Err(INVALID));
            assert_eq!(slot.as_ref(), Some(&snapshot));
            snapshot.retirement_members.reverse();
        }

        let [_, _, next_relay, next_second, _] = snapshot.retirement_members.as_mut_slice() else {
            return Err(INVALID);
        };
        snapshot
            .scopes
            .get_mut(2)
            .ok_or(INVALID)?
            .sweeps
            .push(sweep("seen", 1));
        snapshot
            .scopes
            .get_mut(3)
            .ok_or(INVALID)?
            .sweeps
            .push(sweep("cut", 3));
        next_relay.evidence.observed_sweep = "seen";
        next_relay.evidence.completed_sweeps = vec!["cut"];
        next_relay
            .edge_retirement
            .as_mut()
            .ok_or(INVALID)?
            .owner_census
            .drain_sweep = "cut";
        next_second.evidence.completed_sweeps = vec!["first", "cut"];
        assert_eq!(snapshot.encode(), Err(INVALID));
        Ok(())
    }

    #[test]
    fn restore_rejects_aliased_parent_with_same_history() -> Result<(), AuthorityCodecError> {
        let mut snapshot = fixture();
        snapshot
            .retirement_members
            .push(retired_parent(2, "second"));
        for add_second_edge in [false, true] {
            if add_second_edge {
                snapshot
                    .scopes
                    .push(scope(OTHER_CHILD, vec![sweep("seen", 1), sweep("cut", 3)]));
                snapshot.parent_links.push(ParentLink {
                    parent_scope: 0,
                    child_scope: 3,
                });
                snapshot
                    .retirement_members
                    .push(detached_child(3, 2, "second"));
            }
            let image = snapshot.encode()?;
            let mut aliased = image.clone();
            replace(
                &mut aliased,
                b"\x66parent\x63cut\x01\x01\x00\x01\x00\xf5",
                b"\x66parent\x63cut\x02\x01\x00\x01\x00\xf5",
            )?;
            let mut slot = AuthoritySlot::default();
            restore_into(&image, &mut slot)?;
            assert_eq!(slot.as_ref(), Some(&snapshot));
            assert_eq!(restore_into(&aliased, &mut slot), Err(INVALID));
            assert_eq!(slot.as_ref(), Some(&snapshot));
        }
        Ok(())
    }

    fn inherited_retirement_row(first: &'static str, last: &'static str) -> ResourceScope<'static> {
        ResourceScope {
            scope: 2,
            resource: 0,
            last_seen: 1,
            evidence: SweepEvidence {
                observed_sweep: "seen",
                completed_sweeps: vec![first, last],
                missing_complete: 2,
            },
            edge_retirement: None,
            parent_identity: None,
        }
    }

    fn recorded_retirement<'a>(
        row: &ResourceScope<'a>,
        index: &super::SweepIndex<'_>,
        inherited: &super::RetirementIndex<'_>,
        native: &[u64],
    ) -> Option<(u64, &'a str)> {
        super::SourceChronology::recorded_retirement(row, index, Some(inherited), 1, native)
    }

    #[test]
    fn inherited_retirement_uses_first_native_completion_after_handoff()
    -> Result<(), AuthorityCodecError> {
        let inherited = super::RetirementIndex {
            alternatives: Vec::new(),
            retired: vec![(2, "first", 3), (2, "mid", 2)],
            history: Vec::new(),
            drains: super::InheritedDrains(Vec::new()),
        };
        let sweeps = [sweep("seen", 1), sweep("first", 3), sweep("last", 4)];
        let index = super::SweepIndex::new(&sweeps)?;
        let native = [3, 4];
        let mut row = inherited_retirement_row("mid", "first");

        assert_eq!(
            recorded_retirement(&row, &index, &inherited, &native),
            Some((2, ""))
        );
        row.evidence.completed_sweeps = vec!["mid", "last"];
        assert_eq!(recorded_retirement(&row, &index, &inherited, &native), None);
        Ok(())
    }

    #[test]
    fn inherited_retirement_ignores_native_completions_before_handoff()
    -> Result<(), AuthorityCodecError> {
        let inherited = super::RetirementIndex {
            alternatives: Vec::new(),
            retired: vec![(2, "handoff", 3)],
            history: Vec::new(),
            drains: super::InheritedDrains(Vec::new()),
        };
        let sweeps = [
            sweep("seen", 1),
            sweep("pre", 2),
            sweep("first", 4),
            sweep("last", 5),
        ];
        let index = super::SweepIndex::new(&sweeps)?;
        let native = [2, 4, 5];
        let mut row = inherited_retirement_row("handoff", "first");

        assert_eq!(
            recorded_retirement(&row, &index, &inherited, &native),
            Some((3, ""))
        );
        row.evidence.completed_sweeps = vec!["handoff", "last"];
        assert_eq!(recorded_retirement(&row, &index, &inherited, &native), None);
        Ok(())
    }
}
