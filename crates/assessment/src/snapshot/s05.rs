#[cfg(test)]
use super::s01::{SectionCodec, SectionFrame};
use super::{
    s01::{MAX_SECTION_BYTES, SectionDirectory, SectionKind},
    s06::{AuthoritySnapshot, MAX_RESOURCE_COUNT, RecordOutcome},
};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{
    AccountId, EdgeSource, Kind, Observation, Region, Relation, ResourceId, ResourceKey,
};
use inventory_core::record::{FieldId, MapRef, SCALAR_ITEM_NAME, ValueRef, scalar_item};
use minicbor::{Decoder, Encoder, encode::Write};
#[cfg(test)]
use sha2::{Digest, Sha256};

#[path = "s05/decision.rs"]
mod decision;
mod native_census;
mod records;
mod resolution_status;
pub(super) use records::validate_records;
pub use records::{ReferenceGrantKey, ReferenceGrants};
use records::{ScanBudget, write_records};
pub use resolution_status::ResolutionStatus;
#[cfg(test)]
#[path = "../../test_support/census.rs"]
mod census;
mod section;
mod terms;
#[cfg(test)]
mod tests;
mod wire;
pub use section::ReferenceSection;
pub use terms::{MAX_COMPONENTS, ReferenceTerm};
use terms::{decode_reference, read_text, validate_reference_parts, write_reference};
use wire::{
    decode_endpoint, decode_outcome, mode_code, mode_from_code, provenance_code, write_endpoint,
};

pub use self::decision::{
    MAX_CANDIDATES, MAX_EVIDENCE_KEY_BYTES, MAX_EVIDENCE_KEYS, MAX_PATH_FIELDS, MAX_SECTION_ENTRIES,
};
use self::decision::{
    PROVENANCE_INFERRED_EXACT, PROVENANCE_MODEL, PROVENANCE_REVIEWED_RULE, STATUS_AMBIGUOUS,
    STATUS_RESOLVED, STATUS_UNRESOLVED, ambiguous_admitted, candidate_kind_admitted,
    evidence_admitted, evidence_count_admitted, path_admitted, provenance_admitted,
    resolution_admitted, resolution_shape_admitted, status_admitted, target_mode_admitted,
    traceable_sources,
};

#[cfg(kani)]
#[path = "s05/proofs.rs"]
mod proofs;

const VERSION: u8 = 1;
pub const MAX_BOUND_CONTEXTS: usize = 4_096;

#[cfg(any(test, kani))]
const RESOLVED_WIRE: &[u8] = b"\x88\x01\x01\x84l123456789012ius-east-1ga::b::caxelinks\x02\
    \x87l123456789012ius-east-1ga::b::c\x04\x80ay\x81ga::b::c\
    \x81\x84l123456789012ius-east-1ga::b::cay\x82aaab";

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum CodecError {
    #[error("invalid endpoint")]
    Endpoint,
    #[error("invalid reference target")]
    Target,
    #[error("invalid relation")]
    Relation,
    #[error("invalid evidence keys")]
    Evidence,
    #[error("invalid reference resolution")]
    Resolution,
    #[error("invalid provenance")]
    Provenance,
    #[error("unsupported version")]
    Version,
    #[error("malformed CBOR")]
    Malformed,
    #[error("trailing CBOR data")]
    Trailing,
    #[error("section bound exceeded")]
    Bound,
    #[error("encoding failed")]
    Encode,
}

cbor_errors!(CodecError, Malformed);

