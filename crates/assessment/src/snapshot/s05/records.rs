use super::*;
use std::ops::Range;

mod grants;
pub(super) use grants::GrantIndex;
pub use grants::{ReferenceGrantKey, ReferenceGrants};

#[cfg(test)]
mod tests;

const CENSUS_WORDS: usize = decision::MAX_SCAN_ROWS.div_ceil(64);

pub(super) struct CensusMembers([u64; CENSUS_WORDS]);

impl CensusMembers {
    fn empty() -> Self {
        Self([0; CENSUS_WORDS])
    }

    pub(super) fn is_live(&self, index: usize) -> bool {
        self.0
            .get(index / 64)
            .is_some_and(|word| *word & (1u64 << (index % 64)) == 0)
    }

    fn insert(&mut self, member: u32) -> Result<(), CodecError> {
        let index = usize::try_from(member / 64).map_err(|_| CodecError::Bound)?;
        let word = self.0.get_mut(index).ok_or(CodecError::Resolution)?;
        *word |= 1u64 << (member % 64);
        Ok(())
    }

    fn count(&self) -> u32 {
        self.0.iter().map(|word| word.count_ones()).sum()
    }
}

impl<'a> EndpointEvidenceSet<'a> {
    fn get(&self, endpoint: Endpoint<'_>) -> Option<Endpoint<'a>> {
        let index = self
            .entries
            .binary_search_by(|entry| entry.endpoint().cmp(&endpoint))
            .ok()?;
        if !self.is_live(index) {
            return None;
        }
        self.entries.get(index).map(EndpointEvidence::endpoint)
    }

    fn scope_bounds(&self, scope: (&str, &str, &str), id: Option<&str>) -> Range<usize> {
        let key = (scope, id);
        let compare = |entry: &EndpointEvidence<'a>| {
            let (actual_scope, actual_id) = entry.scope_and_id();
            (actual_scope, id.map(|_| actual_id)).cmp(&key)
        };
        let start = self.entries.partition_point(|entry| compare(entry).is_lt());
        let end = self.entries.partition_point(|entry| compare(entry).is_le());
        start..end
    }
}

impl<'a> EndpointEvidence<'a> {
    pub fn unknown_context(observation: &'a Observation) -> Self {
        Self {
            observation,
            bound_contexts: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResolutionStatus {
    Unresolved,
    UnverifiedClaim,
    VerifiedResolved,
    VerifiedAmbiguous,
}

pub(super) struct ScanBudget(u64);

impl ScanBudget {
    pub(super) fn new() -> Self {
        Self(super::super::s01::MAX_FILE_BYTES)
    }

    pub(super) fn charge_record(&mut self, entry: EndpointEvidence<'_>) -> Result<(), CodecError> {
        self.consume(entry.observation.record().as_bytes())
    }

    pub(super) fn charge_context(&mut self, context: BoundContext<'_>) -> Result<(), CodecError> {
        self.consume(context.bytes)
    }

    fn consume(&mut self, bytes: &[u8]) -> Result<(), CodecError> {
        let cost = u64::try_from(bytes.len()).map_err(|_| CodecError::Bound)?;
        self.debit(cost)
    }

    pub(super) fn remaining(&self) -> u64 {
        self.0
    }

    pub(super) fn debit(&mut self, cost: u64) -> Result<(), CodecError> {
        self.0 = self.0.checked_sub(cost).ok_or(CodecError::Bound)?;
        Ok(())
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(next => ensures
    next.is_some() == (bytes@.len() <= remaining@.len()),
    next.is_some() ==> next.unwrap()@ == remaining@.subrange(
        bytes@.len() as int, remaining@.len() as int),
))]
fn census_advance<'a>(remaining: &'a [u8], bytes: &[u8]) -> Option<&'a [u8]> {
    remaining.get(bytes.len()..)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(prefix => ensures
    prefix == (remaining@.len() >= needle@.len()
        && remaining@.subrange(0, needle@.len() as int) == needle@),
))]
fn record_bytes_prefix_matches(remaining: &[u8], needle: &[u8]) -> bool {
    remaining.get(..needle.len()) == Some(needle)
}

