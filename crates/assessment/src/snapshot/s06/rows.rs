use super::{
    AuthorityCodecError as Error, AuthoritySnapshot, AuthorityWriter, MAX_AUTHORITY_PREFIXES,
    MAX_SCOPES, RecordOutcome, decision, encode_error, outcome_code,
};
use minicbor::{Decoder, Encoder};

mod edge_retirement;

use edge_retirement::EdgeRetirementIndex;
pub use edge_retirement::{EdgeOwnerCensus, EdgeRetirement, ParentResourceIdentity};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SweepEvidence<'a> {
    pub observed_sweep: &'a str,
    pub completed_sweeps: Vec<&'a str>,
    pub missing_complete: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SweepOutcome<'a> {
    pub sweep_id: &'a str,
    pub sequence: u64,
    pub outcome: RecordOutcome,
    pub authority_complete: bool,
    pub selected_prefixes: Vec<&'a str>,
    pub generation: u64,
    pub authority_generation: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScopeMember<'a> {
    pub child_scope: u32,
    pub member_id: &'a str,
    pub activated_sweep: &'a str,
    pub evidence: SweepEvidence<'a>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceScope<'a> {
    pub scope: u32,
    pub resource: u32,
    pub last_seen: i64,
    pub evidence: SweepEvidence<'a>,
    pub edge_retirement: Option<EdgeRetirement<'a>>,
    pub parent_identity: Option<ParentResourceIdentity<'a>>,
}

fn sweep_valid(id: &str) -> bool {
    !id.is_empty() && id.len() <= 128 && !id.bytes().any(|byte| byte.is_ascii_control())
}

impl<'a> SweepOutcome<'a> {
    pub(super) fn valid(&self) -> bool {
        sweep_valid(self.sweep_id)
            && self.selected_prefixes.iter().all(|prefix| {
                !prefix.is_empty()
                    && prefix.len() <= super::MAX_PREFIX_BYTES
                    && !prefix.chars().any(char::is_control)
            })
            && decision::sweep_authority_valid(
                outcome_code(self.outcome),
                self.authority_complete,
                !self.selected_prefixes.is_empty(),
                self.generation,
                self.authority_generation,
            )
    }

    pub(super) fn is_authoritative_completion(&self, sweep_id: &str) -> bool {
        self.sweep_id == sweep_id
            && self.outcome == RecordOutcome::Complete
            && self.authority_complete
            && self
                .selected_prefixes
                .iter()
                .any(|prefix| !prefix.is_empty())
            && self.generation == self.authority_generation
    }

    pub(super) fn encode(&self, out: &mut Encoder<AuthorityWriter>) -> Result<(), Error> {
        out.array(7).map_err(encode_error)?;
        out.str(self.sweep_id).map_err(encode_error)?;
        out.u8(outcome_code(self.outcome)).map_err(encode_error)?;
        out.bool(self.authority_complete).map_err(encode_error)?;
        let count = u64::try_from(self.selected_prefixes.len())
            .map_err(|_| Error::Invalid("array count exceeds CBOR limit"))?;
        out.array(count).map_err(encode_error)?;
        self.selected_prefixes.iter().try_for_each(|prefix| {
            out.str(prefix).map_err(encode_error)?;
            Ok::<(), Error>(())
        })?;
        out.u64(self.generation).map_err(encode_error)?;
        out.u64(self.authority_generation).map_err(encode_error)?;
        out.u64(self.sequence).map_err(encode_error)?;
        Ok(())
    }

    pub(super) fn decode(input: &mut Decoder<'a>) -> Result<Self, Error> {
        match input.array()? {
            Some(7) => {}
            _ => return Err(Error::Invalid("unexpected array shape")),
        }
        let sweep_id = input.str()?;
        let outcome = super::decode_outcome_record(input)?;
        let authority_complete = input.bool()?;
        let prefix_count = input.array()?.ok_or(Error::Invalid("indefinite array"))?;
        let prefix_count = usize::try_from(prefix_count)
            .map_err(|_| Error::Invalid("array count exceeds platform limit"))?;
        if prefix_count > MAX_AUTHORITY_PREFIXES
            || prefix_count > input.input().len().saturating_sub(input.position())
        {
            return Err(Error::Invalid("array count exceeds limit"));
        }
        let mut selected_prefixes = Vec::new();
        selected_prefixes
            .try_reserve_exact(prefix_count)
            .map_err(|_| Error::Invalid("row allocation failed"))?;
        for _ in 0..prefix_count {
            selected_prefixes.push(input.str()?);
        }
        Ok(Self {
            sweep_id,
            outcome,
            authority_complete,
            selected_prefixes,
            generation: input.u64()?,
            authority_generation: input.u64()?,
            sequence: input.u64()?,
        })
    }
}