impl CodecError {
    fn remap_encode(self, replacement: Self) -> Self {
        match self {
            Self::Encode => replacement,
            Self::Endpoint
            | Self::Target
            | Self::Relation
            | Self::Evidence
            | Self::Resolution
            | Self::Provenance
            | Self::Version
            | Self::Malformed
            | Self::Trailing
            | Self::Bound => self,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Endpoint<'a> {
    account: &'a str,
    region: &'a str,
    kind: &'a str,
    id: &'a str,
}

impl<'a> Endpoint<'a> {
    pub fn new(
        account: &'a str,
        region: &'a str,
        kind: &'a str,
        id: &'a str,
    ) -> Result<Self, CodecError> {
        if !AccountId::is_valid(account)
            || !Region::is_valid(region)
            || !Kind::is_valid(kind)
            || !ResourceId::is_valid(id)
        {
            return Err(CodecError::Endpoint);
        }
        Ok(Self {
            account,
            region,
            kind,
            id,
        })
    }

    #[must_use]
    pub fn account(&self) -> &'a str {
        self.account
    }
    #[must_use]
    pub fn region(&self) -> &'a str {
        self.region
    }
    #[must_use]
    pub fn kind(&self) -> &'a str {
        self.kind
    }
    #[must_use]
    pub fn id(&self) -> &'a str {
        self.id
    }

    pub(super) fn from_key(key: &'a ResourceKey) -> Self {
        Self::from_parts(decision::EndpointKey(
            key.account.as_str(),
            key.region.as_str(),
            key.kind.as_str(),
            key.id.as_str(),
        ))
    }

    fn from_parts(
        decision::EndpointKey(account, region, kind, id): decision::EndpointKey<'a>,
    ) -> Self {
        Self {
            account,
            region,
            kind,
            id,
        }
    }

    fn parts(self) -> decision::EndpointKey<'a> {
        decision::EndpointKey(self.account, self.region, self.kind, self.id)
    }

    pub fn resource_key(&self) -> Result<ResourceKey, CodecError> {
        Ok(ResourceKey {
            account: AccountId::parse(self.account).map_err(|_| CodecError::Endpoint)?,
            region: Region::parse(self.region).map_err(|_| CodecError::Endpoint)?,
            kind: Kind::parse(self.kind).map_err(|_| CodecError::Endpoint)?,
            id: ResourceId::parse(self.id).map_err(|_| CodecError::Endpoint)?,
        })
    }
}

#[derive(Clone, Copy)]
pub struct BoundContext<'a> {
    owner: &'a ResourceKey,
    bytes: &'a [u8],
    root: MapRef<'a>,
}

impl<'a> BoundContext<'a> {
    pub fn new(facet: &'a Observation) -> Result<Self, CodecError> {
        let bytes = facet.record().as_bytes();
        let root = MapRef::from_bytes_bounded(bytes).map_err(|_| CodecError::Resolution)?;
        Ok(Self {
            owner: facet.key(),
            bytes,
            root,
        })
    }
}

#[derive(Clone, Copy)]
pub struct EndpointEvidence<'a> {
    observation: &'a Observation,
    bound_contexts: Option<&'a [BoundContext<'a>]>,
}

impl<'a> EndpointEvidence<'a> {
    #[must_use]
    pub fn new(observation: &'a Observation, bound_contexts: &'a [BoundContext<'a>]) -> Self {
        Self {
            observation,
            bound_contexts: Some(bound_contexts),
        }
    }

    #[must_use]
    pub fn endpoint(&self) -> Endpoint<'a> {
        Endpoint::from_key(self.observation.key())
    }

    fn scope_and_id(&self) -> ((&'a str, &'a str, &'a str), &'a str) {
        let endpoint = self.endpoint();
        (
            (endpoint.account, endpoint.region, endpoint.kind),
            endpoint.id,
        )
    }
}

#[derive(Clone, Copy)]
pub(crate) struct OperationScope<'query> {
    pub(crate) account: &'query str,
    pub(crate) region: &'query str,
    pub(crate) service: &'query str,
    pub(crate) operation: &'query str,
    pub(crate) sweep_id: &'query str,
}

pub struct EndpointEvidenceSet<'a> {
    entries: &'a [EndpointEvidence<'a>],
    authority: [[u8; 32]; 2],
    native_authority: Option<AuthoritySnapshot<'a>>,
    retired: records::CensusMembers,
    grants: Option<records::GrantIndex<'a>>,
}