struct RecordsBytes<'a>(&'a [u8]);

impl Write for RecordsBytes<'_> {
    type Error = CodecError;

    fn write_all(&mut self, bytes: &[u8]) -> Result<(), CodecError> {
        if !record_bytes_prefix_matches(self.0, bytes) {
            return Err(CodecError::Resolution);
        }
        self.0 = census_advance(self.0, bytes).ok_or(CodecError::Resolution)?;
        Ok(())
    }
}

pub(super) fn verify_census<'a>(
    entries: &'a [EndpointEvidence<'a>],
    directory: &SectionDirectory,
    file: &'a [u8],
    expected_census_digests: Option<&[[u8; 32]; 2]>,
) -> Result<EndpointEvidenceSet<'a>, CodecError> {
    let entry_count = u32::try_from(entries.len()).map_err(|_| CodecError::Bound)?;
    if entry_count > MAX_RESOURCE_COUNT {
        return Err(CodecError::Bound);
    }
    let on_disk = SectionDirectory::from_file(file).map_err(|_| CodecError::Resolution)?;
    if &on_disk != directory {
        return Err(CodecError::Resolution);
    }
    let records = directory
        .verify(SectionKind::Records, file)
        .map_err(|_| CodecError::Resolution)?;
    if records.frame.version != VERSION {
        return Err(CodecError::Resolution);
    }
    let coverage = directory
        .verify(SectionKind::Authority, file)
        .map_err(|_| CodecError::Resolution)?;
    let digests = [records.frame.digest, coverage.frame.digest];
    if coverage.frame.version != VERSION
        || expected_census_digests.is_some_and(|expected| *expected != digests)
    {
        return Err(CodecError::Resolution);
    }
    let authority = super::super::s06::AuthoritySnapshot::decode(coverage.bytes)
        .map_err(|_| CodecError::Resolution)?;
    let retired = verify_coverage(&authority, coverage.frame.count, entries)?;
    let grants = verify_record_bytes(
        entries,
        entry_count,
        records.frame.count,
        records.bytes,
        expected_census_digests.is_some(),
    )?;
    Ok(EndpointEvidenceSet {
        entries,
        authority: digests,
        native_authority: Some(authority),
        retired,
        grants,
    })
}

fn verify_record_bytes<'a>(
    entries: &[EndpointEvidence<'_>],
    entry_count: u32,
    on_disk_count: u32,
    bytes: &'a [u8],
    pinned: bool,
) -> Result<Option<GrantIndex<'a>>, CodecError> {
    let has_grants = match (bytes.first(), pinned) {
        (Some(0x82), false) => false,
        (Some(0x83), true) => true,
        _ => return Err(CodecError::Resolution),
    };
    let mut encoded = Encoder::new(RecordsBytes(bytes));
    let emitted_count =
        write_records_census(entries, RecordOutcome::Complete, has_grants, &mut encoded).map_err(
            |error| match error {
                CodecError::Encode => CodecError::Resolution,
                other => other,
            },
        )?;
    let mut remaining = encoded.into_writer().0;
    let grants = if has_grants {
        let mut decoder = Decoder::new(remaining);
        let grants = GrantIndex::decode(&mut decoder)?;
        remaining = remaining
            .get(decoder.position()..)
            .ok_or(CodecError::Resolution)?;
        Some(grants)
    } else {
        None
    };
    if !census_exhaustive(on_disk_count, entry_count, emitted_count, remaining) {
        return Err(CodecError::Resolution);
    }
    Ok(grants)
}

pub(super) fn new_for_complete_snapshot<'a>(
    entries: &'a [EndpointEvidence<'a>],
    directory: &SectionDirectory,
    file: &'a [u8],
) -> Result<EndpointEvidenceSet<'a>, CodecError> {
    let records = directory
        .verify(SectionKind::Records, file)
        .map_err(|_| CodecError::Resolution)?;
    if records.frame.version != super::VERSION {
        return Err(CodecError::Version);
    }
    let authority = directory
        .verify(SectionKind::Authority, file)
        .map_err(|_| CodecError::Resolution)?;
    let digests = [records.frame.digest, authority.frame.digest];
    match records.bytes.first() {
        Some(0x82) => verify_census(entries, directory, file, None),
        Some(0x83) => verify_census(entries, directory, file, Some(&digests)),
        _ => Err(CodecError::Resolution),
    }
}

