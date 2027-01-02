use super::{
    CensusScan, EndpointEvidenceSet, ReferenceOutcome, Resolution, ScanBudget, granted_scan,
};
use super::{
    CodecError, Decoder, EdgeSource, Encoder, Endpoint, MAX_SECTION_ENTRIES, Reference, Relation,
    ResourceId, Write, provenance_code, read_text, write_endpoint, write_reference,
};
use sha2::{Digest, Sha256};
use std::convert::Infallible;

const MAX_GRANTS_PER_REFERENCE: usize = 4_096;
const MAX_GRANTS: usize = 65_536;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ReferenceGrantKey([u8; 32]);

impl ReferenceGrantKey {
    pub fn new(
        from: Endpoint<'_>,
        relation: &str,
        source: EdgeSource,
        target: &Reference<'_>,
    ) -> Result<Self, CodecError> {
        if !Relation::is_valid(relation) {
            return Err(CodecError::Relation);
        }
        Self::for_reference(&from, &(relation, source), target)
    }

    fn for_reference(
        from: &Endpoint<'_>,
        &(relation, source): &(&str, EdgeSource),
        target: &Reference<'_>,
    ) -> Result<Self, CodecError> {
        let mut hash = Sha256::new();
        hash.update(b"aws-inventory/snapshot-reference-grant/v1\0");
        let mut encoder = Encoder::new(HashWriter(&mut hash));
        write_endpoint(&mut encoder, from)?;
        encoder
            .str(relation)
            .and_then(|out| out.u8(provenance_code(source)))?;
        write_reference(&mut encoder, target)?;
        Ok(Self(hash.finalize().into()))
    }
}

struct HashWriter<'a>(&'a mut Sha256);

impl Write for HashWriter<'_> {
    type Error = Infallible;

    fn write_all(&mut self, bytes: &[u8]) -> Result<(), Infallible> {
        self.0.update(bytes);
        Ok(())
    }
}

pub struct ReferenceGrants<'a> {
    pub key: ReferenceGrantKey,
    pub kind_mask: u64,
    pub expected: &'a [Option<&'a ResourceId>],
}

#[derive(Default)]
pub(in crate::snapshot::s05) struct GrantIndex<'a>(Vec<GrantSet<'a>>);

pub(super) struct GrantSet<'a> {
    key: ReferenceGrantKey,
    pub(super) kinds: u64,
    pub(super) expected: Vec<Option<&'a str>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Claim<'a> {
    Unverified,
    Ambiguous(&'a [Endpoint<'a>]),
    Resolved(&'a str),
}

impl Claim<'_> {
    fn verifies_wildcard(self, grants: &GrantSet<'_>) -> bool {
        let unpinned = |id: &str| grants.expected.binary_search(&Some(id)).is_err();
        match self {
            Self::Resolved(id) => unpinned(id),
            Self::Ambiguous(candidates) => candidates.iter().any(|row| unpinned(row.id())),
            Self::Unverified => false,
        }
    }

    fn covers_ambiguity(
        self,
        grants: &GrantSet<'_>,
        id: &str,
        budget: &mut ScanBudget,
    ) -> Result<bool, CodecError> {
        let Self::Ambiguous(candidates) = self else {
            return Ok(false);
        };
        budget.debit(u64::try_from(candidates.len()).map_err(|_| CodecError::Bound)?)?;
        Ok(candidates.iter().any(|row| row.id() == id) && !self.verifies_wildcard(grants))
    }
}