impl<'a> EndpointEvidenceSet<'a> {
    pub fn new(
        entries: &'a [EndpointEvidence<'a>],
        authoritative_directory: &SectionDirectory,
        file: &'a [u8],
    ) -> Result<Self, CodecError> {
        records::verify_census(entries, authoritative_directory, file, None)
    }

    pub(crate) fn new_for_complete_snapshot(
        entries: &'a [EndpointEvidence<'a>],
        authoritative_directory: &SectionDirectory,
        file: &'a [u8],
    ) -> Result<Self, CodecError> {
        let records = authoritative_directory
            .verify(SectionKind::Records, file)
            .map_err(|_| CodecError::Resolution)?;
        if records.frame.version != VERSION {
            return Err(CodecError::Version);
        }
        let census_digests = [
            records.frame.digest,
            authoritative_directory
                .verify(SectionKind::Authority, file)
                .map_err(|_| CodecError::Resolution)?
                .frame
                .digest,
        ];
        match records.bytes.first() {
            Some(0x82) => records::verify_census(entries, authoritative_directory, file, None),
            Some(0x83) => records::verify_census(
                entries,
                authoritative_directory,
                file,
                Some(&census_digests),
            ),
            _ => Err(CodecError::Resolution),
        }
    }

    pub(crate) fn native_member_index(&self, endpoint: &Endpoint<'_>) -> Option<u32> {
        records::native_member_index(self, endpoint)
    }

    pub(crate) fn native_authority(&self) -> Option<&AuthoritySnapshot<'a>> {
        self.native_authority.as_ref()
    }

    pub(crate) fn census_entry(
        &self,
        endpoint: &Endpoint<'_>,
    ) -> Option<(usize, &EndpointEvidence<'a>)> {
        let Ok(index) = self
            .entries
            .binary_search_by(|entry| entry.endpoint().cmp(endpoint))
        else {
            return None;
        };
        Some((index, self.entries.get(index)?))
    }

    pub(crate) fn live_observation(&self, key: &ResourceKey) -> Option<&'a Observation> {
        let endpoint = Endpoint::from_key(key);
        let (index, entry) = self.census_entry(&endpoint)?;
        self.retired.is_live(index).then_some(entry.observation)
    }

    pub(crate) fn live_observations(&self) -> impl Iterator<Item = &'a Observation> + Clone + '_ {
        self.entries
            .iter()
            .enumerate()
            .filter_map(move |(index, entry)| {
                self.retired.is_live(index).then_some(entry.observation)
            })
    }

    pub fn encode_records<W: Write>(
        entries: &[EndpointEvidence<'_>],
        coverage: RecordOutcome,
        encoder: &mut Encoder<W>,
    ) -> Result<(), CodecError> {
        write_records(entries, coverage, &mut Encoder::new(Size(0)))
            .map_err(|error| error.remap_encode(CodecError::Bound))?;
        write_records(entries, coverage, encoder)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReferenceScope<'a> {
    account: &'a str,
    region: &'a str,
    kind: &'a str,
}

impl<'a> ReferenceScope<'a> {
    #[must_use]
    pub const fn new(account: &'a str, region: &'a str, kind: &'a str) -> Self {
        Self {
            account,
            region,
            kind,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reference<'a> {
    account: &'a str,
    region: &'a str,
    kind: &'a str,
    primary: ReferenceTerm<'a>,
    candidate_kinds: Box<[&'a str]>,
    components: Box<[ReferenceTerm<'a>]>,
}

impl<'a> Reference<'a> {
    pub fn new(
        scope: &ReferenceScope<'a>,
        mode: RelationTargetMode,
        path: &[u32],
        value: &'a str,
        candidate_kinds: &[&'a str],
    ) -> Result<Self, CodecError> {
        validate_reference_parts(scope.account, scope.region, scope.kind, candidate_kinds)?;
        Ok(Self {
            account: scope.account,
            region: scope.region,
            kind: scope.kind,
            primary: ReferenceTerm::new(mode, path, value)?,
            candidate_kinds: copy_bounded(candidate_kinds)?,
            components: Box::default(),
        })
    }

    pub fn with_components(
        mut self,
        mut terms: Vec<ReferenceTerm<'a>>,
    ) -> Result<Self, CodecError> {
        if terms.len() > MAX_COMPONENTS {
            return Err(CodecError::Target);
        }
        if terms.len() != terms.capacity() {
            let mut bounded = Vec::new();
            bounded
                .try_reserve_exact(terms.len())
                .map_err(|_| CodecError::Bound)?;
            bounded.append(&mut terms);
            terms = bounded;
        }
        self.components = terms.into_boxed_slice();
        Ok(self)
    }

    #[must_use]
    pub fn components(&self) -> &[ReferenceTerm<'a>] {
        &self.components
    }

    #[must_use]
    pub fn account(&self) -> &'a str {
        self.account
    }
    #[must_use]
    pub fn region(&self) -> &'a str {
        self.region
    }
    #[must_use]
    pub fn kind(&self) -> &'a str {
        self.kind
    }
    #[must_use]
    pub fn mode(&self) -> RelationTargetMode {
        self.primary.mode()
    }
    #[must_use]
    pub fn path(&self) -> &[u32] {
        self.primary.path()
    }
    #[must_use]
    pub fn value(&self) -> &'a str {
        self.primary.value()
    }
    #[must_use]
    pub fn candidate_kinds(&self) -> &[&'a str] {
        &self.candidate_kinds
    }

    fn terms_consistent(&self) -> bool {
        !self.components.iter().enumerate().any(|(index, right)| {
            std::iter::once(&self.primary)
                .chain(self.components.iter().take(index))
                .any(|left| {
                    decision::terms_conflict(
                        (mode_code(left.mode()), mode_code(right.mode())),
                        paths_overlap(left.path(), right.path()),
                        left.path() == right.path(),
                        left.value(),
                        right.value(),
                    )
                })
        })
    }

    fn terms_scope_and_canonical_match(&self, endpoint: &Endpoint<'_>) -> bool {
        decision::matches_scope(
            &(self.account, self.region),
            &(endpoint.account, endpoint.region),
            self.candidate_kinds.binary_search(&endpoint.kind).is_ok(),
        ) && self.terms().all(|term| {
            term.mode() != RelationTargetMode::CanonicalId || canonical_matches(term, endpoint)
        })
    }

    fn terms(&self) -> impl Iterator<Item = &ReferenceTerm<'a>> + Clone {
        std::iter::once(&self.primary).chain(self.components.iter())
    }

    fn matching_endpoint<'e>(
        &self,
        evidence: &EndpointEvidence<'e>,
        budget: &mut ScanBudget,
    ) -> Result<Option<Endpoint<'e>>, CodecError> {
        let endpoint = evidence.endpoint();
        let root = evidence.observation.record().root();
        let selected = self.terms().filter(|term| !is_bound(term.mode()));
        let matches = terms::all_match(selected, |term| match term.mode() {
            RelationTargetMode::CanonicalId => Ok(canonical_matches(term, &endpoint)),
            RelationTargetMode::SelectedFields
            | RelationTargetMode::SelectedRootText
            | RelationTargetMode::BoundContextFields
            | RelationTargetMode::BoundContextRootText => {
                text_matches(term, root, &TraversalSource::Record(*evidence), budget)
            }
        });
        match matches {
            Ok(false) => Ok(None),
            Ok(true) | Err(CodecError::Resolution) => {
                if self.bound_context_matches(evidence.bound_contexts, budget)? {
                    matches.map(|_| Some(endpoint))
                } else {
                    Ok(None)
                }
            }
            Err(error) => Err(error),
        }
    }

    fn bound_context_matches(
        &self,
        contexts: Option<&[BoundContext<'_>]>,
        budget: &mut ScanBudget,
    ) -> Result<bool, CodecError> {
        let bound_terms = self.terms().filter(|term| is_bound(term.mode()));
        if bound_terms.clone().next().is_none() {
            return Ok(true);
        }
        let mut indeterminate = false;
        for context in contexts.ok_or(CodecError::Resolution)? {
            match terms::all_match(bound_terms.clone(), |term| {
                text_matches(
                    term,
                    context.root,
                    &TraversalSource::Context(*context),
                    budget,
                )
            }) {
                Ok(true) => return Ok(true),
                Ok(false) => {}
                Err(CodecError::Resolution) => indeterminate = true,
                Err(error) => return Err(error),
            }
        }
        if indeterminate {
            Err(CodecError::Resolution)
        } else {
            Ok(false)
        }
    }
}