pub(super) fn native_member_index(
    evidence: &EndpointEvidenceSet<'_>,
    endpoint: Endpoint<'_>,
) -> Option<u32> {
    evidence
        .entries
        .binary_search_by(|entry| entry.endpoint().cmp(&endpoint))
        .ok()
        .filter(|index| evidence.is_live(*index))
        .and_then(|index| u32::try_from(index).ok())
}

pub(super) fn resource_presence(
    evidence: &EndpointEvidenceSet<'_>,
    key: &ResourceKey,
) -> super::super::s18::ResourcePresence {
    let endpoint = Endpoint::from_key(key);
    let Some(index) = evidence
        .entries
        .binary_search_by(|entry| entry.endpoint().cmp(&endpoint))
        .ok()
    else {
        return super::super::s18::ResourcePresence::NotObserved;
    };
    if evidence.retired.is_live(index) {
        super::super::s18::ResourcePresence::Live
    } else {
        super::super::s18::ResourcePresence::Retired
    }
}

pub(super) fn live_observations<'entries, 'set>(
    evidence: &'set EndpointEvidenceSet<'entries>,
) -> impl Iterator<Item = &'entries Observation> + 'set
where
    'entries: 'set,
{
    evidence
        .entries
        .iter()
        .enumerate()
        .filter_map(move |(index, entry)| {
            evidence.retired.is_live(index).then_some(entry.observation)
        })
}

fn verify_coverage(
    authority: &super::super::s06::AuthoritySnapshot<'_>,
    scope_count: u32,
    entries: &[EndpointEvidence<'_>],
) -> Result<CensusMembers, CodecError> {
    use super::super::s06::{MAX_SCOPES, persisted_scope_account};

    if usize::try_from(authority.resource_count) != Ok(entries.len())
        || usize::try_from(scope_count) != Ok(authority.scopes.len())
        || authority.scopes.is_empty()
    {
        return Err(CodecError::Resolution);
    }
    let mut current = [None; MAX_SCOPES];
    for (slot, scope) in current.iter_mut().zip(&authority.scopes) {
        let sweep = scope
            .sweeps
            .iter()
            .max_by_key(|s| s.sequence)
            .ok_or(CodecError::Resolution)?;
        if !sweep.authority_complete
            || sweep.outcome != RecordOutcome::Complete
            || scope.members.iter().any(|member| {
                decision::sweep_presence(
                    member.evidence.observed_sweep,
                    sweep.sweep_id,
                    member.evidence.missing_complete,
                )
                .is_none()
            })
        {
            return Err(CodecError::Resolution);
        }
        let account = persisted_scope_account(scope.key).ok_or(CodecError::Resolution)?;
        *slot = Some((account, sweep.sweep_id));
    }
    let mut covered = CensusMembers::empty();
    let mut live = CensusMembers::empty();
    for row in &authority.retirement_members {
        let scope = usize::try_from(row.scope).map_err(|_| CodecError::Bound)?;
        let &(account, sweep) = current
            .get(scope)
            .and_then(Option::as_ref)
            .ok_or(CodecError::Resolution)?;
        let ordinal = usize::try_from(row.resource).map_err(|_| CodecError::Bound)?;
        let endpoint = entries
            .get(ordinal)
            .ok_or(CodecError::Resolution)?
            .endpoint();
        let parent = row
            .parent_identity
            .map(|key| decision::EndpointKey(key.account, key.region, key.kind, key.id));
        if decision::coverage_member(
            endpoint.parts(),
            parent,
            account,
            row.evidence.observed_sweep,
            sweep,
            row.evidence.missing_complete,
        )
        .ok_or(CodecError::Resolution)?
        {
            live.insert(row.resource)?;
        }
        covered.insert(row.resource)?;
    }
    if covered.count() != authority.resource_count {
        return Err(CodecError::Resolution);
    }
    for (retired, &present) in covered.0.iter_mut().zip(&live.0) {
        *retired = decision::retired_word(*retired, present);
    }
    Ok(covered)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(exhaustive => ensures
    exhaustive == (on_disk_count == entry_count && emitted_count == entry_count
        && remaining@.len() == 0),
))]
fn census_exhaustive(
    on_disk_count: u32,
    entry_count: u32,
    emitted_count: u32,
    remaining: &[u8],
) -> bool {
    on_disk_count == entry_count && emitted_count == entry_count && remaining.is_empty()
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(next => ensures
    next.is_some() == (count < u32::MAX),
    next.is_some() ==> next.unwrap() as int == count as int + 1,
))]
fn census_count_next(count: u32) -> Option<u32> {
    count.checked_add(1)
}

