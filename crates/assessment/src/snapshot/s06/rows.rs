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
        out.array(6).map_err(encode_error)?;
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
        Ok(())
    }

    pub(super) fn decode(input: &mut Decoder<'a>) -> Result<Self, Error> {
        match input.array()? {
            Some(6) => {}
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

    fn orders(&self, count: u8, observed: &str, completed: &str) -> Option<bool> {
        Some(decision::completion_order_valid(
            count,
            self.ordinal(observed)?,
            self.ordinal(completed)?,
        ))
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

type RetirementKey<'a> = (u32, bool, &'a [&'a str]);

pub(super) struct RetirementIndex<'a> {
    live: u64,
    retired: Vec<(RetirementKey<'a>, usize)>,
}

impl<'a> RetirementIndex<'a> {
    pub(super) fn new(
        snapshot: &'a super::AuthoritySnapshot<'a>,
        children: &[u64; super::MAX_SCOPES],
    ) -> Result<Self, Error> {
        let mut live = 0;
        let mut retired = Vec::new();
        for (parent, (scope, linked)) in snapshot.scopes.iter().zip(children).enumerate() {
            for member in scope.members.iter().chain(&scope.retired_members) {
                let bit = 1u64
                    .checked_shl(member.child_scope)
                    .ok_or(Error::Invalid("invalid child index"))?;
                if member.evidence.missing_complete < 2 {
                    live |= bit;
                    continue;
                }
                if linked & bit == 0 {
                    continue;
                }
                let completions = member.evidence.completed_sweeps.as_slice();
                let Some(last) = completions.last() else {
                    return Err(Error::Invalid("missing retirement sweep"));
                };
                retired
                    .try_reserve(2)
                    .map_err(|_| Error::Invalid("index allocation failed"))?;
                retired.push(((member.child_scope, false, completions), parent));
                retired.push((
                    (member.child_scope, true, std::slice::from_ref(last)),
                    parent,
                ));
            }
        }
        retired.sort_unstable();
        retired.dedup();
        Ok(Self { live, retired })
    }

    pub(super) fn permits(
        &self,
        row: &ResourceScope<'_>,
        child: &SweepIndex<'_>,
        indices: &[SweepIndex<'_>],
    ) -> bool {
        let evidence = &row.evidence;
        let count = evidence.missing_complete;
        let seen = evidence.observed_sweep;
        if child.ordinal(seen).is_none() || !matches!(count, 0 | 2) {
            return false;
        }
        if count == 2
            && self
                .live
                .checked_shr(row.scope)
                .is_none_or(|mask| mask & 1 != 0)
        {
            return false;
        }
        let key = (row.scope, count == 0, evidence.completed_sweeps.as_slice());
        let start = self.retired.partition_point(|entry| entry.0 < key);
        self.retired.get(start..).is_some_and(|rows| {
            rows.iter()
                .take_while(|entry| entry.0 == key)
                .any(|(_, parent)| {
                    let Some(parent) = indices.get(*parent) else {
                        return false;
                    };
                    evidence.completed_sweeps.iter().all(|completed| {
                        matches!(
                            (
                                child.orders(count, seen, completed),
                                parent.orders(count, seen, completed)
                            ),
                            (Some(true), Some(true) | None) | (None, Some(true))
                        )
                    })
                })
        })
    }
}

impl<'a> SweepEvidence<'a> {
    fn valid_for(&self, index: &SweepIndex<'_>) -> bool {
        let Some(observed) = index.ordinal(self.observed_sweep) else {
            return false;
        };
        let mut previous = None;
        let ordered = self.completed_sweeps.iter().all(|completed| {
            let Some(ordinal) = index.ordinal(completed) else {
                return false;
            };
            let valid = previous.is_none_or(|earlier| earlier < ordinal)
                && decision::completion_order_valid(self.missing_complete, observed, ordinal)
                && index
                    .sweeps
                    .get(ordinal)
                    .is_some_and(|sweep| sweep.is_authoritative_completion(completed));
            previous = Some(ordinal);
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
    pub(super) fn valid(&self, scope_count: u32, sweeps: &SweepIndex<'_>) -> bool {
        self.child_scope < scope_count
            && !self.member_id.is_empty()
            && self.member_id.len() <= 4096
            && !self.member_id.chars().any(char::is_control)
            && self.evidence.valid_for(sweeps)
    }

    pub(super) fn encode(&self, out: &mut Encoder<AuthorityWriter>) -> Result<(), Error> {
        out.array(5).map_err(encode_error)?;
        out.u32(self.child_scope).map_err(encode_error)?;
        out.str(self.member_id).map_err(encode_error)?;
        self.evidence.encode(out)
    }

    pub(super) fn decode(input: &mut Decoder<'a>) -> Result<Self, Error> {
        match input.array()? {
            Some(5) => {}
            _ => return Err(Error::Invalid("unexpected array shape")),
        }
        Ok(Self {
            child_scope: input.u32()?,
            member_id: input.str()?,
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
            && self.evidence.valid_for(sweeps)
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
