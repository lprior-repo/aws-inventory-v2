use super::*;

pub(super) fn mode_code(mode: RelationTargetMode) -> u8 {
    match mode {
        RelationTargetMode::SelectedFields => 0,
        RelationTargetMode::SelectedRootText => 1,
        RelationTargetMode::BoundContextFields => 2,
        RelationTargetMode::BoundContextRootText => 3,
        RelationTargetMode::CanonicalId => 4,
    }
}

pub(super) fn mode_from_code(code: u8) -> Option<RelationTargetMode> {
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

pub(super) fn provenance_code(source: EdgeSource) -> u8 {
    match source {
        EdgeSource::Model => PROVENANCE_MODEL,
        EdgeSource::ReviewedRule => PROVENANCE_REVIEWED_RULE,
        EdgeSource::InferredExact => PROVENANCE_INFERRED_EXACT,
    }
}

pub(super) fn provenance_from_code(code: u8) -> Option<EdgeSource> {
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

pub(super) fn write_endpoint<W: Write>(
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

pub(super) fn decode_endpoint<'a>(decoder: &mut Decoder<'a>) -> Result<Endpoint<'a>, CodecError> {
    if decoder.array().map_err(|_| CodecError::Malformed)? != Some(4) {
        return Err(CodecError::Malformed);
    }
    let account = read_text(decoder, 12, CodecError::Endpoint)?;
    let region = read_text(decoder, 64, CodecError::Endpoint)?;
    let kind = read_text(decoder, 256, CodecError::Endpoint)?;
    let id = read_text(decoder, 4096, CodecError::Endpoint)?;
    Endpoint::new(account, region, kind, id)
}

pub(super) fn decode_outcome<'a>(
    decoder: &mut Decoder<'a>,
) -> Result<ReferenceOutcome<'a>, CodecError> {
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
    let relation = read_text(decoder, 128, CodecError::Relation)?;
    let provenance = provenance_from_code(decoder.u8().map_err(|_| CodecError::Malformed)?)
        .ok_or(CodecError::Provenance)?;
    let target = decode_reference(decoder)?;
    let resolution = decode_resolution(decoder, &target, status)?;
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
    for _ in 0..evidence_count {
        evidence_keys.push(read_text(
            decoder,
            MAX_EVIDENCE_KEY_BYTES,
            CodecError::Evidence,
        )?);
    }
    let order = validate_evidence_keys(relation, &evidence_keys)?;
    Ok(ReferenceOutcome {
        from,
        relation,
        provenance,
        target,
        resolution,
        evidence_keys: EvidenceKeys {
            values: evidence_keys.into_boxed_slice(),
            order,
        },
        verified: None,
    })
}

pub(super) fn decode_resolution<'a>(
    decoder: &mut Decoder<'a>,
    target: &Reference<'_>,
    status: u8,
) -> Result<Resolution<'a>, CodecError> {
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
    if status != STATUS_UNRESOLVED && !target.terms_consistent() {
        return Err(CodecError::Resolution);
    }
    match status {
        STATUS_RESOLVED => decode_candidate(decoder, target).map(Resolution::Resolved),
        STATUS_AMBIGUOUS => decode_candidates(decoder, target, count).map(Resolution::Ambiguous),
        STATUS_UNRESOLVED => Ok(Resolution::Unresolved),
        _ => Err(CodecError::Resolution),
    }
}

pub(super) fn decode_candidates<'a>(
    decoder: &mut Decoder<'a>,
    target: &Reference<'_>,
    count: usize,
) -> Result<Box<[Endpoint<'a>]>, CodecError> {
    let mut candidates = Vec::new();
    candidates
        .try_reserve_exact(count)
        .map_err(|_| CodecError::Bound)?;
    for _ in 0..count {
        let candidate = decode_candidate(decoder, target)?;
        if candidates
            .last()
            .is_some_and(|previous| previous >= &candidate)
        {
            return Err(CodecError::Resolution);
        }
        candidates.push(candidate);
    }
    Ok(candidates.into_boxed_slice())
}

pub(super) fn decode_candidate<'a>(
    decoder: &mut Decoder<'a>,
    target: &Reference<'_>,
) -> Result<Endpoint<'a>, CodecError> {
    let candidate = decode_endpoint(decoder).map_err(|_| CodecError::Resolution)?;
    if !target.terms_scope_and_canonical_match(&candidate) {
        return Err(CodecError::Resolution);
    }
    Ok(candidate)
}