pub(super) fn write_records<W: Write>(
    entries: &[EndpointEvidence<'_>],
    coverage: RecordOutcome,
    encoder: &mut Encoder<W>,
) -> Result<(), CodecError> {
    let written = write_records_census(entries, coverage, false, encoder)?;
    if written != u32::try_from(entries.len()).map_err(|_| CodecError::Bound)? {
        return Err(CodecError::Resolution);
    }
    Ok(())
}

impl<'a> ReferenceSection<'a> {
    pub fn decode_from_snapshot_with_grants(
        directory: &SectionDirectory,
        file: &'a [u8],
        entries: &[EndpointEvidence<'_>],
        expected_census_digests: &[[u8; 32]; 2],
        expected_edges_digest: &[u8; 32],
    ) -> Result<Self, CodecError> {
        let evidence = EndpointEvidenceSet::new_with_grants(
            entries,
            directory,
            file,
            expected_census_digests,
        )?;
        let edges = directory
            .verify(SectionKind::Edges, file)
            .map_err(|_| CodecError::Resolution)?;
        if &edges.frame.digest != expected_edges_digest {
            return Err(CodecError::Resolution);
        }
        if edges.frame.version != VERSION {
            return Err(CodecError::Version);
        }
        let section = Self::decode(edges.bytes)?;
        if usize::try_from(edges.frame.count) != Ok(section.entries().len()) {
            return Err(CodecError::Resolution);
        }
        section.revalidate_snapshot(&evidence)
    }
}

impl<'a> EndpointEvidenceSet<'a> {
    pub(in crate::snapshot) fn is_live(&self, index: usize) -> bool {
        self.retired.is_live(index)
    }

    pub(crate) fn resource_presence(
        &self,
        key: &ResourceKey,
    ) -> super::super::s18::ResourcePresence {
        resource_presence(self, key)
    }

    pub fn new_with_grants(
        entries: &'a [EndpointEvidence<'a>],
        directory: &SectionDirectory,
        file: &'a [u8],
        expected_census_digests: &[[u8; 32]; 2],
    ) -> Result<Self, CodecError> {
        verify_census(entries, directory, file, Some(expected_census_digests))
    }

    pub fn encode_records_with_grants<W: Write>(
        entries: &[EndpointEvidence<'_>],
        coverage: RecordOutcome,
        grants: &[ReferenceGrants<'_>],
        encoder: &mut Encoder<W>,
    ) -> Result<(), CodecError> {
        write_granted_records(entries, coverage, grants, &mut Encoder::new(Size(0))).map_err(
            |error| match error {
                CodecError::Encode => CodecError::Bound,
                other => other,
            },
        )?;
        write_granted_records(entries, coverage, grants, encoder)
    }
}

fn write_granted_records<W: Write>(
    entries: &[EndpointEvidence<'_>],
    coverage: RecordOutcome,
    grants: &[ReferenceGrants<'_>],
    encoder: &mut Encoder<W>,
) -> Result<(), CodecError> {
    write_records_census(entries, coverage, true, encoder)?;
    grants::write_grants(grants, encoder)
}

pub(in crate::snapshot) fn validate_records(
    bytes: &[u8],
    count: u32,
    region_valid: impl Fn(&str) -> bool,
) -> Result<(), CodecError> {
    let mut decoder = Decoder::new(bytes);
    let grants = match decoder.array().map_err(|_| CodecError::Malformed)? {
        Some(2) => false,
        Some(3) => true,
        _ => return Err(CodecError::Malformed),
    };
    decoder.bool().map_err(|_| CodecError::Malformed)?;
    if count > MAX_RESOURCE_COUNT
        || decoder.array().map_err(|_| CodecError::Malformed)? != Some(u64::from(count))
    {
        return Err(CodecError::Bound);
    }
    let mut previous = None;
    for _ in 0..count {
        if decoder.array().map_err(|_| CodecError::Malformed)? != Some(3) {
            return Err(CodecError::Malformed);
        }
        let endpoint = decode_endpoint(&mut decoder)?;
        if previous.is_some_and(|last| last >= endpoint) || !region_valid(endpoint.region()) {
            return Err(CodecError::Endpoint);
        }
        previous = Some(endpoint);
        validate_map(&mut decoder)?;
        match decoder.datatype().map_err(|_| CodecError::Malformed)? {
            minicbor::data::Type::Null => decoder.null().map_err(|_| CodecError::Malformed)?,
            minicbor::data::Type::Bytes => validate_map(&mut decoder)?,
            minicbor::data::Type::Array => {
                let contexts = decoder
                    .array()
                    .map_err(|_| CodecError::Malformed)?
                    .and_then(|n| usize::try_from(n).ok())
                    .ok_or(CodecError::Bound)?;
                if contexts == 1 || contexts > MAX_BOUND_CONTEXTS {
                    return Err(CodecError::Bound);
                }
                for _ in 0..contexts {
                    validate_map(&mut decoder)?;
                }
            }
            _ => return Err(CodecError::Malformed),
        }
    }
    if grants {
        GrantIndex::decode(&mut decoder)?;
    }
    if decoder.position() != bytes.len() {
        return Err(CodecError::Trailing);
    }
    Ok(())
}

fn validate_map(decoder: &mut Decoder<'_>) -> Result<(), CodecError> {
    let bytes = decoder.bytes().map_err(|_| CodecError::Malformed)?;
    MapRef::from_bytes_bounded(bytes).map_err(|_| CodecError::Malformed)?;
    Ok(())
}

fn write_records_census<W: Write>(
    entries: &[EndpointEvidence<'_>],
    coverage: RecordOutcome,
    has_grants: bool,
    encoder: &mut Encoder<W>,
) -> Result<u32, CodecError> {
    let count = u32::try_from(entries.len()).map_err(|_| CodecError::Bound)?;
    if count > MAX_RESOURCE_COUNT {
        return Err(CodecError::Bound);
    }
    encoder
        .array(if has_grants { 3 } else { 2 })
        .and_then(|out| out.bool(coverage == RecordOutcome::Complete))
        .and_then(|out| out.array(u64::from(count)))
        .map_err(|_| CodecError::Encode)?;
    let mut previous = None;
    let mut emitted_count = 0u32;
    for entry in entries {
        emitted_count = census_count_next(emitted_count).ok_or(CodecError::Bound)?;
        let endpoint = entry.endpoint();
        if previous.is_some_and(|last| last >= endpoint) {
            return Err(CodecError::Resolution);
        }
        previous = Some(endpoint);
        encoder.array(3).map_err(|_| CodecError::Encode)?;
        write_endpoint(encoder, &endpoint)?;
        encoder
            .bytes(entry.observation.record().as_bytes())
            .map_err(|_| CodecError::Encode)?;
        write_contexts(entry, encoder)?;
    }
    Ok(emitted_count)
}

pub(super) fn verify_resolved<'a>(
    from: Endpoint<'a>,
    target: &Reference<'_>,
    provenance: (&str, EdgeSource),
    endpoint: Endpoint<'a>,
    evidence: &EndpointEvidenceSet<'_>,
    budget: &mut ScanBudget,
) -> Result<VerifiedResolution<'a>, CodecError> {
    let before = budget.remaining();
    let source = evidence.get(from).ok_or(CodecError::Resolution)?;
    let scan = if let Some(index) = &evidence.grants {
        let grants = index
            .find(from, provenance, target)?
            .ok_or(CodecError::Resolution)?;
        let exact = Some(endpoint.id());
        let expected = if grants.expected.binary_search(&exact).is_ok() {
            exact
        } else if grants.expected.first() == Some(&None) {
            None
        } else {
            return Err(CodecError::Resolution);
        };
        granted_scan(target, evidence, grants.kinds, expected, budget)?
    } else {
        granted_scan(target, evidence, u64::MAX, None, budget)?
    };
    let CensusScan::Unique(scan) = scan else {
        return Err(CodecError::Resolution);
    };
    let verified = super::decision::verify_unique_endpoint(
        from.parts(),
        Some(source.parts()),
        endpoint.parts(),
        scan,
    )
    .ok_or(CodecError::Resolution)?;
    Ok(VerifiedResolution {
        endpoint: Some(verified),
        authority: evidence.authority,
        scan_bytes: before
            .checked_sub(budget.remaining())
            .ok_or(CodecError::Bound)?,
    })
}

fn kind_lookup_cost(entries: usize, kinds: u64) -> u64 {
    let comparisons = if entries == 0 {
        0
    } else {
        let ceil_log2 = usize::BITS.saturating_sub(entries.saturating_sub(1).leading_zeros());
        u64::from(ceil_log2).saturating_add(1)
    };
    let per_kind = comparisons.saturating_mul(2).saturating_add(1);
    per_kind.saturating_mul(u64::from(kinds.count_ones()))
}

fn eligible<'s, 'e: 's>(
    target: &'s Reference<'s>,
    evidence: &'s EndpointEvidenceSet<'e>,
    kinds: u64,
    exact: Option<&'s str>,
    budget: &mut ScanBudget,
) -> Result<impl Iterator<Item = Range<usize>> + use<'s, 'e>, CodecError> {
    let canonical = target
        .terms()
        .find(|term| term.mode() == RelationTargetMode::CanonicalId)
        .map(ReferenceTerm::value);
    let candidate_kinds = target.candidate_kinds();
    let count = u32::try_from(candidate_kinds.len()).map_err(|_| CodecError::Bound)?;
    let admitted = 1_u64
        .checked_shl(count)
        .map_or(u64::MAX, |limit| limit.saturating_sub(1));
    let kinds = if exact
        .zip(canonical)
        .is_some_and(|(left, right)| left != right)
    {
        0
    } else {
        kinds & admitted
    };
    budget.debit(kind_lookup_cost(evidence.entries.len(), kinds))?;
    let id = exact.or(canonical);
    Ok(candidate_kinds
        .iter()
        .scan(kinds, |mask, &kind| {
            if *mask == 0 {
                return None;
            }
            let included = *mask & 1 != 0;
            *mask >>= 1;
            Some(included.then_some(kind))
        })
        .flatten()
        .map(move |kind| evidence.scope_bounds((target.account(), target.region(), kind), id)))
}

fn matching_row<'e>(
    target: &Reference<'_>,
    evidence: &EndpointEvidenceSet<'e>,
    index: usize,
    budget: &mut ScanBudget,
) -> Result<Option<Endpoint<'e>>, CodecError> {
    budget.debit(1)?;
    if !evidence.is_live(index) {
        return Ok(None);
    }
    let entry = evidence.entries.get(index).ok_or(CodecError::Resolution)?;
    target.matching_endpoint(*entry, budget)
}

enum CensusScan<'a> {
    Zero,
    Unique(super::decision::ExhaustedScan<'a>),
    Ambiguous,
    Indeterminate,
}

fn granted_scan<'e>(
    target: &Reference<'_>,
    evidence: &EndpointEvidenceSet<'e>,
    kinds: u64,
    exact: Option<&str>,
    budget: &mut ScanBudget,
) -> Result<CensusScan<'e>, CodecError> {
    let scopes = eligible(target, evidence, kinds, exact, budget)?;
    scan_rows(target, evidence, scopes, budget, |_| Ok(()))
}