pub(super) struct SweepIndex<'a> {
    sweeps: &'a [SweepOutcome<'a>],
    by_id: Vec<(&'a str, usize)>,
}

impl<'a> SweepIndex<'a> {
    pub(super) fn new(sweeps: &'a [SweepOutcome<'a>]) -> Result<Self, Error> {
        let mut by_id = Vec::new();
        if !sweeps.is_sorted_by(|a, b| a.sweep_id < b.sweep_id) {
            by_id
                .try_reserve_exact(sweeps.len())
                .map_err(|_| Error::Invalid("index allocation failed"))?;
            by_id.extend(
                sweeps
                    .iter()
                    .enumerate()
                    .map(|(ordinal, sweep)| (sweep.sweep_id, ordinal)),
            );
            by_id.sort_unstable_by_key(|entry| entry.0);
            if by_id
                .windows(2)
                .any(|pair| matches!(pair, [a, b] if a.0 == b.0))
            {
                return Err(Error::Invalid("duplicate authority key"));
            }
        }
        Ok(Self { sweeps, by_id })
    }

    fn outcome(&self, id: &str) -> Option<&SweepOutcome<'a>> {
        self.sweeps.get(self.ordinal(id)?)
    }

    fn sequence(&self, id: &str) -> Option<u64> {
        Some(self.outcome(id)?.sequence)
    }

    fn observation_sequence(&self, id: &str) -> Option<u64> {
        let sweep = self.outcome(id)?;
        decision::observation_allowed(outcome_code(sweep.outcome)).then_some(sweep.sequence)
    }

    fn ordinal(&self, id: &str) -> Option<usize> {
        if self.by_id.is_empty() {
            return self
                .sweeps
                .binary_search_by_key(&id, |sweep| sweep.sweep_id)
                .ok();
        }
        let entry = self.by_id.binary_search_by_key(&id, |entry| entry.0).ok()?;
        self.by_id.get(entry).map(|entry| entry.1)
    }
}