#[derive(Clone, Copy)]
enum TraversalSource<'a> {
    Record(EndpointEvidence<'a>),
    Context(BoundContext<'a>),
}

impl TraversalSource<'_> {
    fn charge(&self, budget: &mut ScanBudget) -> Result<(), CodecError> {
        match self {
            Self::Record(entry) => budget.charge_record(entry),
            Self::Context(context) => budget.charge_context(context),
        }
    }
}

fn canonical_matches(term: &ReferenceTerm<'_>, endpoint: &Endpoint<'_>) -> bool {
    decision::matches_term(term.value(), Some(endpoint.id))
}

fn text_matches(
    term: &ReferenceTerm<'_>,
    root: MapRef<'_>,
    source: &TraversalSource<'_>,
    budget: &mut ScanBudget,
) -> Result<bool, CodecError> {
    let value = match term.mode() {
        RelationTargetMode::SelectedRootText => {
            source.charge(budget)?;
            scalar_item(root).map_err(|_| CodecError::Resolution)?
        }
        RelationTargetMode::BoundContextRootText => {
            source.charge(budget)?;
            root.get_name(SCALAR_ITEM_NAME)
                .map_err(|_| CodecError::Resolution)?
        }
        RelationTargetMode::SelectedFields | RelationTargetMode::BoundContextFields => {
            field_value_at(root, term.path(), source, budget)?
        }
        RelationTargetMode::CanonicalId => return Err(CodecError::Target),
    };
    let actual = match value {
        Some(ValueRef::Text(text)) => Some(text),
        _ => None,
    };
    Ok(decision::matches_term(term.value(), actual))
}