fn scan_rows<'e>(
    target: &Reference<'_>,
    evidence: &EndpointEvidenceSet<'e>,
    scopes: impl Iterator<Item = Range<usize>>,
    budget: &mut ScanBudget,
    mut on_match: impl FnMut(Endpoint<'e>) -> Result<(), CodecError>,
) -> Result<CensusScan<'e>, CodecError> {
    use super::decision::{ScanFailure, ScanProgress, advance_scan, begin_scan};
    let mut ranges = [const { 0..0 }; MAX_CANDIDATES];
    let mut range_count = 0usize;
    let mut scoped_rows = 0usize;
    for range in scopes.filter(|range| !range.is_empty()) {
        scoped_rows = scoped_rows
            .checked_add(range.len())
            .ok_or(CodecError::Bound)?;
        *ranges.get_mut(range_count).ok_or(CodecError::Bound)? = range;
        range_count = range_count.checked_add(1).ok_or(CodecError::Bound)?;
    }
    let mut rows = ranges.iter().take(range_count).cloned().flatten();
    let mut state = begin_scan(scoped_rows).ok_or(CodecError::Bound)?;
    let mut indeterminate = false;
    loop {
        let observed = rows.next().map(|index| {
            matching_row(target, evidence, index, budget)
                .and_then(|found| {
                    if let Some(endpoint) = found {
                        on_match(endpoint)?;
                    }
                    Ok(found.map(Endpoint::parts))
                })
                .map_err(|error| match error {
                    CodecError::Resolution => {
                        indeterminate = true;
                        ScanFailure::Indeterminate
                    }
                    other => ScanFailure::Fatal(other),
                })
        });
        match advance_scan(state, observed) {
            ScanProgress::Continue(next) => state = next,
            ScanProgress::Exhausted(scan) => return Ok(CensusScan::Unique(scan)),
            ScanProgress::Failed(error) => return Err(error),
            ScanProgress::CensusMismatch => return Err(CodecError::Resolution),
            ScanProgress::IndeterminateEnd => return Ok(CensusScan::Indeterminate),
            ScanProgress::NoMatch => return Ok(CensusScan::Zero),
            ScanProgress::Multiple => {
                return scan_ambiguous_tail(
                    target,
                    evidence,
                    rows,
                    budget,
                    indeterminate,
                    &mut on_match,
                );
            }
        }
    }
}