#[cfg(kani)]
#[kani::proof]
#[kani::unwind(9)]
fn exact_ambiguity_requires_pinned_cohort_and_scan_budget() {
    let x = Endpoint {
        account: "123456789012",
        region: "global",
        kind: "a::b::c",
        id: "x",
    };
    let other_x = Endpoint {
        kind: "a::b::d",
        ..x
    };
    let y = Endpoint { id: "y", ..x };
    let z = Endpoint { id: "z", ..x };
    let grants = GrantSet {
        key: ReferenceGrantKey([0; 32]),
        kinds: 3,
        expected: vec![None, Some("x"), Some("y")],
    };
    let exact = [x, other_x];
    let union = [x, y, other_x];
    let wildcard = [x, y, z, other_x];
    let shape = kani::any::<u8>() & 3;
    let candidates: &[_] = match shape {
        0 => &exact,
        1 => &union,
        2 => &wildcard,
        _ => &wildcard[1..3],
    };
    let short = kani::any::<bool>();
    let cost = candidates.len() as u64;
    let mut budget = ScanBudget(if short { cost - 1 } else { cost });
    let result = Claim::Ambiguous(candidates).covers_ambiguity(&grants, "x", &mut budget);
    if short {
        assert!(matches!(result, Err(CodecError::Bound)));
        assert_eq!(budget.remaining(), cost - 1);
    } else {
        assert!(matches!(result, Ok(covered) if covered == (shape < 2)));
        assert_eq!(budget.remaining(), 0);
    }
    kani::cover!(short && shape == 0);
    kani::cover!(!short && shape == 0);
    kani::cover!(!short && shape == 1);
    kani::cover!(!short && shape == 2);
    kani::cover!(!short && shape == 3);
}

impl<'a> GrantIndex<'a> {
    pub(super) fn find(
        &self,
        from: &Endpoint<'_>,
        provenance: &(&str, EdgeSource),
        target: &Reference<'_>,
    ) -> Result<Option<&GrantSet<'a>>, CodecError> {
        if self.0.is_empty() {
            return Ok(None);
        }
        let key = ReferenceGrantKey::for_reference(from, provenance, target)?;
        let Some(grants) = self
            .0
            .binary_search_by_key(&key, |row| row.key)
            .ok()
            .and_then(|index| self.0.get(index))
        else {
            return Ok(None);
        };
        grants.validate_kinds(target)?;
        Ok(Some(grants))
    }

    pub(crate) fn verify_complete(
        &self,
        entries: &[ReferenceOutcome<'_>],
        evidence: &EndpointEvidenceSet<'_>,
        budget: &mut ScanBudget,
        whole_snapshot: bool,
    ) -> Result<(), CodecError> {
        if entries.len() > MAX_SECTION_ENTRIES {
            return Err(CodecError::Bound);
        }
        if self.0.is_empty() {
            return Ok(());
        }
        if let (false, [entry]) = (whole_snapshot, entries) {
            return self.verify_single_entry(entry, evidence, budget);
        }
        let claims = collect_claims(entries, evidence)?;
        for grants in &self.0 {
            verify_grant_group(grants, &claims, evidence, budget, whole_snapshot)?;
        }
        Ok(())
    }
}

type ClaimRow<'a, 'b> = (ReferenceGrantKey, Claim<'a>, &'a Reference<'b>);

fn collect_claims<'a, 'b>(
    entries: &'a [ReferenceOutcome<'b>],
    evidence: &EndpointEvidenceSet<'_>,
) -> Result<Vec<ClaimRow<'a, 'b>>, CodecError> {
    let mut claims = crate::try_vec_exact(entries.len(), CodecError::Bound)?;
    for entry in entries {
        let key = ReferenceGrantKey::for_reference(
            &entry.from(),
            &(entry.relation(), entry.provenance()),
            entry.target(),
        )?;
        claims.push((key, verified_claim(entry, evidence), entry.target()));
    }
    claims.sort_unstable_by_key(|&(key, claim, _)| (key, claim));
    Ok(claims)
}

fn verify_grant_group(
    grants: &GrantSet<'_>,
    claims: &[ClaimRow<'_, '_>],
    evidence: &EndpointEvidenceSet<'_>,
    budget: &mut ScanBudget,
    whole_snapshot: bool,
) -> Result<(), CodecError> {
    let begin = claims.partition_point(|&(key, _, _)| key < grants.key);
    let end = claims.partition_point(|&(key, _, _)| key <= grants.key);
    let group = claims.get(begin..end).ok_or(CodecError::Resolution)?;
    let Some(&(_, _, target)) = group.last() else {
        if whole_snapshot {
            return Err(CodecError::Resolution);
        }
        return Ok(());
    };
    grants.validate_kinds(target)?;
    grants.verify_omissions(
        target,
        evidence,
        budget,
        || group.iter().any(|row| row.1.verifies_wildcard(grants)),
        |id| {
            group
                .binary_search_by(|row| row.1.cmp(&Claim::Resolved(id)))
                .is_ok()
        },
        |id, item_budget| {
            for &(_, claim, _) in group {
                item_budget.debit(1)?;
                if claim.covers_ambiguity(grants, id, item_budget)? {
                    return Ok(true);
                }
            }
            Ok(false)
        },
    )
}

