use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{
    AccountId, EdgeSource, Kind, Region, Relation, ResourceId, ResourceKey,
};
use inventory_core::record::FieldId;
use minicbor::{Decoder, Encoder, encode::Write};

#[path = "s05/decision.rs"]
mod decision;

pub use self::decision::{
    MAX_CANDIDATES, MAX_EVIDENCE_KEY_BYTES, MAX_EVIDENCE_KEYS, MAX_PATH_FIELDS, MAX_SECTION_ENTRIES,
};
use self::decision::{
    PROVENANCE_INFERRED_EXACT, PROVENANCE_MODEL, PROVENANCE_REVIEWED_RULE, STATUS_AMBIGUOUS,
    STATUS_RESOLVED, STATUS_UNRESOLVED, ambiguous_admitted, candidate_kind_admitted,
    endpoint_matches, evidence_admitted, evidence_count_admitted, path_admitted,
    provenance_admitted, resolution_admitted, resolution_shape_admitted, resolved_outcome_admitted,
    status_admitted, target_mode_admitted, traceable_sources,
};

#[cfg(kani)]
#[path = "s05/proofs.rs"]
mod proofs;

const VERSION: u8 = 1;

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
        AccountId::parse(account).map_err(|_| CodecError::Endpoint)?;
        Region::parse(region).map_err(|_| CodecError::Endpoint)?;
        Kind::parse(kind).map_err(|_| CodecError::Endpoint)?;
        ResourceId::parse(id).map_err(|_| CodecError::Endpoint)?;
        Ok(Self {
            account,
            region,
            kind,
            id,
        })
    }

    pub fn account(&self) -> &'a str {
        self.account
    }
    pub fn region(&self) -> &'a str {
        self.region
    }
    pub fn kind(&self) -> &'a str {
        self.kind
    }
    pub fn id(&self) -> &'a str {
        self.id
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reference<'a> {
    account: &'a str,
    region: &'a str,
    kind: &'a str,
    mode: RelationTargetMode,
    path: Box<[u32]>,
    value: &'a str,
    candidate_kinds: Box<[&'a str]>,
}