fn scan_ambiguous_tail<'e>(
    target: &Reference<'_>,
    evidence: &EndpointEvidenceSet<'e>,
    mut rows: impl Iterator<Item = usize>,
    budget: &mut ScanBudget,
    indeterminate: bool,
    on_match: &mut impl FnMut(Endpoint<'e>) -> Result<(), CodecError>,
) -> Result<CensusScan<'e>, CodecError> {
    let opaque = rows.try_fold(indeterminate, |opaque, index| {
        match matching_row(target, evidence, index, budget) {
            Ok(Some(endpoint)) => on_match(endpoint).map(|()| opaque),
            Ok(None) => Ok(opaque),
            Err(CodecError::Resolution) => Ok(true),
            Err(error) => Err(error),
        }
    })?;
    Ok(if opaque {
        CensusScan::Indeterminate
    } else {
        CensusScan::Ambiguous
    })
}

pub(super) fn verify_ambiguous<'a>(
    from: Endpoint<'_>,
    target: &Reference<'_>,
    provenance: (&str, EdgeSource),
    candidates: &[Endpoint<'a>],
    evidence: &EndpointEvidenceSet<'_>,
    budget: &mut ScanBudget,
) -> Result<Option<VerifiedResolution<'a>>, CodecError> {
    if evidence.get(from).is_none() {
        return Err(CodecError::Resolution);
    }
    let before = budget.remaining();
    if let Some(index) = &evidence.grants {
        let Some(grants) = index.find(from, provenance, target)? else {
            return Ok(None);
        };
        verify_granted_ambiguity(target, candidates, evidence, grants, budget)?;
    } else {
        verify_legacy_ambiguity(target, candidates, evidence, budget)?;
    }
    Ok(Some(VerifiedResolution {
        endpoint: None,
        authority: evidence.authority,
        scan_bytes: before
            .checked_sub(budget.remaining())
            .ok_or(CodecError::Bound)?,
    }))
}

