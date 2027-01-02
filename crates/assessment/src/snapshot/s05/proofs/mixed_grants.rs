use super::{
    ACCOUNT, CodecError, EdgeSource, Endpoint, EndpointEvidence, KEYS, KIND, OTHER_KIND, REGION,
    Reference, ReferenceGrantKey, ReferenceGrants, ReferenceOutcome, ReferenceRelation,
    ReferenceScope, ReferenceSection, RelationTargetMode, Resolution, ResolutionStatus, ResourceId,
    assert_evidence_edges, endpoint, observed_text, pinned_snapshot,
};

#[derive(kani::Arbitrary)]
enum Claims {
    Complete,
    OmitAmbiguity,
    OmitUnique,
}

#[kani::proof]
#[kani::unwind(257)]
fn pinned_mixed_exact_grants_require_both_outcomes_and_project_only_unique() {
    let claims = kani::any();
    let result = match claims {
        Claims::Complete => mixed_exact_reload(Claims::Complete),
        Claims::OmitAmbiguity => mixed_exact_reload(Claims::OmitAmbiguity),
        Claims::OmitUnique => mixed_exact_reload(Claims::OmitUnique),
    };
    assert_eq!(result, Ok(()));
    kani::cover!(
        matches!(claims, Claims::Complete) && result.is_ok(),
        "both exact outcomes reload"
    );
    kani::cover!(
        matches!(claims, Claims::OmitAmbiguity) && result.is_ok(),
        "omitting x rejects"
    );
    kani::cover!(
        matches!(claims, Claims::OmitUnique) && result.is_ok(),
        "omitting y rejects"
    );
}

fn mixed_exact_reload(claims: Claims) -> Result<(), CodecError> {
    let source = endpoint("s")?;
    let first = endpoint("x")?;
    let second = Endpoint::new(ACCOUNT, REGION, OTHER_KIND, "x")?;
    let unique = endpoint("y")?;
    let observations = [
        observed_text(source, "s")?,
        observed_text(first, "v")?,
        observed_text(unique, "v")?,
        observed_text(second, "v")?,
    ];
    let entries = observations
        .each_ref()
        .map(|observation| EndpointEvidence::new(observation, &[]));
    let selector = Reference::new(
        &ReferenceScope::new(ACCOUNT, REGION, KIND),
        RelationTargetMode::SelectedRootText,
        &[],
        "v",
        &[KIND, OTHER_KIND],
    )?;
    let x = ResourceId::parse(first.id()).map_err(|_| CodecError::Target)?;
    let y = ResourceId::parse(unique.id()).map_err(|_| CodecError::Target)?;
    let grants = [ReferenceGrants {
        key: ReferenceGrantKey::new(source, "uses", EdgeSource::Model, &selector)?,
        kind_mask: 3,
        expected: &[Some(&x), Some(&y)],
    }];
    let candidates = [first, second];
    let section = mixed_claim_section(&claims, source, selector, &candidates, unique)?;
    let (directory, file) = pinned_snapshot(&entries, &grants, Some(&section))?;
    let [records, authority, edges] = directory.frames() else {
        return Err(CodecError::Resolution);
    };
    let census_pins = [records.digest, authority.digest];
    let reloaded = ReferenceSection::decode_from_snapshot_with_grants(
        &directory,
        &file,
        &entries,
        &census_pins,
        &edges.digest,
    );
    if matches!(claims, Claims::Complete) {
        assert_mixed_outcomes(&reloaded?, source, &candidates, unique)?;
    } else {
        assert_eq!(reloaded, Err(CodecError::Resolution));
    }
    Ok(())
}

fn mixed_claim_section<'a>(
    claims: &Claims,
    source: Endpoint<'a>,
    selector: Reference<'a>,
    candidates: &[Endpoint<'a>],
    unique: Endpoint<'a>,
) -> Result<ReferenceSection<'a>, CodecError> {
    let ambiguity = |target| {
        ReferenceOutcome::ambiguous(
            source,
            &ReferenceRelation::new("uses", EdgeSource::Model),
            target,
            candidates,
            KEYS,
        )
    };
    let resolved = |target| {
        ReferenceOutcome::resolved(
            source,
            &ReferenceRelation::new("uses", EdgeSource::Model),
            target,
            unique,
            KEYS,
        )
    };
    ReferenceSection::new(match claims {
        Claims::Complete => vec![ambiguity(selector.clone())?, resolved(selector)?],
        Claims::OmitAmbiguity => vec![resolved(selector)?],
        Claims::OmitUnique => vec![ambiguity(selector)?],
    })
}

fn assert_mixed_outcomes(
    section: &ReferenceSection<'_>,
    source: Endpoint<'_>,
    candidates: &[Endpoint<'_>],
    unique: Endpoint<'_>,
) -> Result<(), CodecError> {
    let [ambiguous, resolved] = section.entries() else {
        return Err(CodecError::Resolution);
    };
    assert_eq!(ambiguous.resolution(), ResolutionStatus::VerifiedAmbiguous);
    let Resolution::Ambiguous(retained) = ambiguous.claimed_resolution() else {
        return Err(CodecError::Resolution);
    };
    assert_eq!(retained.as_ref(), candidates);
    assert_eq!(ambiguous.evidence_keys(), KEYS);
    assert!(ambiguous.edge().is_none());
    assert!(!ambiguous.evidence_traceable());
    assert_eq!(resolved.resolution(), ResolutionStatus::VerifiedResolved);
    assert_eq!(resolved.claimed_resolution(), &Resolution::Resolved(unique));
    assert!(resolved.evidence_traceable());
    assert_evidence_edges(section, source, &[unique]);
    Ok(())
}