impl<'a> Reference<'a> {
    pub fn new(
        account: &'a str,
        region: &'a str,
        kind: &'a str,
        mode: RelationTargetMode,
        path: &[u32],
        value: &'a str,
        candidate_kinds: &[&'a str],
    ) -> Result<Self, CodecError> {
        validate_reference_parts(account, region, kind, mode, path, value, candidate_kinds)?;
        Ok(Self {
            account,
            region,
            kind,
            mode,
            path: path.to_vec().into_boxed_slice(),
            value,
            candidate_kinds: candidate_kinds.to_vec().into_boxed_slice(),
        })
    }

    fn from_parts(
        account: &'a str,
        region: &'a str,
        kind: &'a str,
        mode: RelationTargetMode,
        path: Box<[u32]>,
        value: &'a str,
        candidate_kinds: Box<[&'a str]>,
    ) -> Result<Self, CodecError> {
        validate_reference_parts(account, region, kind, mode, &path, value, &candidate_kinds)?;
        Ok(Self {
            account,
            region,
            kind,
            mode,
            path,
            value,
            candidate_kinds,
        })
    }

    pub fn account(&self) -> &'a str {
        self.account
    }
    pub fn region(&self) -> &'a str {
        self.region
    }
    pub fn kind(&self) -> &'a str {
        self.kind
    }
    pub fn mode(&self) -> RelationTargetMode {
        self.mode
    }
    pub fn path(&self) -> &[u32] {
        &self.path
    }
    pub fn value(&self) -> &'a str {
        self.value
    }
    pub fn candidate_kinds(&self) -> &[&'a str] {
        &self.candidate_kinds
    }

    fn matches(&self, endpoint: &Endpoint<'_>) -> bool {
        let account_matches = endpoint.account == self.account;
        let region_matches = endpoint.region == self.region;
        let kind_matches = self
            .candidate_kinds
            .iter()
            .any(|kind| *kind == endpoint.kind);
        let canonical_matches = endpoint.id == self.value;
        endpoint_matches(
            mode_code(self.mode),
            account_matches,
            region_matches,
            kind_matches,
            canonical_matches,
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Resolution<'a> {
    Resolved(Endpoint<'a>),
    Ambiguous(Box<[Endpoint<'a>]>),
    Unresolved,
}

impl Resolution<'_> {
    pub fn status_code(&self) -> u8 {
        match self {
            Self::Resolved(_) => STATUS_RESOLVED,
            Self::Ambiguous(_) => STATUS_AMBIGUOUS,
            Self::Unresolved => STATUS_UNRESOLVED,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EvidenceEdge<'a> {
    from: Endpoint<'a>,
    to: Endpoint<'a>,
    relation: &'a str,
    provenance: EdgeSource,
    evidence_keys: &'a [&'a str],
}

impl<'a> EvidenceEdge<'a> {
    pub fn from(&self) -> Endpoint<'a> {
        self.from
    }
    pub fn to(&self) -> Endpoint<'a> {
        self.to
    }
    pub fn relation(&self) -> &'a str {
        self.relation
    }
    pub fn provenance(&self) -> EdgeSource {
        self.provenance
    }
    pub fn evidence_keys(&self) -> &'a [&'a str] {
        self.evidence_keys
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReferenceOutcome<'a> {
    from: Endpoint<'a>,
    relation: &'a str,
    provenance: EdgeSource,
    target: Reference<'a>,
    resolution: Resolution<'a>,
    evidence_keys: Box<[&'a str]>,
}

impl<'a> ReferenceOutcome<'a> {
    pub fn new(
        from: Endpoint<'a>,
        relation: &'a str,
        provenance: EdgeSource,
        target: Reference<'a>,
        resolution: Resolution<'a>,
        evidence_keys: &[&'a str],
    ) -> Result<Self, CodecError> {
        validate_outcome_parts(relation, evidence_keys, &target, &resolution)?;
        Ok(Self {
            from,
            relation,
            provenance,
            target,
            resolution,
            evidence_keys: evidence_keys.to_vec().into_boxed_slice(),
        })
    }

    fn from_parts(
        from: Endpoint<'a>,
        relation: &'a str,
        provenance: EdgeSource,
        target: Reference<'a>,
        resolution: Resolution<'a>,
        evidence_keys: Box<[&'a str]>,
    ) -> Result<Self, CodecError> {
        validate_outcome_parts(relation, &evidence_keys, &target, &resolution)?;
        Ok(Self {
            from,
            relation,
            provenance,
            target,
            resolution,
            evidence_keys,
        })
    }

    pub fn resolved(
        from: Endpoint<'a>,
        relation: &'a str,
        provenance: EdgeSource,
        target: Reference<'a>,
        to: Endpoint<'a>,
        evidence_keys: &[&'a str],
    ) -> Result<Self, CodecError> {
        Self::new(
            from,
            relation,
            provenance,
            target,
            Resolution::Resolved(to),
            evidence_keys,
        )
    }

    pub fn ambiguous(
        from: Endpoint<'a>,
        relation: &'a str,
        provenance: EdgeSource,
        target: Reference<'a>,
        candidates: &[Endpoint<'a>],
        evidence_keys: &[&'a str],
    ) -> Result<Self, CodecError> {
        if candidates.len() > MAX_CANDIDATES {
            return Err(CodecError::Resolution);
        }
        Self::new(
            from,
            relation,
            provenance,
            target,
            Resolution::Ambiguous(candidates.to_vec().into_boxed_slice()),
            evidence_keys,
        )
    }

    pub fn unresolved(
        from: Endpoint<'a>,
        relation: &'a str,
        provenance: EdgeSource,
        target: Reference<'a>,
        evidence_keys: &[&'a str],
    ) -> Result<Self, CodecError> {
        Self::new(
            from,
            relation,
            provenance,
            target,
            Resolution::Unresolved,
            evidence_keys,
        )
    }

    pub fn from(&self) -> Endpoint<'a> {
        self.from
    }
    pub fn relation(&self) -> &'a str {
        self.relation
    }
    pub fn provenance(&self) -> EdgeSource {
        self.provenance
    }
    pub fn target(&self) -> &Reference<'a> {
        &self.target
    }
    pub fn resolution(&self) -> &Resolution<'a> {
        &self.resolution
    }
    pub fn evidence_keys(&self) -> &[&'a str] {
        &self.evidence_keys
    }

    pub fn evidence_traceable(&self) -> bool {
        let ordered_unique = self
            .evidence_keys
            .iter()
            .zip(self.evidence_keys.iter().skip(1))
            .all(|(left, right)| left < right);
        traceable_sources(self.evidence_keys.len(), ordered_unique)
    }

    pub fn edge(&self) -> Option<EvidenceEdge<'_>> {
        match &self.resolution {
            Resolution::Resolved(to) => Some(EvidenceEdge {
                from: self.from,
                to: *to,
                relation: self.relation,
                provenance: self.provenance,
                evidence_keys: &self.evidence_keys,
            }),
            Resolution::Ambiguous(_) | Resolution::Unresolved => None,
        }
    }

    fn validate(&self) -> Result<(), CodecError> {
        Relation::parse(self.relation).map_err(|_| CodecError::Relation)?;
        let ordered_unique = self
            .evidence_keys
            .iter()
            .zip(self.evidence_keys.iter().skip(1))
            .all(|(left, right)| left < right);
        if !self.evidence_keys.iter().all(|key| valid_evidence_key(key))
            || !evidence_admitted(self.evidence_keys.len(), ordered_unique)
        {
            return Err(CodecError::Evidence);
        }
        if !resolution_valid(&self.target, &self.resolution) {
            return Err(CodecError::Resolution);
        }
        Ok(())
    }

    pub fn encode<W: Write>(&self, encoder: &mut Encoder<W>) -> Result<(), CodecError> {
        self.validate()?;
        self.write(encoder)
    }

    pub fn encode_to_vec(&self) -> Result<Vec<u8>, CodecError> {
        self.validate()?;
        let mut output = Vec::new();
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
            .array(u64::try_from(self.evidence_keys.len()).map_err(|_| CodecError::Encode)?)
            .map_err(|_| CodecError::Encode)?;
        for key in self.evidence_keys.iter() {
            encoder.str(key).map_err(|_| CodecError::Encode)?;
        }
        Ok(())
    }

    pub fn decode(input: &'a [u8]) -> Result<Self, CodecError> {
        let mut decoder = Decoder::new(input);
        let outcome = decode_outcome(&mut decoder)?;
        if decoder.position() != input.len() {
            return Err(CodecError::Trailing);
        }
        Ok(outcome)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReferenceSection<'a> {
    entries: Box<[ReferenceOutcome<'a>]>,
}

impl<'a> ReferenceSection<'a> {
    pub fn new(entries: Vec<ReferenceOutcome<'a>>) -> Result<Self, CodecError> {
        if entries.len() > MAX_SECTION_ENTRIES {
            return Err(CodecError::Bound);
        }
        Ok(Self {
            entries: entries.into_boxed_slice(),
        })
    }

    pub fn entries(&self) -> &[ReferenceOutcome<'a>] {
        &self.entries
    }

    fn validate(&self) -> Result<(), CodecError> {
        if self.entries.len() > MAX_SECTION_ENTRIES {
            return Err(CodecError::Bound);
        }
        for entry in self.entries.iter() {
            entry.validate()?;
        }
        Ok(())
    }

    pub fn encode<W: Write>(&self, encoder: &mut Encoder<W>) -> Result<(), CodecError> {
        self.validate()?;
        self.write(encoder)
    }

    pub fn encode_to_vec(&self) -> Result<Vec<u8>, CodecError> {
        self.validate()?;
        let mut output = Vec::new();
        {
            let mut encoder = Encoder::new(&mut output);
            self.write(&mut encoder)?;
        }
        Ok(output)
    }

    fn write<W: Write>(&self, encoder: &mut Encoder<W>) -> Result<(), CodecError> {
        encoder.array(3).map_err(|_| CodecError::Encode)?;
        encoder.u8(VERSION).map_err(|_| CodecError::Encode)?;
        encoder
            .u32(u32::try_from(self.entries.len()).map_err(|_| CodecError::Bound)?)
            .map_err(|_| CodecError::Encode)?;
        encoder
            .array(u64::try_from(self.entries.len()).map_err(|_| CodecError::Encode)?)
            .map_err(|_| CodecError::Encode)?;
        for entry in self.entries.iter() {
            entry.write(encoder)?;
        }
        Ok(())
    }

    pub fn decode(input: &'a [u8]) -> Result<Self, CodecError> {
        let mut decoder = Decoder::new(input);
        if decoder.array().map_err(|_| CodecError::Malformed)? != Some(3) {
            return Err(CodecError::Malformed);
        }
        if decoder.u8().map_err(|_| CodecError::Malformed)? != VERSION {
            return Err(CodecError::Version);
        }
        let count = usize::try_from(decoder.u32().map_err(|_| CodecError::Malformed)?)
            .map_err(|_| CodecError::Bound)?;
        if count > MAX_SECTION_ENTRIES {
            return Err(CodecError::Bound);
        }
        let declared = u64::try_from(count).map_err(|_| CodecError::Bound)?;
        if decoder.array().map_err(|_| CodecError::Malformed)? != Some(declared) {
            return Err(CodecError::Malformed);
        }
        let mut entries = Vec::new();
        entries
            .try_reserve_exact(count)
            .map_err(|_| CodecError::Bound)?;
        for _ in 0..count {
            entries.push(decode_outcome(&mut decoder)?);
        }
        if decoder.position() != input.len() {
            return Err(CodecError::Trailing);
        }
        Self::new(entries)
    }
}

fn validate_reference_parts(
    account: &str,
    region: &str,
    kind: &str,
    mode: RelationTargetMode,
    path: &[u32],
    value: &str,
    candidate_kinds: &[&str],
) -> Result<(), CodecError> {
    AccountId::parse(account).map_err(|_| CodecError::Target)?;
    Region::parse(region).map_err(|_| CodecError::Target)?;
    Kind::parse(kind).map_err(|_| CodecError::Target)?;
    ResourceId::parse(value).map_err(|_| CodecError::Target)?;
    if !path_admitted(mode_code(mode), path.len()) {
        return Err(CodecError::Target);
    }
    for id in path.iter() {
        FieldId::new(*id).map_err(|_| CodecError::Target)?;
    }
    let mut ordered_unique = true;
    let mut contains_primary = false;
    let mut previous: Option<&str> = None;
    for &candidate in candidate_kinds.iter() {
        Kind::parse(candidate).map_err(|_| CodecError::Target)?;
        if previous.is_some_and(|last| last >= candidate) {
            ordered_unique = false;
        }
        contains_primary |= candidate == kind;
        previous = Some(candidate);
    }
    if !candidate_kind_admitted(candidate_kinds.len(), ordered_unique, contains_primary) {
        return Err(CodecError::Target);
    }
    Ok(())
}

fn valid_evidence_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= MAX_EVIDENCE_KEY_BYTES
        && key.bytes().all(|byte| (0x21..=0x7e).contains(&byte))
}

fn validate_outcome_parts(
    relation: &str,
    evidence_keys: &[&str],
    target: &Reference<'_>,
    resolution: &Resolution<'_>,
) -> Result<(), CodecError> {
    Relation::parse(relation).map_err(|_| CodecError::Relation)?;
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
    if !resolution_valid(target, resolution) {
        return Err(CodecError::Resolution);
    }
    Ok(())
}

fn reference_valid(target: &Reference<'_>) -> bool {
    validate_reference_parts(
        target.account,
        target.region,
        target.kind,
        target.mode,
        &target.path,
        target.value,
        &target.candidate_kinds,
    )
    .is_ok()
}

fn endpoint_valid(endpoint: &Endpoint<'_>) -> bool {
    Endpoint::new(
        endpoint.account,
        endpoint.region,
        endpoint.kind,
        endpoint.id,
    )
    .is_ok()
}

fn resolution_valid(target: &Reference<'_>, resolution: &Resolution<'_>) -> bool {
    let target_valid = reference_valid(target);
    match resolution {
        Resolution::Resolved(endpoint) => {
            let endpoint_ok = endpoint_valid(endpoint);
            let account_matches = endpoint.account == target.account;
            let region_matches = endpoint.region == target.region;
            let kind_matches = target
                .candidate_kinds
                .iter()
                .any(|kind| *kind == endpoint.kind);
            let canonical_matches = endpoint.id == target.value;
            let resolved_valid = target_valid
                && endpoint_ok
                && account_matches
                && region_matches
                && kind_matches
                && (mode_code(target.mode) != 4 || canonical_matches);
            resolution_admitted(STATUS_RESOLVED, 1, resolved_valid)
                && resolved_outcome_admitted(
                    target_valid,
                    endpoint_ok,
                    account_matches,
                    region_matches,
                    kind_matches,
                    mode_code(target.mode),
                    canonical_matches,
                )
        }
        Resolution::Ambiguous(candidates) => {
            let valid_distinct = target_valid
                && candidates
                    .iter()
                    .zip(candidates.iter().skip(1))
                    .all(|(left, right)| left < right)
                && candidates.iter().all(|candidate| target.matches(candidate));
            let ambiguous_ok = ambiguous_admitted(candidates.len(), valid_distinct);
            resolution_admitted(STATUS_AMBIGUOUS, candidates.len(), ambiguous_ok)
        }
        Resolution::Unresolved => resolution_admitted(STATUS_UNRESOLVED, 0, target_valid),
    }
}

fn mode_code(mode: RelationTargetMode) -> u8 {
    match mode {
        RelationTargetMode::SelectedFields => 0,
        RelationTargetMode::SelectedRootText => 1,
        RelationTargetMode::BoundContextFields => 2,
        RelationTargetMode::BoundContextRootText => 3,
        RelationTargetMode::CanonicalId => 4,
    }
}

fn mode_from_code(code: u8) -> Option<RelationTargetMode> {
    if !target_mode_admitted(code) {
        return None;
    }
    match code {
        0 => Some(RelationTargetMode::SelectedFields),
        1 => Some(RelationTargetMode::SelectedRootText),
        2 => Some(RelationTargetMode::BoundContextFields),
        3 => Some(RelationTargetMode::BoundContextRootText),
        4 => Some(RelationTargetMode::CanonicalId),
        _ => None,
    }
}

fn provenance_code(source: EdgeSource) -> u8 {
    match source {
        EdgeSource::Model => PROVENANCE_MODEL,
        EdgeSource::ReviewedRule => PROVENANCE_REVIEWED_RULE,
        EdgeSource::InferredExact => PROVENANCE_INFERRED_EXACT,
    }
}

fn provenance_from_code(code: u8) -> Option<EdgeSource> {
    if !provenance_admitted(code) {
        return None;
    }
    match code {
        PROVENANCE_MODEL => Some(EdgeSource::Model),
        PROVENANCE_REVIEWED_RULE => Some(EdgeSource::ReviewedRule),
        PROVENANCE_INFERRED_EXACT => Some(EdgeSource::InferredExact),
        _ => None,
    }
}

fn write_endpoint<W: Write>(
    encoder: &mut Encoder<W>,
    endpoint: &Endpoint<'_>,
) -> Result<(), CodecError> {
    encoder.array(4).map_err(|_| CodecError::Encode)?;
    encoder
        .str(endpoint.account)
        .map_err(|_| CodecError::Encode)?;
    encoder
        .str(endpoint.region)
        .map_err(|_| CodecError::Encode)?;
    encoder.str(endpoint.kind).map_err(|_| CodecError::Encode)?;
    encoder.str(endpoint.id).map_err(|_| CodecError::Encode)?;
    Ok(())
}

fn decode_endpoint<'a>(decoder: &mut Decoder<'a>) -> Result<Endpoint<'a>, CodecError> {
    if decoder.array().map_err(|_| CodecError::Malformed)? != Some(4) {
        return Err(CodecError::Malformed);
    }
    let account = decoder.str().map_err(|_| CodecError::Malformed)?;
    let region = decoder.str().map_err(|_| CodecError::Malformed)?;
    let kind = decoder.str().map_err(|_| CodecError::Malformed)?;
    let id = decoder.str().map_err(|_| CodecError::Malformed)?;
    Endpoint::new(account, region, kind, id)
}

fn write_reference<W: Write>(
    encoder: &mut Encoder<W>,
    target: &Reference<'_>,
) -> Result<(), CodecError> {
    encoder.array(7).map_err(|_| CodecError::Encode)?;
    encoder
        .str(target.account)
        .map_err(|_| CodecError::Encode)?;
    encoder.str(target.region).map_err(|_| CodecError::Encode)?;
    encoder.str(target.kind).map_err(|_| CodecError::Encode)?;
    encoder
        .u8(mode_code(target.mode))
        .map_err(|_| CodecError::Encode)?;
    encoder
        .array(u64::try_from(target.path.len()).map_err(|_| CodecError::Encode)?)
        .map_err(|_| CodecError::Encode)?;
    for id in target.path.iter() {
        encoder.u32(*id).map_err(|_| CodecError::Encode)?;
    }
    encoder.str(target.value).map_err(|_| CodecError::Encode)?;
    encoder
        .array(u64::try_from(target.candidate_kinds.len()).map_err(|_| CodecError::Encode)?)
        .map_err(|_| CodecError::Encode)?;
    for kind in target.candidate_kinds.iter() {
        encoder.str(kind).map_err(|_| CodecError::Encode)?;
    }
    Ok(())
}

fn decode_reference<'a>(decoder: &mut Decoder<'a>) -> Result<Reference<'a>, CodecError> {
    if decoder.array().map_err(|_| CodecError::Malformed)? != Some(7) {
        return Err(CodecError::Malformed);
    }
    let account = decoder.str().map_err(|_| CodecError::Malformed)?;
    let region = decoder.str().map_err(|_| CodecError::Malformed)?;
    let kind = decoder.str().map_err(|_| CodecError::Malformed)?;
    let mode = mode_from_code(decoder.u8().map_err(|_| CodecError::Malformed)?)
        .ok_or(CodecError::Target)?;
    let path_count = usize::try_from(
        decoder
            .array()
            .map_err(|_| CodecError::Malformed)?
            .ok_or(CodecError::Malformed)?,
    )
    .map_err(|_| CodecError::Target)?;
    if path_count > MAX_PATH_FIELDS {
        return Err(CodecError::Target);
    }
    let mut path = Vec::new();
    path.try_reserve_exact(path_count)
        .map_err(|_| CodecError::Target)?;
    for _ in 0..path_count {
        path.push(decoder.u32().map_err(|_| CodecError::Malformed)?);
    }
    let value = decoder.str().map_err(|_| CodecError::Malformed)?;
    let kind_count = usize::try_from(
        decoder
            .array()
            .map_err(|_| CodecError::Malformed)?
            .ok_or(CodecError::Malformed)?,
    )
    .map_err(|_| CodecError::Target)?;
    if kind_count > MAX_CANDIDATES {
        return Err(CodecError::Target);
    }
    let mut candidate_kinds = Vec::new();
    candidate_kinds
        .try_reserve_exact(kind_count)
        .map_err(|_| CodecError::Target)?;
    for _ in 0..kind_count {
        candidate_kinds.push(decoder.str().map_err(|_| CodecError::Malformed)?);
    }
    Reference::from_parts(
        account,
        region,
        kind,
        mode,
        path.into_boxed_slice(),
        value,
        candidate_kinds.into_boxed_slice(),
    )
}