fn verify_legacy_ambiguity(
    target: &Reference<'_>,
    candidates: &[Endpoint<'_>],
    evidence: &EndpointEvidenceSet<'_>,
    budget: &mut ScanBudget,
) -> Result<(), CodecError> {
    let rows = eligible(target, evidence, u64::MAX, None, budget)?.flatten();
    let mut expected = candidates.iter().copied();
    let mut indeterminate = false;
    for index in rows {
        match matching_row(target, evidence, index, budget) {
            Ok(Some(found)) if expected.next() == Some(found) => {}
            Ok(Some(_)) => return Err(CodecError::Resolution),
            Ok(None) => {}
            Err(CodecError::Resolution) => indeterminate = true,
            Err(error) => return Err(error),
        }
    }
    if indeterminate || expected.next().is_some() {
        return Err(CodecError::Resolution);
    }
    Ok(())
}

fn verify_granted_ambiguity(
    target: &Reference<'_>,
    candidates: &[Endpoint<'_>],
    evidence: &EndpointEvidenceSet<'_>,
    grants: &grants::GrantSet<'_>,
    budget: &mut ScanBudget,
) -> Result<(), CodecError> {
    let expected_count = u32::try_from(candidates.len()).map_err(|_| CodecError::Bound)?;
    let wildcard = grants.expected.first() == Some(&None)
        && candidates.iter().any(|candidate| {
            grants
                .expected
                .binary_search(&Some(candidate.id()))
                .is_err()
        });
    let all_matches = if wildcard {
        candidate_bits(target, candidates, evidence, grants.kinds, None, budget)?
    } else {
        let mut union = 0_u64;
        for (index, candidate) in candidates.iter().enumerate() {
            if union & (1_u64 << index) != 0 {
                continue;
            }
            let exact = Some(candidate.id());
            if grants.expected.binary_search(&exact).is_err() {
                return Err(CodecError::Resolution);
            }
            let matches =
                candidate_bits(target, candidates, evidence, grants.kinds, exact, budget)?;
            if matches.count_ones() < 2 {
                return Err(CodecError::Resolution);
            }
            union |= matches;
        }
        union
    };
    if all_matches.count_ones() != expected_count {
        return Err(CodecError::Resolution);
    }
    Ok(())
}

fn candidate_bits(
    target: &Reference<'_>,
    candidates: &[Endpoint<'_>],
    evidence: &EndpointEvidenceSet<'_>,
    kinds: u64,
    exact: Option<&str>,
    budget: &mut ScanBudget,
) -> Result<u64, CodecError> {
    let scopes = eligible(target, evidence, kinds, exact, budget)?;
    let mut bits = 0_u64;
    let scan = scan_rows(target, evidence, scopes, budget, |found| {
        let index = candidates
            .binary_search(&found)
            .map_err(|_| CodecError::Resolution)?;
        let bit = 1_u64
            .checked_shl(u32::try_from(index).map_err(|_| CodecError::Bound)?)
            .ok_or(CodecError::Bound)?;
        bits |= bit;
        Ok(())
    })?;
    match scan {
        CensusScan::Zero | CensusScan::Unique(_) | CensusScan::Ambiguous => Ok(bits),
        CensusScan::Indeterminate => Err(CodecError::Resolution),
    }
}

fn write_contexts<W: Write>(
    entry: &EndpointEvidence<'_>,
    encoder: &mut Encoder<W>,
) -> Result<(), CodecError> {
    let Some(contexts) = entry.bound_contexts else {
        encoder.null().map_err(|_| CodecError::Encode)?;
        return Ok(());
    };
    if contexts.len() > MAX_BOUND_CONTEXTS {
        return Err(CodecError::Bound);
    }
    if contexts
        .iter()
        .any(|context| context.owner != entry.observation.key())
    {
        return Err(CodecError::Resolution);
    }
    match contexts {
        [] => {
            encoder.array(0).map_err(|_| CodecError::Encode)?;
        }
        [context] => {
            encoder
                .bytes(context.bytes)
                .map_err(|_| CodecError::Encode)?;
        }
        multiple => {
            encoder
                .array(u64::try_from(multiple.len()).map_err(|_| CodecError::Bound)?)
                .map_err(|_| CodecError::Encode)?;
            for context in multiple {
                encoder
                    .bytes(context.bytes)
                    .map_err(|_| CodecError::Encode)?;
            }
        }
    }
    Ok(())
}
