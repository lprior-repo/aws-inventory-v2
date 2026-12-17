use super::{
    AuthorityCodecError as Error, AuthorityWriter, MAX_AUTHORITY_PREFIXES, RecordOutcome, decision,
    encode_error, outcome_code,
};
use minicbor::{Decoder, Encoder};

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
    ordered.dedup();
    if ordered.array_windows::<2>().any(|[a, b]| a.0 == b.0) {
        return Err(invalid);
    }
    ordered.sort_unstable_by_key(|entry| entry.1);
    if ordered.array_windows::<2>().any(|[a, b]| a.1 == b.1) {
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
    for (member, archived) in scope
        .members
        .iter()
        .map(|member| (member, false))
        .chain(scope.retired_members.iter().map(|member| (member, true)))
    {
        let activated = index.sequence(member.activated_sweep).ok_or_else(invalid)?;
        let closed = if archived {
            Some(member.retirement(index).ok_or_else(invalid)?.1)
        } else {
            None
        };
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

pub(super) struct RetirementIndex<'a> {
    alternatives: Vec<MembershipInterval>,
    retired: Vec<(u32, &'a str, u64)>,
    history: Vec<(u32, &'a str, &'a str, u64)>,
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
    let retired_at = if member.evidence.missing_complete < 2 {
        None
    } else {
        let (last, sequence) = member
            .retirement(index)
            .ok_or(Error::Invalid("missing retirement sweep"))?;
        retired
            .try_reserve(1)
            .map_err(|_| Error::Invalid("index allocation failed"))?;
        retired.push((member.child_scope, last, sequence));
        if let [first, _] = member.evidence.completed_sweeps.as_slice() {
            let start = index
                .sequence(first)
                .ok_or(Error::Invalid("missing first completion"))?;
            history
                .try_reserve(1)
                .map_err(|_| Error::Invalid("index allocation failed"))?;
            history.push((member.child_scope, last, *first, start));
        }
        Some(sequence)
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
    pub(super) fn new(
        snapshot: &'a super::AuthoritySnapshot<'a>,
        indices: &[SweepIndex<'_>],
    ) -> Result<Self, Error> {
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
        Ok(Self {
            alternatives,
            retired,
            history,
        })
    }

    fn has_live_alternative(&self, scope: u32, sequence: u64) -> bool {
        let end = self.alternatives.partition_point(|interval| {
            (interval.child_scope, interval.activated) <= (scope, sequence)
        });
        end.checked_sub(1)
            .and_then(|index| self.alternatives.get(index))
            .is_some_and(|interval| {
                decision::active_membership_prefix(
                    interval.child_scope == scope,
                    interval.prefix_active,
                    interval.prefix_retired,
                    sequence,
                )
            })
    }

    fn retired_history(&self, scope: u32, first: &str, last: &str, seen: u64, drain: u64) -> bool {
        self.history
            .binary_search_by_key(&(scope, last, first), |row| (row.0, row.1, row.2))
            .ok()
            .and_then(|index| self.history.get(index))
            .is_some_and(|row| seen < row.3 && row.3 < drain)
    }

    fn completion(&self, scope: u32, id: &str) -> Option<u64> {
        let index = self
            .retired
            .binary_search_by_key(&(scope, id), |entry| (entry.0, entry.1))
            .ok()?;
        self.retired.get(index).map(|entry| entry.2)
    }

    pub(super) fn permits(&self, row: &ResourceScope<'_>, child: &SweepIndex<'_>) -> bool {
        let evidence = &row.evidence;
        let Some(seen) = child.observation_sequence(evidence.observed_sweep) else {
            return false;
        };
        let Some((last, earlier)) = evidence.completed_sweeps.split_last() else {
            return false;
        };
        let Some(drain) = self.completion(row.scope, last) else {
            return false;
        };
        if !decision::inherited_drain_valid(
            evidence.missing_complete,
            earlier.len(),
            seen,
            drain,
            self.has_live_alternative(row.scope, drain),
        ) {
            return false;
        }
        match earlier {
            [] => true,
            [first] => {
                child.outcome(first).is_some_and(|sweep| {
                    sweep.is_authoritative_completion(first)
                        && seen < sweep.sequence
                        && sweep.sequence < drain
                }) || self.retired_history(row.scope, first, last, seen, drain)
            }
            _ => false,
        }
    }
}

impl<'a> SweepEvidence<'a> {
    fn valid_for(&self, index: &SweepIndex<'_>, observed: u64) -> bool {
        let mut previous = None;
        let ordered = self.completed_sweeps.iter().all(|completed| {
            let Some(sweep) = index.outcome(completed) else {
                return false;
            };
            let valid = previous.is_none_or(|earlier| earlier < sweep.sequence)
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
                        .is_some_and(|activated| activated <= observed)
                        && self.evidence.valid_for(sweeps, observed)
                })
    }

    fn retirement(&self, sweeps: &SweepIndex<'_>) -> Option<(&'a str, u64)> {
        let &id = self.evidence.completed_sweeps.last()?;
        Some((id, sweeps.sequence(id)?))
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
    pub(super) fn valid(
        &self,
        scope_count: u32,
        resource_count: u32,
        sweeps: &SweepIndex<'_>,
    ) -> bool {
        self.scope < scope_count
            && decision::resource_index_valid(self.resource, resource_count)
            && sweeps
                .observation_sequence(self.evidence.observed_sweep)
                .is_some_and(|observed| self.evidence.valid_for(sweeps, observed))
    }

    pub(super) fn encode(&self, out: &mut Encoder<AuthorityWriter>) -> Result<(), Error> {
        out.array(6).map_err(encode_error)?;
        out.u32(self.scope).map_err(encode_error)?;
        out.u32(self.resource).map_err(encode_error)?;
        out.i64(self.last_seen).map_err(encode_error)?;
        self.evidence.encode(out)
    }

    pub(super) fn decode(input: &mut Decoder<'a>) -> Result<Self, Error> {
        match input.array()? {
            Some(6) => {}
            _ => return Err(Error::Invalid("unexpected array shape")),
        }
        Ok(Self {
            scope: input.u32()?,
            resource: input.u32()?,
            last_seen: input.i64()?,
            evidence: SweepEvidence::decode(input)?,
        })
    }
}