fn paths_overlap(left: &[u32], right: &[u32]) -> bool {
    if left.is_empty() || right.is_empty() {
        left.is_empty() && right.is_empty()
    } else {
        left.starts_with(right) || right.starts_with(left)
    }
}

fn is_bound(mode: RelationTargetMode) -> bool {
    matches!(
        mode,
        RelationTargetMode::BoundContextFields | RelationTargetMode::BoundContextRootText
    )
}

fn field_value_at<'a>(
    root: MapRef<'a>,
    path: &[u32],
    source: &TraversalSource<'_>,
    budget: &mut ScanBudget,
) -> Result<Option<ValueRef<'a>>, CodecError> {
    let (last, parents) = path.split_last().ok_or(CodecError::Target)?;
    let mut parent = root;
    for field in parents {
        let Some(ValueRef::Map(child)) = field_at(parent, *field, source, budget)? else {
            return Ok(None);
        };
        parent = child;
    }
    field_at(parent, *last, source, budget)
}

fn field_at<'a>(
    root: MapRef<'a>,
    field: u32,
    source: &TraversalSource<'_>,
    budget: &mut ScanBudget,
) -> Result<Option<ValueRef<'a>>, CodecError> {
    let resolved_field = FieldId::new(field).map_err(|_| CodecError::Target)?;
    source.charge(budget)?;
    root.get_field(resolved_field)
        .map_err(|_| CodecError::Resolution)
}

pub type Resolution<'a> = decision::ResolverOutcome<Endpoint<'a>, Box<[Endpoint<'a>]>>;

impl Resolution<'_> {
    pub fn status_code(&self) -> u8 {
        match self {
            Self::Resolved(_) => STATUS_RESOLVED,
            Self::Ambiguous(_) => STATUS_AMBIGUOUS,
            Self::Unresolved => STATUS_UNRESOLVED,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct EvidenceEdge<'a>(decision::EvidenceProjection<'a, EdgeSource>);

impl std::fmt::Debug for EvidenceEdge<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("EvidenceEdge")
            .field("from", &self.from())
            .field("to", &self.to())
            .field("relation", &self.relation())
            .field("provenance", &self.provenance())
            .field("evidence_keys", &self.evidence_keys())
            .finish()
    }
}

impl<'a> EvidenceEdge<'a> {
    #[must_use]
    pub fn from(&self) -> Endpoint<'a> {
        Endpoint::from_parts(self.0.from)
    }
    #[must_use]
    pub fn to(&self) -> Endpoint<'a> {
        Endpoint::from_parts(self.0.to)
    }
    #[must_use]
    pub fn relation(&self) -> &'a str {
        self.0.relation
    }
    #[must_use]
    pub fn provenance(&self) -> EdgeSource {
        self.0.provenance
    }
    #[must_use]
    pub fn evidence_keys(&self) -> &'a [&'a str] {
        self.0.evidence_keys
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OrderedUniqueEvidence {
    Single,
    Multiple,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct EvidenceKeys<'a> {
    values: Box<[&'a str]>,
    order: OrderedUniqueEvidence,
}

#[derive(Debug)]
pub struct ReferenceOutcome<'a> {
    from: Endpoint<'a>,
    relation: &'a str,
    provenance: EdgeSource,
    target: Reference<'a>,
    resolution: Resolution<'a>,
    evidence_keys: EvidenceKeys<'a>,
    verified: Option<VerifiedClaim<'a>>,
}

#[derive(Clone, Debug)]
struct VerifiedClaim<'a> {
    endpoint: Option<decision::VerifiedEndpoint<'a>>,
    authority: [[u8; 32]; 2],
    scan_bytes: u64,
    standalone: bool,
}

#[derive(Clone, Debug)]
struct VerifiedResolution<'a> {
    endpoint: Option<decision::VerifiedEndpoint<'a>>,
    authority: [[u8; 32]; 2],
    scan_bytes: u64,
}

impl PartialEq for ReferenceOutcome<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.from == other.from
            && self.relation == other.relation
            && self.provenance == other.provenance
            && self.target == other.target
            && self.resolution == other.resolution
            && self.evidence_keys == other.evidence_keys
    }
}

impl Eq for ReferenceOutcome<'_> {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReferenceRelation<'a> {
    relation: &'a str,
    provenance: EdgeSource,
}

impl<'a> ReferenceRelation<'a> {
    #[must_use]
    pub const fn new(relation: &'a str, provenance: EdgeSource) -> Self {
        Self {
            relation,
            provenance,
        }
    }
}