impl<'a> GrantIndex<'a> {
    fn verify_single_entry(
        &self,
        entry: &ReferenceOutcome<'_>,
        evidence: &EndpointEvidenceSet<'_>,
        budget: &mut ScanBudget,
    ) -> Result<(), CodecError> {
        let Some(grants) = self.find(
            &entry.from(),
            &(entry.relation(), entry.provenance()),
            entry.target(),
        )?
        else {
            return Ok(());
        };
        let claim = verified_claim(entry, evidence);
        grants.verify_omissions(
            entry.target(),
            evidence,
            budget,
            || claim.verifies_wildcard(grants),
            |id| claim == Claim::Resolved(id),
            |id, item_budget| claim.covers_ambiguity(grants, id, item_budget),
        )
    }

    pub(super) fn decode(decoder: &mut Decoder<'a>) -> Result<Self, CodecError> {
        let count = read_count(decoder, MAX_SECTION_ENTRIES)?;
        let mut rows = crate::try_vec_exact(count, CodecError::Bound)?;
        let mut totals = GrantTotals::default();
        for _ in 0..count {
            let row = GrantSet::decode(decoder, &mut totals)?;
            if rows
                .last()
                .is_some_and(|last: &GrantSet<'_>| last.key >= row.key)
            {
                return Err(CodecError::Resolution);
            }
            rows.push(row);
        }
        Ok(Self(rows))
    }
}

fn verified_claim<'a>(
    entry: &'a ReferenceOutcome<'_>,
    evidence: &EndpointEvidenceSet<'_>,
) -> Claim<'a> {
    match entry.verified.as_ref() {
        Some(proof) if proof.authority == evidence.authority => match entry.claimed_resolution() {
            Resolution::Resolved(endpoint) => Claim::Resolved(endpoint.id()),
            Resolution::Ambiguous(candidates) => Claim::Ambiguous(candidates),
            Resolution::Unresolved => Claim::Unverified,
        },
        _ => Claim::Unverified,
    }
}

impl<'a> GrantSet<'a> {
    fn validate_kinds(&self, target: &Reference<'_>) -> Result<(), CodecError> {
        let count = u32::try_from(target.candidate_kinds().len()).map_err(|_| CodecError::Bound)?;
        if self.kinds.checked_shr(count).is_some_and(|rest| rest != 0) {
            return Err(CodecError::Resolution);
        }
        Ok(())
    }

    fn verify_omissions(
        &self,
        target: &Reference<'_>,
        evidence: &EndpointEvidenceSet<'_>,
        budget: &mut ScanBudget,
        wildcard_verified: impl FnOnce() -> bool,
        resolved: impl Fn(&str) -> bool,
        ambiguous: impl Fn(&str, &mut ScanBudget) -> Result<bool, CodecError>,
    ) -> Result<(), CodecError> {
        if self.expected.first() == Some(&None) && !wildcard_verified() {
            self.verify_wildcard_rows(target, evidence, budget)?;
        }
        for &id in self.expected.iter().flatten() {
            if resolved(id) {
                continue;
            }
            match granted_scan(target, evidence, self.kinds, Some(id), budget)? {
                CensusScan::Zero => {}
                CensusScan::Ambiguous if ambiguous(id, budget)? => {}
                CensusScan::Unique(_) | CensusScan::Ambiguous | CensusScan::Indeterminate => {
                    return Err(CodecError::Resolution);
                }
            }
        }
        Ok(())
    }

    fn verify_wildcard_rows(
        &self,
        target: &Reference<'_>,
        evidence: &EndpointEvidenceSet<'_>,
        budget: &mut ScanBudget,
    ) -> Result<(), CodecError> {
        let rows = super::eligible(target, evidence, self.kinds, None, budget)?;
        for index in rows.flatten() {
            if let Some(found) = super::matching_row(target, evidence, index, budget)?
                && self.expected.binary_search(&Some(found.id())).is_err()
            {
                return Err(CodecError::Resolution);
            }
        }
        Ok(())
    }