pub(super) fn validate_chronology(indices: &[SweepIndex<'_>]) -> Result<(), Error> {
    let invalid = Error::Invalid("inconsistent sweep sequence");
    match indices {
        [] => return Ok(()),
        [index] if index.sweeps.is_sorted_by(|a, b| a.sequence < b.sequence) => return Ok(()),
        _ => {}
    }
    let mut ordered = Vec::new();
    for index in indices {
        ordered
            .try_reserve(index.sweeps.len())
            .map_err(|_| Error::Invalid("index allocation failed"))?;
        ordered.extend(
            index
                .sweeps
                .iter()
                .map(|sweep| (sweep.sweep_id, sweep.sequence)),
        );
    }
    ordered.sort_unstable();
    if ordered
        .array_windows::<2>()
        .any(|[a, b]| a.0 == b.0 && a.1 != b.1)
    {
        return Err(invalid);
    }
    ordered.dedup();
    ordered.dedup_by_key(|entry| entry.0);
    ordered.sort_unstable_by_key(|entry| entry.1);
    if ordered
        .array_windows::<2>()
        .any(|[a, b]| a.1 == b.1 && a.0 != b.0)
    {
        return Err(invalid);
    }
    Ok(())
}

pub(super) fn validate_membership_lifetimes(
    scope: &super::AuthorityScope<'_>,
    index: &SweepIndex<'_>,
) -> Result<(), Error> {
    if scope.retired_members.is_empty() {
        return Ok(());
    }
    let mut lifetimes = Vec::new();
    lifetimes
        .try_reserve_exact(
            scope
                .members
                .len()
                .saturating_add(scope.retired_members.len()),
        )
        .map_err(|_| Error::Invalid("index allocation failed"))?;
    let invalid = || Error::Invalid("invalid membership lifetime");
    for member in scope.members.iter().chain(&scope.retired_members) {
        let activated = index.sequence(member.activated_sweep).ok_or_else(invalid)?;
        let closed = member
            .retirement(index)
            .map_err(|_| invalid())?
            .map(|(_, sequence)| sequence);
        lifetimes.push(((member.child_scope, member.member_id), activated, closed));
    }
    lifetimes.sort_unstable_by_key(|&(key, activated, _)| (key, activated));
    if lifetimes.array_windows::<2>().any(|[previous, next]| {
        previous.0 == next.0 && previous.2.is_none_or(|closed| closed >= next.1)
    }) {
        return Err(invalid());
    }
    Ok(())
}

struct MembershipInterval {
    child_scope: u32,
    activated: u64,
    retired: Option<u64>,
    prefix_active: bool,
    prefix_retired: u64,
}

impl MembershipInterval {
    fn any_live(intervals: &[Self], scope: u32, sequence: u64) -> bool {
        let end = intervals.partition_point(|interval| {
            (interval.child_scope, interval.activated) <= (scope, sequence)
        });
        end.checked_sub(1)
            .and_then(|index| intervals.get(index))
            .is_some_and(|interval| {
                decision::active_membership_prefix(
                    interval.child_scope == scope,
                    interval.prefix_active,
                    interval.prefix_retired,
                    sequence,
                )
            })
    }
}

struct RetirementIndex<'a> {
    alternatives: Vec<MembershipInterval>,
    retired: Vec<(u32, &'a str, u64)>,
    history: Vec<(u32, &'a str, &'a str, u64)>,
    drains: edge_retirement::InheritedDrains,
}

fn index_member<'a>(
    member: &ScopeMember<'a>,
    index: &SweepIndex<'_>,
    alternatives: &mut Vec<MembershipInterval>,
    retired: &mut Vec<(u32, &'a str, u64)>,
    history: &mut Vec<(u32, &'a str, &'a str, u64)>,
) -> Result<(), Error> {
    let activated = index
        .sequence(member.activated_sweep)
        .ok_or(Error::Invalid("missing membership activation"))?;
    let retired_at = if let Some(([first, last], sequence)) = member.retirement(index)? {
        let start = index
            .sequence(first)
            .ok_or(Error::Invalid("missing first completion"))?;
        retired
            .try_reserve(1)
            .map_err(|_| Error::Invalid("index allocation failed"))?;
        retired.push((member.child_scope, last, sequence));
        history
            .try_reserve(1)
            .map_err(|_| Error::Invalid("index allocation failed"))?;
        history.push((member.child_scope, last, first, start));
        Some(sequence)
    } else {
        None
    };
    alternatives
        .try_reserve(1)
        .map_err(|_| Error::Invalid("index allocation failed"))?;
    alternatives.push(MembershipInterval {
        child_scope: member.child_scope,
        activated,
        retired: retired_at,
        prefix_active: false,
        prefix_retired: 0,
    });
    Ok(())
}

impl<'a> RetirementIndex<'a> {
    fn new(
        snapshot: &AuthoritySnapshot<'a>,
        indices: &[SweepIndex<'_>],
    ) -> Result<Option<Self>, Error> {
        if snapshot.retirement_members.is_empty()
            || !snapshot.scopes.iter().any(|scope| {
                !scope.retired_members.is_empty()
                    || scope
                        .members
                        .iter()
                        .any(|member| member.evidence.missing_complete == 2)
            })
        {
            return Ok(None);
        }
        let mut alternatives = Vec::new();
        let mut retired = Vec::new();
        let mut history = Vec::new();
        for (scope, index) in snapshot.scopes.iter().zip(indices) {
            for member in scope.members.iter().chain(&scope.retired_members) {
                index_member(member, index, &mut alternatives, &mut retired, &mut history)?;
            }
        }
        alternatives.sort_unstable_by_key(|interval| (interval.child_scope, interval.activated));
        let mut current_scope = None;
        let mut prefix_active = false;
        let mut prefix_retired = 0;
        for interval in &mut alternatives {
            if current_scope != Some(interval.child_scope) {
                current_scope = Some(interval.child_scope);
                prefix_active = false;
                prefix_retired = 0;
            }
            match interval.retired {
                Some(sequence) => prefix_retired = prefix_retired.max(sequence),
                None => prefix_active = true,
            }
            interval.prefix_active = prefix_active;
            interval.prefix_retired = prefix_retired;
        }
        retired.sort_unstable();
        retired.dedup();
        history.sort_unstable();
        history.dedup();
        let drains = edge_retirement::InheritedDrains::index(&alternatives, &retired)?;
        Ok(Some(Self {
            alternatives,
            retired,
            history,
            drains,
        }))
    }

    fn retired_history(&self, scope: u32, first: &str, last: &str, seen: u64, drain: u64) -> bool {
        self.history
            .binary_search_by_key(&(scope, last, first), |row| (row.0, row.1, row.2))
            .ok()
            .and_then(|index| self.history.get(index))
            .is_some_and(|row| seen < row.3 && row.3 < drain)
    }

    fn inherited_drain_allowed(
        &self,
        scope: u32,
        evidence: &SweepEvidence<'_>,
        seen: u64,
        earlier: usize,
        drain: u64,
    ) -> bool {
        let invalidated = MembershipInterval::any_live(&self.alternatives, scope, drain);
        decision::inherited_drain_valid(
            evidence.missing_complete,
            earlier,
            seen,
            drain,
            invalidated,
        )
    }

    fn inherited_drain_then_native(
        &self,
        row: &ResourceScope<'_>,
        child: &SweepIndex<'_>,
        first: &str,
        last: &str,
        seen: u64,
    ) -> bool {
        let Some(drain) = self.completion(row.scope, first) else {
            return false;
        };
        if row.evidence.missing_complete != 2
            || first == last
            || MembershipInterval::any_live(&self.alternatives, row.scope, drain)
            || seen >= drain
        {
            return false;
        }
        let Some(native) = child.outcome(last) else {
            return false;
        };
        if !native.is_authoritative_completion(last) || native.sequence <= drain {
            return false;
        }
        child
            .outcome(first)
            .is_none_or(|coincident| coincident.sequence == drain)
    }

    fn completion(&self, scope: u32, id: &str) -> Option<u64> {
        let index = self
            .retired
            .binary_search_by_key(&(scope, id), |entry| (entry.0, entry.1))
            .ok()?;
        self.retired.get(index).map(|entry| entry.2)
    }

    fn permits(
        &self,
        row: &ResourceScope<'_>,
        child: &SweepIndex<'_>,
        seen: u64,
        native: &[u64],
    ) -> bool {
        let evidence = &row.evidence;
        let Some((last, earlier)) = evidence.completed_sweeps.split_last() else {
            return false;
        };
        if earlier.is_empty()
            && let Some(drain) = self.completion(row.scope, last)
        {
            return self.inherited_drain_allowed(row.scope, evidence, seen, 0, drain);
        }
        match earlier {
            [first] => {
                let later_native = self.completion(row.scope, last).is_some_and(|drain| {
                    self.inherited_drain_allowed(row.scope, evidence, seen, 1, drain)
                        && (child.outcome(first).is_some_and(|sweep| {
                            sweep.is_authoritative_completion(first)
                                && seen < sweep.sequence
                                && sweep.sequence < drain
                        }) || self.retired_history(row.scope, first, last, seen, drain))
                });
                later_native
                    || (self.inherited_drain_then_native(row, child, first, last, seen)
                        && self.completion(row.scope, first).is_some_and(|drain| {
                            let next = native.partition_point(|&cut| cut <= drain);
                            native.get(next).copied() == child.sequence(last)
                        }))
            }
            _ => false,
        }
    }
}

pub(super) fn validate_resource_evidence<'a>(
    snapshot: &'a AuthoritySnapshot<'a>,
    accounts: &[&str],
    indices: &[SweepIndex<'a>],
    links: &[(u32, u32)],
) -> Result<(), Error> {
    const INVALID: Error = Error::Invalid("invalid resource scope evidence");
    let mut identities = None;
    let inherited = RetirementIndex::new(snapshot, indices)?;
    let mut completions = [const { None }; MAX_SCOPES];
    for row in &snapshot.retirement_members {
        let scope = usize::try_from(row.scope).map_err(|_| INVALID)?;
        let sweeps = indices.get(scope).ok_or(INVALID)?;
        if row.last_seen < 0
            || !decision::resource_index_valid(row.resource, snapshot.resource_count)
        {
            return Err(INVALID);
        }
        if let Some(identity) = &row.parent_identity {
            if accounts.get(scope).copied() != Some(identity.account) {
                return Err(INVALID);
            }
            if identities.is_none() {
                identities = Some(EdgeRetirementIndex::new(
                    snapshot,
                    indices,
                    links,
                    inherited.as_ref(),
                )?);
            }
        }
        let valid = if let Some(edge) = &row.edge_retirement {
            identities
                .as_ref()
                .is_some_and(|edges| edges.permits(row, sweeps, edge))
        } else {
            let native = if inherited.is_some() && row.evidence.missing_complete == 2 {
                edge_retirement::native_sequences(
                    completions.get_mut(scope).ok_or(INVALID)?,
                    sweeps,
                    row,
                )?
            } else {
                &[]
            };
            row.valid_without_edge(sweeps, inherited.as_ref(), native)
        };
        if !valid {
            return Err(INVALID);
        }
    }
    if identities.is_some() {
        return Ok(());
    }
    super::unique(
        snapshot
            .retirement_members
            .iter()
            .map(|row| (row.scope, row.resource)),
    )
}

impl<'a> SweepEvidence<'a> {
    fn valid_for(&self, index: &SweepIndex<'_>, observed: u64, earliest: u64) -> bool {
        let mut previous = None;
        let ordered = self.completed_sweeps.iter().all(|completed| {
            let Some(sweep) = index.outcome(completed) else {
                return false;
            };
            let valid = earliest <= sweep.sequence
                && previous.is_none_or(|earlier| earlier < sweep.sequence)
                && decision::completion_order_valid(
                    self.missing_complete,
                    observed,
                    sweep.sequence,
                )
                && sweep.is_authoritative_completion(completed);
            previous = Some(sweep.sequence);
            valid
        });
        decision::miss_evidence_valid(self.missing_complete, self.completed_sweeps.len(), ordered)
    }

    fn encode(&self, out: &mut Encoder<AuthorityWriter>) -> Result<(), Error> {
        out.str(self.observed_sweep).map_err(encode_error)?;
        let count = u64::try_from(self.completed_sweeps.len())
            .map_err(|_| Error::Invalid("array count exceeds CBOR limit"))?;
        out.array(count).map_err(encode_error)?;
        self.completed_sweeps.iter().try_for_each(|sweep| {
            out.str(sweep).map_err(encode_error)?;
            Ok::<(), Error>(())
        })?;
        out.u8(self.missing_complete).map_err(encode_error)?;
        Ok(())
    }

    fn decode(input: &mut Decoder<'a>) -> Result<Self, Error> {
        let observed_sweep = input.str()?;
        let completed_count = input.array()?.ok_or(Error::Invalid("indefinite array"))?;
        let completed_count = usize::try_from(completed_count)
            .map_err(|_| Error::Invalid("array count exceeds platform limit"))?;
        if completed_count > 2
            || completed_count > input.input().len().saturating_sub(input.position())
        {
            return Err(Error::Invalid("array count exceeds limit"));
        }
        let mut completed_sweeps = Vec::new();
        completed_sweeps
            .try_reserve_exact(completed_count)
            .map_err(|_| Error::Invalid("row allocation failed"))?;
        for _ in 0..completed_count {
            completed_sweeps.push(input.str()?);
        }
        Ok(Self {
            observed_sweep,
            completed_sweeps,
            missing_complete: input.u8()?,
        })
    }
}

impl<'a> ScopeMember<'a> {
    pub(super) fn valid(&self, sweeps: &SweepIndex<'_>) -> bool {
        inventory_core::inventory::ResourceId::is_valid(self.member_id)
            && sweeps
                .observation_sequence(self.evidence.observed_sweep)
                .is_some_and(|observed| {
                    sweeps
                        .observation_sequence(self.activated_sweep)
                        .is_some_and(|activated| {
                            activated <= observed
                                && self.evidence.valid_for(sweeps, observed, activated)
                        })
                })
    }

    fn retirement(&self, sweeps: &SweepIndex<'_>) -> Result<Option<([&'a str; 2], u64)>, Error> {
        if self.evidence.missing_complete != 2 {
            return Ok(None);
        }
        let invalid = Error::Invalid("missing retirement sweep");
        let &[first, last] = self.evidence.completed_sweeps.as_slice() else {
            return Err(invalid);
        };
        let sequence = sweeps.sequence(last).ok_or(invalid)?;
        Ok(Some(([first, last], sequence)))
    }

    pub(super) fn encode(&self, out: &mut Encoder<AuthorityWriter>) -> Result<(), Error> {
        out.array(6).map_err(encode_error)?;
        out.u32(self.child_scope).map_err(encode_error)?;
        out.str(self.member_id).map_err(encode_error)?;
        out.str(self.activated_sweep).map_err(encode_error)?;
        self.evidence.encode(out)
    }

    pub(super) fn decode(input: &mut Decoder<'a>) -> Result<Self, Error> {
        match input.array()? {
            Some(6) => {}
            _ => return Err(Error::Invalid("unexpected array shape")),
        }
        Ok(Self {
            child_scope: input.u32()?,
            member_id: input.str()?,
            activated_sweep: input.str()?,
            evidence: SweepEvidence::decode(input)?,
        })
    }
}

impl<'a> ResourceScope<'a> {
    pub(super) fn wire_fields(&self) -> usize {
        match (&self.edge_retirement, &self.parent_identity) {
            (_, Some(_)) => 8,
            (Some(_), None) => 7,
            (None, None) => 6,
        }
    }

    pub(super) fn ownership_wire_size(&self) -> Result<usize, Error> {
        let edge_bytes = match &self.edge_retirement {
            Some(edge) => edge.wire_size()?,
            None => usize::from(self.parent_identity.is_some()),
        };
        match &self.parent_identity {
            Some(identity) => super::checked_size_add(edge_bytes, identity.wire_size()?),
            None => Ok(edge_bytes),
        }
    }

    fn valid_without_edge(
        &self,
        sweeps: &SweepIndex<'_>,
        memberships: Option<&RetirementIndex<'_>>,
        native: &[u64],
    ) -> bool {
        let Some(seen) = sweeps.observation_sequence(self.evidence.observed_sweep) else {
            return false;
        };
        if let Some(index) = memberships
            && let Some(drain) = index.drains.first_after(self.scope, seen)
        {
            if self.evidence.missing_complete < 2 {
                return false;
            }
            if let [first, last] = self.evidence.completed_sweeps.as_slice()
                && sweeps.sequence(first).is_some_and(|cut| cut < drain)
                && sweeps.sequence(last).is_some_and(|cut| cut > drain)
            {
                return index.permits(self, sweeps, seen, native);
            }
        }
        self.evidence.valid_for(sweeps, seen, 0)
            || memberships.is_some_and(|index| index.permits(self, sweeps, seen, native))
    }

    pub(super) fn encode(&self, out: &mut Encoder<AuthorityWriter>) -> Result<(), Error> {
        out.array(
            u64::try_from(self.wire_fields()).map_err(|_| Error::Invalid("row size overflow"))?,
        )
        .map_err(encode_error)?;
        out.u32(self.scope).map_err(encode_error)?;
        out.u32(self.resource).map_err(encode_error)?;
        out.i64(self.last_seen).map_err(encode_error)?;
        self.evidence.encode(out)?;
        if let Some(edge) = &self.edge_retirement {
            edge.encode(out)?;
        } else if self.parent_identity.is_some() {
            out.null().map_err(encode_error)?;
        }
        if let Some(identity) = &self.parent_identity {
            identity.encode(out)?;
        }
        Ok(())
    }

    pub(super) fn decode(input: &mut Decoder<'a>) -> Result<Self, Error> {
        let Some(count @ 6..=8) = input.array()? else {
            return Err(Error::Invalid("unexpected array shape"));
        };
        let scope = input.u32()?;
        let resource = input.u32()?;
        let last_seen = input.i64()?;
        let evidence = SweepEvidence::decode(input)?;
        let edge_retirement = if count == 6 {
            None
        } else if count == 8 && input.datatype()? == minicbor::data::Type::Null {
            input.null()?;
            None
        } else {
            Some(EdgeRetirement::decode(input)?)
        };
        let parent_identity = (count == 8)
            .then(|| ParentResourceIdentity::decode(input))
            .transpose()?;
        Ok(Self {
            scope,
            resource,
            last_seen,
            evidence,
            edge_retirement,
            parent_identity,
        })
    }
}