impl<'a> ReferenceOutcome<'a> {
    fn new(
        from: &Endpoint<'a>,
        relation: &ReferenceRelation<'a>,
        target: Reference<'a>,
        resolution: Resolution<'a>,
        evidence_keys: &[&'a str],
    ) -> Result<Self, CodecError> {
        let order = validate_evidence_keys(relation.relation, evidence_keys)?;
        if !resolution_valid(&target, &resolution) {
            return Err(CodecError::Resolution);
        }
        Ok(Self {
            from: *from,
            relation: relation.relation,
            provenance: relation.provenance,
            target,
            resolution,
            evidence_keys: EvidenceKeys {
                values: copy_bounded(evidence_keys)?,
                order,
            },
            verified: None,
        })
    }

    pub fn resolved(
        from: Endpoint<'a>,
        relation: &ReferenceRelation<'a>,
        target: Reference<'a>,
        to: Endpoint<'a>,
        evidence_keys: &[&'a str],
    ) -> Result<Self, CodecError> {
        Self::new(
            &from,
            relation,
            target,
            Resolution::Resolved(to),
            evidence_keys,
        )
    }

    pub fn resolved_with_evidence(
        from: Endpoint<'a>,
        relation: &ReferenceRelation<'a>,
        target: Reference<'a>,
        to: Endpoint<'a>,
        evidence: &(&EndpointEvidenceSet<'_>, &[&'a str]),
    ) -> Result<Self, CodecError> {
        Self::resolved(from, relation, target, to, evidence.1)?.revalidate(evidence.0)
    }

    pub fn ambiguous(
        from: Endpoint<'a>,
        relation: &ReferenceRelation<'a>,
        target: Reference<'a>,
        candidates: &[Endpoint<'a>],
        evidence_keys: &[&'a str],
    ) -> Result<Self, CodecError> {
        let order = validate_evidence_keys(relation.relation, evidence_keys)?;
        if !ambiguous_valid(&target, candidates) {
            return Err(CodecError::Resolution);
        }
        Ok(Self {
            from,
            relation: relation.relation,
            provenance: relation.provenance,
            target,
            resolution: Resolution::Ambiguous(copy_bounded(candidates)?),
            evidence_keys: EvidenceKeys {
                values: copy_bounded(evidence_keys)?,
                order,
            },
            verified: None,
        })
    }

    pub fn ambiguous_with_evidence(
        from: Endpoint<'a>,
        relation: &ReferenceRelation<'a>,
        target: Reference<'a>,
        candidates: &[Endpoint<'a>],
        evidence: &(&EndpointEvidenceSet<'_>, &[&'a str]),
    ) -> Result<Self, CodecError> {
        Self::ambiguous(from, relation, target, candidates, evidence.1)?.revalidate(evidence.0)
    }

    pub fn unresolved(
        from: Endpoint<'a>,
        relation: &ReferenceRelation<'a>,
        target: Reference<'a>,
        evidence_keys: &[&'a str],
    ) -> Result<Self, CodecError> {
        Self::new(
            &from,
            relation,
            target,
            Resolution::Unresolved,
            evidence_keys,
        )
    }

    #[must_use]
    pub fn from(&self) -> Endpoint<'a> {
        self.from
    }
    #[must_use]
    pub fn relation(&self) -> &'a str {
        self.relation
    }
    #[must_use]
    pub fn provenance(&self) -> EdgeSource {
        self.provenance
    }
    #[must_use]
    pub fn target(&self) -> &Reference<'a> {
        &self.target
    }
    #[must_use]
    pub fn resolution(&self) -> ResolutionStatus {
        match (&self.resolution, &self.verified) {
            (Resolution::Unresolved, _) => ResolutionStatus::Unresolved,
            (Resolution::Resolved(_), Some(_)) => ResolutionStatus::VerifiedResolved,
            (Resolution::Ambiguous(_), Some(_)) => ResolutionStatus::VerifiedAmbiguous,
            _ => ResolutionStatus::UnverifiedClaim,
        }
    }
    #[must_use]
    pub fn claimed_resolution(&self) -> &Resolution<'a> {
        &self.resolution
    }
    #[must_use]
    pub fn evidence_keys(&self) -> &[&'a str] {
        &self.evidence_keys.values
    }