    fn decode(decoder: &mut Decoder<'a>, totals: &mut GrantTotals) -> Result<Self, CodecError> {
        if decoder.array()? != Some(3) {
            return Err(CodecError::Malformed);
        }
        let key = decoder.bytes()?;
        let reference_grant_key_key =
            ReferenceGrantKey(key.try_into().map_err(|_| CodecError::Malformed)?);
        let kinds = decoder.u64()?;
        let count = read_count(decoder, MAX_GRANTS_PER_REFERENCE)?;
        totals.admit(kinds, count)?;
        let mut expected = crate::try_vec_exact(count, CodecError::Bound)?;
        for _ in 0..count {
            let id = read_id(decoder)?;
            if expected.last().is_some_and(|last| *last >= id) {
                return Err(CodecError::Resolution);
            }
            expected.push(id);
        }
        Ok(Self {
            key: reference_grant_key_key,
            kinds,
            expected,
        })
    }
}

fn read_id<'a>(decoder: &mut Decoder<'a>) -> Result<Option<&'a str>, CodecError> {
    if decoder.datatype()? == minicbor::data::Type::Null {
        decoder.null()?;
        return Ok(None);
    }
    let id = read_text(decoder, 4_096, CodecError::Target)?;
    if !ResourceId::is_valid(id) {
        return Err(CodecError::Target);
    }
    Ok(Some(id))
}

fn read_count(decoder: &mut Decoder<'_>, maximum: usize) -> Result<usize, CodecError> {
    let count = decoder.array()?.ok_or(CodecError::Malformed)?;
    let converted_count = usize::try_from(count).map_err(|_| CodecError::Bound)?;
    if converted_count > maximum {
        return Err(CodecError::Bound);
    }
    Ok(converted_count)
}

#[derive(Default)]
struct GrantTotals {
    requests: usize,
    groups: usize,
}

impl GrantTotals {
    fn admit(&mut self, kinds: u64, count: usize) -> Result<(), CodecError> {
        if count == 0 || count > MAX_GRANTS_PER_REFERENCE {
            return Err(CodecError::Bound);
        }
        let kind_count = usize::try_from(kinds.count_ones()).map_err(|_| CodecError::Bound)?;
        let groups = count.checked_mul(kind_count).ok_or(CodecError::Bound)?;
        self.requests = add_bounded(self.requests, count)?;
        self.groups = add_bounded(self.groups, groups)?;
        Ok(())
    }
}

fn add_bounded(total: usize, count: usize) -> Result<usize, CodecError> {
    total
        .checked_add(count)
        .filter(|&sum| sum <= MAX_GRANTS)
        .ok_or(CodecError::Bound)
}

pub(super) fn write_grants<W: Write>(
    rows: &[ReferenceGrants<'_>],
    encoder: &mut Encoder<W>,
) -> Result<(), CodecError> {
    if rows.len() > MAX_SECTION_ENTRIES {
        return Err(CodecError::Bound);
    }
    let count = u64::try_from(rows.len()).map_err(|_| CodecError::Bound)?;
    encoder.array(count)?;
    let mut previous = None;
    let mut totals = GrantTotals::default();
    for row in rows {
        if previous.is_some_and(|key| key >= row.key) {
            return Err(CodecError::Resolution);
        }
        previous = Some(row.key);
        totals.admit(row.kind_mask, row.expected.len())?;
        write_grant(row, encoder)?;
    }
    Ok(())
}

fn write_grant<W: Write>(
    row: &ReferenceGrants<'_>,
    encoder: &mut Encoder<W>,
) -> Result<(), CodecError> {
    let count = u64::try_from(row.expected.len()).map_err(|_| CodecError::Bound)?;
    encoder
        .array(3)
        .and_then(|out| out.bytes(&row.key.0))
        .and_then(|out| out.u64(row.kind_mask))
        .and_then(|out| out.array(count))?;
    let mut previous = None;
    for &id in row.expected {
        if previous.is_some_and(|value| value >= id) {
            return Err(CodecError::Resolution);
        }
        previous = Some(id);
        match id {
            None => encoder.null(),
            Some(present_id) => encoder.str(present_id.as_str()),
        }?;
    }
    Ok(())
}