fn decode_outcome<'a>(decoder: &mut Decoder<'a>) -> Result<ReferenceOutcome<'a>, CodecError> {
    if decoder.array().map_err(|_| CodecError::Malformed)? != Some(8) {
        return Err(CodecError::Malformed);
    }
    if decoder.u8().map_err(|_| CodecError::Malformed)? != VERSION {
        return Err(CodecError::Version);
    }
    let status = decoder.u8().map_err(|_| CodecError::Malformed)?;
    if !status_admitted(status) {
        return Err(CodecError::Resolution);
    }
    let from = decode_endpoint(decoder)?;
    let relation = decoder.str().map_err(|_| CodecError::Malformed)?;
    let provenance = provenance_from_code(decoder.u8().map_err(|_| CodecError::Malformed)?)
        .ok_or(CodecError::Provenance)?;
    let target = decode_reference(decoder)?;
    let count = usize::try_from(
        decoder
            .array()
            .map_err(|_| CodecError::Malformed)?
            .ok_or(CodecError::Malformed)?,
    )
    .map_err(|_| CodecError::Resolution)?;
    if !resolution_shape_admitted(status, count) {
        return Err(CodecError::Resolution);
    }
    let resolution = match status {
        STATUS_RESOLVED => {
            Resolution::Resolved(decode_endpoint(decoder).map_err(|_| CodecError::Resolution)?)
        }
        STATUS_AMBIGUOUS => {
            let mut candidates = Vec::new();
            candidates
                .try_reserve_exact(count)
                .map_err(|_| CodecError::Resolution)?;
            for _ in 0..count {
                candidates.push(decode_endpoint(decoder).map_err(|_| CodecError::Resolution)?);
            }
            Resolution::Ambiguous(candidates.into_boxed_slice())
        }
        STATUS_UNRESOLVED => Resolution::Unresolved,
        _ => return Err(CodecError::Resolution),
    };
    let evidence_count = usize::try_from(
        decoder
            .array()
            .map_err(|_| CodecError::Malformed)?
            .ok_or(CodecError::Malformed)?,
    )
    .map_err(|_| CodecError::Evidence)?;
    if !evidence_count_admitted(evidence_count) {
        return Err(CodecError::Evidence);
    }
    let mut evidence_keys = Vec::new();
    evidence_keys
        .try_reserve_exact(evidence_count)
        .map_err(|_| CodecError::Evidence)?;
    let mut ordered_unique = true;
    let mut previous: Option<&str> = None;
    for _ in 0..evidence_count {
        let key = decoder.str().map_err(|_| CodecError::Malformed)?;
        if !valid_evidence_key(key) {
            return Err(CodecError::Evidence);
        }
        if previous.is_some_and(|last| last >= key) {
            ordered_unique = false;
        }
        previous = Some(key);
        evidence_keys.push(key);
    }
    if !evidence_admitted(evidence_count, ordered_unique) {
        return Err(CodecError::Evidence);
    }
    ReferenceOutcome::from_parts(
        from,
        relation,
        provenance,
        target,
        resolution,
        evidence_keys.into_boxed_slice(),
    )
}