    pub(crate) fn proof_metadata_eq(&self, other: &Self) -> bool {
        match (&self.verified, &other.verified) {
            (None, None) => true,
            (Some(left), Some(right)) => {
                let endpoints_match = match (&left.endpoint, &right.endpoint) {
                    (None, None) => true,
                    (Some(present_left), Some(present_right)) => {
                        present_left.same_verified_endpoint(present_right)
                    }
                    _ => false,
                };
                endpoints_match
                    && left.authority == right.authority
                    && left.scan_bytes == right.scan_bytes
                    && left.standalone == right.standalone
            }
            _ => false,
        }
    }

    #[must_use]
    pub fn evidence_traceable(&self) -> bool {
        self.resolution() == ResolutionStatus::VerifiedResolved
            && self.evidence_keys.order == OrderedUniqueEvidence::Multiple
    }

    #[must_use]
    pub fn edge(&self) -> Option<EvidenceEdge<'_>> {
        self.edge_matching(None)
    }

    fn edge_matching(&self, key: Option<&str>) -> Option<EvidenceEdge<'_>> {
        let proof = self.verified.as_ref().filter(|proof| proof.standalone)?;
        self.project_verified_edge(key, proof)
    }

    fn project_verified_edge(
        &self,
        key: Option<&str>,
        proof: &VerifiedClaim<'a>,
    ) -> Option<EvidenceEdge<'_>> {
        decision::project_edge(
            proof.endpoint.as_ref(),
            self.relation,
            self.provenance,
            self.evidence_keys(),
            key,
        )
        .map(EvidenceEdge)
    }

    pub fn encode<W: Write>(&self, encoder: &mut Encoder<W>) -> Result<(), CodecError> {
        self.write(encoder)
    }

    pub fn encode_to_vec(&self) -> Result<Vec<u8>, CodecError> {
        let mut size = Encoder::new(Size(0));
        self.write(&mut size).map_err(|_| CodecError::Bound)?;
        let encoded_size = size.into_writer().0;
        let mut output = Vec::new();
        output
            .try_reserve_exact(encoded_size)
            .map_err(|_| CodecError::Bound)?;
        {
            let mut encoder = Encoder::new(&mut output);
            self.write(&mut encoder)?;
        }
        Ok(output)
    }

    fn write<W: Write>(&self, encoder: &mut Encoder<W>) -> Result<(), CodecError> {
        encoder.array(8).map_err(|_| CodecError::Encode)?;
        encoder.u8(VERSION).map_err(|_| CodecError::Encode)?;
        encoder
            .u8(self.resolution.status_code())
            .map_err(|_| CodecError::Encode)?;
        write_endpoint(encoder, &self.from)?;
        encoder.str(self.relation).map_err(|_| CodecError::Encode)?;
        encoder
            .u8(provenance_code(self.provenance))
            .map_err(|_| CodecError::Encode)?;
        write_reference(encoder, &self.target)?;
        match &self.resolution {
            Resolution::Resolved(endpoint) => {
                encoder.array(1).map_err(|_| CodecError::Encode)?;
                write_endpoint(encoder, endpoint)?;
            }
            Resolution::Ambiguous(candidates) => {
                encoder
                    .array(u64::try_from(candidates.len()).map_err(|_| CodecError::Encode)?)
                    .map_err(|_| CodecError::Encode)?;
                for candidate in candidates.iter() {
                    write_endpoint(encoder, candidate)?;
                }
            }
            Resolution::Unresolved => {
                encoder.array(0).map_err(|_| CodecError::Encode)?;
            }
        }
        encoder
            .array(u64::try_from(self.evidence_keys().len()).map_err(|_| CodecError::Encode)?)
            .map_err(|_| CodecError::Encode)?;
        for key in self.evidence_keys() {
            encoder.str(key).map_err(|_| CodecError::Encode)?;
        }
        Ok(())
    }

    pub fn decode(input: &'a [u8]) -> Result<Self, CodecError> {
        check_size(input.len())?;
        let mut decoder = Decoder::new(input);
        let outcome = decode_outcome(&mut decoder)?;
        if decoder.position() != input.len() {
            return Err(CodecError::Trailing);
        }
        Ok(outcome)
    }

    pub fn decode_with_evidence(
        input: &'a [u8],
        endpoint_evidence: &EndpointEvidenceSet<'_>,
    ) -> Result<Self, CodecError> {
        Self::decode(input)?.revalidate(endpoint_evidence)
    }

    pub fn revalidate(mut self, evidence: &EndpointEvidenceSet<'_>) -> Result<Self, CodecError> {
        let mut budget = ScanBudget::new();
        let before = budget.remaining();
        self.verified = self.verify_resolution(evidence, &mut budget)?;
        if let Some(grants) = &evidence.grants {
            grants.verify_complete(std::slice::from_ref(&self), evidence, &mut budget, false)?;
            self.mark_standalone(before, &budget)?;
        }
        Ok(self)
    }

    fn verify_resolution(
        &self,
        evidence: &EndpointEvidenceSet<'_>,
        budget: &mut ScanBudget,
    ) -> Result<Option<VerifiedClaim<'a>>, CodecError> {
        let verified = match &self.resolution {
            Resolution::Resolved(endpoint) => records::verify_resolved(
                (&self.from, &self.target),
                &(self.relation, self.provenance),
                endpoint,
                evidence,
                budget,
            )
            .map(Some),
            Resolution::Ambiguous(candidates) => records::verify_ambiguous(
                self.from,
                &self.target,
                (self.relation, self.provenance),
                candidates,
                evidence,
                budget,
            ),
            Resolution::Unresolved => Ok(None),
        }?;
        Ok(verified.map(|proof| VerifiedClaim {
            endpoint: proof.endpoint,
            authority: proof.authority,
            scan_bytes: proof.scan_bytes,
            standalone: evidence.grants.is_none(),
        }))
    }

    fn mark_standalone(&mut self, before: u64, budget: &ScanBudget) -> Result<(), CodecError> {
        if let Some(proof) = &mut self.verified {
            proof.scan_bytes = before
                .checked_sub(budget.remaining())
                .ok_or(CodecError::Bound)?;
            proof.standalone = true;
        }
        Ok(())
    }
}

fn check_size(bytes: usize) -> Result<(), CodecError> {
    if u64::try_from(bytes).map_err(|_| CodecError::Bound)? > MAX_SECTION_BYTES {
        return Err(CodecError::Bound);
    }
    Ok(())
}

struct Size(usize);

impl Write for Size {
    type Error = CodecError;

    fn write_all(&mut self, bytes: &[u8]) -> Result<(), CodecError> {
        self.0 = self.0.checked_add(bytes.len()).ok_or(CodecError::Bound)?;
        check_size(self.0)
    }
}

fn valid_evidence_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= MAX_EVIDENCE_KEY_BYTES
        && key.bytes().all(|byte| (0x21..=0x7e).contains(&byte))
}

fn validate_evidence_keys(
    relation: &str,
    evidence_keys: &[&str],
) -> Result<OrderedUniqueEvidence, CodecError> {
    if !Relation::is_valid(relation) {
        return Err(CodecError::Relation);
    }
    if !evidence_count_admitted(evidence_keys.len()) {
        return Err(CodecError::Evidence);
    }
    let mut ordered_unique = true;
    let mut previous: Option<&str> = None;
    for &key in evidence_keys.iter() {
        if !valid_evidence_key(key) {
            return Err(CodecError::Evidence);
        }
        if previous.is_some_and(|last| last >= key) {
            ordered_unique = false;
        }
        previous = Some(key);
    }
    if !evidence_admitted(evidence_keys.len(), ordered_unique) {
        return Err(CodecError::Evidence);
    }
    if traceable_sources(evidence_keys.len(), ordered_unique) {
        Ok(OrderedUniqueEvidence::Multiple)
    } else {
        Ok(OrderedUniqueEvidence::Single)
    }
}

fn copy_bounded<T: Copy>(items: &[T]) -> Result<Box<[T]>, CodecError> {
    let mut output = Vec::new();
    output
        .try_reserve_exact(items.len())
        .map_err(|_| CodecError::Bound)?;
    output.extend_from_slice(items);
    Ok(output.into_boxed_slice())
}

fn resolution_valid(target: &Reference<'_>, resolution: &Resolution<'_>) -> bool {
    match resolution {
        Resolution::Resolved(endpoint) => {
            target.terms_consistent() && target.terms_scope_and_canonical_match(endpoint)
        }
        Resolution::Ambiguous(candidates) => ambiguous_valid(target, candidates),
        Resolution::Unresolved => resolution_admitted(STATUS_UNRESOLVED, 0, true),
    }
}

fn ambiguous_valid(target: &Reference<'_>, candidates: &[Endpoint<'_>]) -> bool {
    resolution_shape_admitted(STATUS_AMBIGUOUS, candidates.len())
        && target.terms_consistent()
        && ambiguous_admitted(
            candidates.len(),
            candidates
                .iter()
                .zip(candidates.iter().skip(1))
                .all(|(left, right)| left < right)
                && candidates
                    .iter()
                    .all(|candidate| target.terms_scope_and_canonical_match(candidate)),
        )
}
