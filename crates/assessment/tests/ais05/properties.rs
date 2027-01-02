use crate::support::{
    ACCOUNTS, REGIONS, RELATIONS, committed, lookup, prop_failure, test_mode, test_provenance,
    wildcard_for,
};
use inventory_assessment::snapshot::s05::{
    BoundContext, CodecError, Endpoint, EndpointEvidence, EndpointEvidenceSet, MAX_PATH_FIELDS,
    Reference, ReferenceGrants, ReferenceOutcome, ReferenceRelation, ReferenceScope,
    ReferenceSection, ReferenceTerm, Resolution, ResolutionStatus,
};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{EdgeSource, Observation};
use inventory_core::record::{
    Exclusions, FieldId, KeyRef, Record, RecordBuilder, ValueRef, scalar_record,
};
use proptest::prelude::*;
use proptest::test_runner::{RngSeed, TestCaseError};

fn matching_record(target: &Reference<'_>) -> Result<Record, Box<dyn std::error::Error>> {
    let Some((leaf, parents)) = target.path().split_last() else {
        return Ok(scalar_record(ValueRef::Text(target.value()))?);
    };
    let mut builder = RecordBuilder::new(1024, 24, 10)?;
    builder.begin_map(None)?;
    for field in parents {
        builder.begin_map(Some(KeyRef::Field(FieldId::new(*field)?)))?;
    }
    builder.scalar(
        Some(KeyRef::Field(FieldId::new(*leaf)?)),
        ValueRef::Text(target.value()),
    )?;
    for _ in parents {
        builder.end()?;
    }
    for term in target.components() {
        let [field] = term.path() else {
            return Err("generated component must select one field".into());
        };
        builder.scalar(
            Some(KeyRef::Field(FieldId::new(*field)?)),
            ValueRef::Text(term.value()),
        )?;
    }
    builder.end()?;
    Ok(builder.finish()?)
}

fn with_committed_target(
    from: Endpoint<'_>,
    matches: &[Endpoint<'_>],
    nonmatch: Option<Endpoint<'_>>,
    target: &Reference<'_>,
    grants: &[ReferenceGrants<'_>],
    consume: impl FnOnce(&[EndpointEvidence<'_>], &EndpointEvidenceSet<'_>) -> Result<(), TestCaseError>,
) -> Result<(), TestCaseError> {
    let selected = matches!(
        target.mode(),
        RelationTargetMode::SelectedFields | RelationTargetMode::SelectedRootText
    );
    let bound = matches!(
        target.mode(),
        RelationTargetMode::BoundContextFields | RelationTargetMode::BoundContextRootText
    );
    let mut observations = std::iter::once(from)
        .chain(nonmatch)
        .map(|endpoint| (endpoint, false))
        .chain(matches.iter().copied().map(|endpoint| (endpoint, true)))
        .map(|(endpoint, matching)| {
            let record = if matching && selected {
                matching_record(target).map_err(prop_failure)?
            } else {
                scalar_record(ValueRef::Text("not-a-match")).map_err(prop_failure)?
            };
            let key = endpoint.resource_key().map_err(prop_failure)?;
            let observation =
                Observation::new(key, record, &Exclusions::none(), None).map_err(prop_failure)?;
            let facet = if matching && bound {
                let resolved_record = matching_record(target).map_err(prop_failure)?;
                let key_copy = observation.key().clone();
                Some(
                    Observation::new(key_copy, resolved_record, &Exclusions::none(), None)
                        .map_err(prop_failure)?,
                )
            } else {
                None
            };
            Ok((endpoint, observation, facet))
        })
        .collect::<Result<Vec<_>, TestCaseError>>()?;
    observations.sort_unstable_by_key(|&(endpoint, _, _)| endpoint);
    let contexts = if bound {
        observations
            .iter()
            .map(|(_, observation, facet)| BoundContext::new(facet.as_ref().unwrap_or(observation)))
            .collect::<Result<Vec<_>, _>>()
            .map_err(prop_failure)?
    } else {
        Vec::new()
    };
    let entries = observations
        .iter()
        .enumerate()
        .map(|(index, (_, observation, _))| {
            let context: &[BoundContext<'_>] =
                contexts.get(index).map_or(&[], std::slice::from_ref);
            EndpointEvidence::new(observation, context)
        })
        .collect::<Vec<_>>();
    let records = committed(&entries, grants).map_err(prop_failure)?;
    let evidence = records.evidence(&entries).map_err(prop_failure)?;
    consume(&entries, &evidence)
}

fn assert_section_edges<'a>(
    section: &'a ReferenceSection<'a>,
    from: Endpoint<'a>,
    first: Option<(Endpoint<'a>, &'a str)>,
    second: Endpoint<'a>,
    provenance: EdgeSource,
    first_keys: &'a [&'a str],
    second_keys: &'a [&'a str],
) -> Result<(), TestCaseError> {
    for key in first_keys {
        let observed = section.edges_for_evidence(key).map(|edge| {
            (
                edge.from(),
                edge.to(),
                edge.relation(),
                edge.provenance(),
                edge.evidence_keys(),
            )
        });
        let expected = first
            .into_iter()
            .map(|(to, relation)| (from, to, relation, provenance, first_keys));
        prop_assert!(
            observed.eq(expected),
            "unexpected first-edge attribution for {}",
            key
        );
    }
    for key in second_keys {
        let observed = section.edges_for_evidence(key).map(|edge| {
            (
                edge.from(),
                edge.to(),
                edge.relation(),
                edge.provenance(),
                edge.evidence_keys(),
            )
        });
        let expected = [(from, second, "second", provenance, second_keys)];
        prop_assert!(
            observed.eq(expected),
            "unexpected second-edge attribution for {}",
            key
        );
    }
    prop_assert!(section.edges_for_evidence("absent-key").next().is_none());
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig { rng_seed: RngSeed::Fixed(505), ..ProptestConfig::default() })]

    #[test]
    fn arbitrary_bytes_decode_only_to_reencodable_outcomes_and_sections(
        bytes in proptest::collection::vec(any::<u8>(), 0..=512),
    ) {
        if let Ok(outcome) = ReferenceOutcome::decode(&bytes) {
            prop_assert!(outcome.edge().is_none());
            let encoded = outcome.encode_to_vec().map_err(prop_failure)?;
            let decoded = ReferenceOutcome::decode(&encoded).map_err(prop_failure)?;
            prop_assert_eq!(&decoded, &outcome);
        }
        if let Ok(section) = ReferenceSection::decode(&bytes) {
            let encoded = section.encode_to_vec().map_err(prop_failure)?;
            let decoded = ReferenceSection::decode(&encoded).map_err(prop_failure)?;
            prop_assert_eq!(&decoded, &section);
        }
    }

    #[test]
    fn generated_outcomes_and_sections_roundtrip_with_exact_fields(
        from_account in 0..ACCOUNTS.len(),
        from_region in 0..REGIONS.len(),
        from_id_byte in any::<u8>(),
        target_account in 0..ACCOUNTS.len(),
        target_region in 0..REGIONS.len(),
        candidate_kinds in proptest::collection::btree_set(any::<u8>(), 1..=4),
        target_mode_seed in any::<u8>(),
        path in proptest::collection::vec(any::<u32>(), 0..=8),
        component_values in proptest::collection::vec(any::<u8>(), 0..=7),
        target_value_byte in any::<u8>(),
        relation_seed in any::<u8>(),
        provenance_seed in 0..3u8,
        evidence_set in proptest::collection::btree_set(any::<u8>(), 1..=6),
        resolution_kind in 0..3u8,
        resolved_id_byte in any::<u8>(),
        candidate_ids in proptest::collection::btree_set(any::<u8>(), 2..=6),
    ) {
        let kinds: Vec<String> = candidate_kinds
            .iter()
            .map(|value| format!("AWS::Svc{value:03}::Type{value:03}"))
            .collect();
        let kind_refs: Vec<&str> = kinds.iter().map(String::as_str).collect();
        let primary_kind = kind_refs.first().copied().ok_or_else(|| prop_failure("no kind"))?;
        let mode_modulus = if resolution_kind == 1 { 4_u8 } else { 5_u8 };
        let mode_code = target_mode_seed
            .checked_rem(mode_modulus)
            .unwrap_or_default();
        let from_account_value = lookup(&ACCOUNTS, from_account)?;
        let from_region_value = lookup(&REGIONS, from_region)?;
        let target_account_value = lookup(&ACCOUNTS, target_account)?;
        let target_region_value = lookup(&REGIONS, target_region)?;
        let field_mode = matches!(mode_code, 0 | 2);
        let target_path: Vec<u32> = if field_mode {
            let mut values = path;
            values.truncate(MAX_PATH_FIELDS);
            if values.is_empty() {
                values.push(1);
            }
            values
                .into_iter()
                .map(|value| (value % 128).saturating_add(1))
                .collect()
        } else {
            Vec::new()
        };
        let target_value = format!("i-{target_value_byte}");
        let resolved_endpoint_id = (mode_code != 4).then(|| format!("i-r{resolved_id_byte:03}"));
        let resolved_id = resolved_endpoint_id.as_deref().unwrap_or(&target_value);
        let from_id = format!("i-s{from_id_byte:03}");
        let from_endpoint = Endpoint::new(from_account_value, from_region_value, primary_kind, &from_id)
            .map_err(prop_failure)?;
        let component_paths: Vec<Vec<u32>> = component_values
            .iter()
            .enumerate()
            .map(|(index, _)| -> Result<Vec<u32>, TestCaseError> {
                if field_mode {
                    let field = u32::try_from(index).map_err(prop_failure)?;
                    let inner_field = field
                        .checked_add(200)
                        .ok_or_else(|| prop_failure("component field overflow"))?;
                    Ok(vec![inner_field])
                } else {
                    Ok(Vec::new())
                }
            })
            .collect::<Result<_, _>>()?;
        let field_texts: Vec<_> = component_values.iter()
            .map(|value| field_mode.then(|| format!("i-c{value:03}")))
            .collect();
        let component_texts = field_texts.iter()
            .map(|value| value.as_deref().unwrap_or(&target_value));
        let components = component_paths.iter().zip(component_texts.clone())
            .map(|(item_path, value)| {
                ReferenceTerm::new(test_mode(mode_code), item_path, value).map_err(prop_failure)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let target = Reference::new(
            &ReferenceScope::new(target_account_value, target_region_value, primary_kind),
            test_mode(mode_code),
            &target_path,
            &target_value,
            &kind_refs,
        )
        .map_err(prop_failure)?
        .with_components(components)
        .map_err(prop_failure)?;
        let relation = RELATIONS
            .get(
                usize::from(relation_seed)
                    .checked_rem(RELATIONS.len())
                    .unwrap_or_default(),
            )
            .copied()
            .ok_or_else(|| prop_failure("relation missing"))?;
        let provenance = test_provenance(provenance_seed);
        let keys: Vec<String> = evidence_set
            .iter()
            .map(|value| format!("evidence-{value:03}"))
            .collect();
        let key_refs: Vec<&str> = keys.iter().map(String::as_str).collect();
        let other_keys: Vec<String> = evidence_set
            .iter()
            .map(|value| format!("other-{value:03}"))
            .collect();
        let other_key_refs: Vec<&str> = other_keys.iter().map(String::as_str).collect();
        let resolved_endpoint = Endpoint::new(target_account_value, target_region_value, primary_kind, resolved_id)
            .map_err(prop_failure)?;
        let candidate_strings: Vec<String> = candidate_ids.iter()
            .filter(|_| resolution_kind == 1)
            .map(|value| format!("i-{value:03}"))
            .collect();
        let candidate_endpoints: Vec<_> = candidate_strings.iter()
            .map(|id| Endpoint::new(target_account_value, target_region_value, primary_kind, id))
            .collect::<Result<_, _>>().map_err(prop_failure)?;
        let outcome = match resolution_kind {
            0 => ReferenceOutcome::resolved(
                from_endpoint,
                &ReferenceRelation::new(relation, provenance),
                target,
                resolved_endpoint,
                &key_refs,
            ),
            1 => ReferenceOutcome::ambiguous(
                from_endpoint,
                &ReferenceRelation::new(relation, provenance),
                target,
                &candidate_endpoints,
                &key_refs,
            ),
            _ => ReferenceOutcome::unresolved(
                from_endpoint,
                &ReferenceRelation::new(relation, provenance),
                target,
                &key_refs,
            ),
        }
        .map_err(prop_failure)?;
        let bytes = outcome.encode_to_vec().map_err(prop_failure)?;
        let decoded = ReferenceOutcome::decode(&bytes).map_err(prop_failure)?;
        prop_assert_eq!(&decoded, &outcome);
        prop_assert!(decoded.edge().is_none());
        prop_assert_eq!(decoded.from(), from_endpoint);
        prop_assert_eq!(decoded.relation(), relation);
        prop_assert_eq!(decoded.provenance(), provenance);
        prop_assert_eq!(decoded.target().account(), target_account_value);
        prop_assert_eq!(decoded.target().region(), target_region_value);
        prop_assert_eq!(decoded.target().kind(), primary_kind);
        prop_assert_eq!(decoded.target().mode(), test_mode(mode_code));
        prop_assert_eq!(decoded.target().path(), target_path.as_slice());
        prop_assert_eq!(decoded.target().value(), target_value.as_str());
        prop_assert_eq!(decoded.target().candidate_kinds(), kind_refs.as_slice());
        prop_assert_eq!(decoded.target().components().len(), component_values.len());
        for ((term, current_path), value) in decoded.target().components().iter()
            .zip(&component_paths).zip(component_texts)
        {
            prop_assert_eq!(term.mode(), test_mode(mode_code));
            prop_assert_eq!(term.value(), value);
            prop_assert_eq!(term.path(), current_path.as_slice());
        }
        match (resolution_kind, decoded.claimed_resolution()) {
            (0, Resolution::Resolved(to)) => prop_assert_eq!(*to, resolved_endpoint),
            (1, Resolution::Ambiguous(candidates)) => {
                prop_assert_eq!(candidates.as_ref(), candidate_endpoints.as_slice());
            }
            (2, Resolution::Unresolved) => (),
            _ => return Err(prop_failure("unexpected resolution kind")),
        }
        prop_assert_eq!(decoded.evidence_keys(), key_refs.as_slice());
        let reencoded = decoded.encode_to_vec().map_err(prop_failure)?;
        prop_assert_eq!(reencoded.as_slice(), bytes.as_slice());
        let decoded_again = ReferenceOutcome::decode(&reencoded).map_err(prop_failure)?;
        prop_assert_eq!(&decoded_again, &decoded);
        let (second_target, matches, nonmatch) = if resolution_kind == 1 {
            let exact = Reference::new(&ReferenceScope::new(target_account_value, target_region_value, primary_kind),
                RelationTargetMode::CanonicalId, &[], resolved_id, &kind_refs).map_err(prop_failure)?;
            (exact, candidate_endpoints.as_slice(), Some(resolved_endpoint))
        } else {
            (outcome.target().clone(), std::slice::from_ref(&resolved_endpoint), None)
        };
        let other = ReferenceOutcome::resolved(from_endpoint, &ReferenceRelation::new("second", provenance),
            second_target, resolved_endpoint, &other_key_refs).map_err(prop_failure)?;
        let missing = ReferenceOutcome::unresolved(from_endpoint, &ReferenceRelation::new("missing", provenance),
            outcome.target().clone(), &key_refs).map_err(prop_failure)?;
        let mut both = [
            wildcard_for(&decoded).map_err(prop_failure)?,
            wildcard_for(&other).map_err(prop_failure)?,
        ];
        let grants: &[ReferenceGrants<'_>] = if resolution_kind == 2 {
            both.get(1..).ok_or_else(|| prop_failure("missing second grant"))?
        } else {
            both.sort_unstable_by_key(|row| row.key);
            &both
        };
        let section = ReferenceSection::new(vec![decoded, missing, other]).map_err(prop_failure)?;
        let mut section_bytes = section.encode_to_vec().map_err(prop_failure)?;
        let decoded_section = ReferenceSection::decode(&section_bytes).map_err(prop_failure)?;
        prop_assert_eq!(&decoded_section, &section);
        for key in key_refs.iter().chain(&other_key_refs) {
            prop_assert!(decoded_section.edges_for_evidence(key).next().is_none());
        }
        let section_again = decoded_section.encode_to_vec().map_err(prop_failure)?;
        prop_assert_eq!(section_again.as_slice(), section_bytes.as_slice());

        with_committed_target(from_endpoint, matches, nonmatch, outcome.target(), grants, |entries, evidence| {
            let first = (resolution_kind == 0).then_some((resolved_endpoint, relation));
            let consume = |input: &[u8]| -> Result<(), TestCaseError> {
                let verified = ReferenceSection::decode_with_evidence(input, evidence).map_err(prop_failure)?;
                prop_assert_eq!(&verified, &section);
                let [first_outcome, next_missing, second] = verified.entries() else {
                    return Err(prop_failure("expected three verified section entries"));
                };
                let expected = match resolution_kind {
                    0 => ResolutionStatus::VerifiedResolved,
                    1 => ResolutionStatus::VerifiedAmbiguous,
                    _ => ResolutionStatus::Unresolved,
                };
                prop_assert_eq!(first_outcome.resolution(), expected);
                prop_assert_eq!(next_missing.resolution(), ResolutionStatus::Unresolved);
                prop_assert_eq!(second.resolution(), ResolutionStatus::VerifiedResolved);
                assert_section_edges(
                    &verified,
                    from_endpoint,
                    first,
                    resolved_endpoint,
                    provenance,
                    &key_refs,
                    &other_key_refs,
                )
            };
            consume(&section_bytes)?;
            let byte = section_bytes.last_mut().ok_or_else(|| prop_failure("missing evidence"))?;
            let original = std::mem::replace(byte, 0);
            prop_assert_eq!(
                ReferenceSection::decode(&section_bytes),
                Err(CodecError::Evidence),
            );
            prop_assert_eq!(
                ReferenceSection::decode_with_evidence(&section_bytes, evidence),
                Err(CodecError::Evidence),
            );
            *section_bytes.last_mut().ok_or_else(|| prop_failure("missing evidence"))? = original;
            let no_grants = committed(entries, &[]).map_err(prop_failure)?;
            let resolved_no_grants = no_grants.evidence(entries).map_err(prop_failure)?;
            let without_grants = ReferenceOutcome::decode_with_evidence(&bytes, &resolved_no_grants);
            if resolution_kind == 0 {
                prop_assert_eq!(without_grants, Err(CodecError::Resolution));
            } else {
                let resolved_outcome = without_grants.map_err(prop_failure)?;
                let expected = if resolution_kind == 1 {
                    ResolutionStatus::UnverifiedClaim
                } else {
                    ResolutionStatus::Unresolved
                };
                prop_assert_eq!(resolved_outcome.resolution(), expected);
                prop_assert_eq!(resolved_outcome.evidence_keys(), key_refs.as_slice());
                prop_assert!(resolved_outcome.edge().is_none());
            }
            if resolution_kind == 0 {
                let exact_id = resolved_endpoint.resource_key().map_err(prop_failure)?.id;
                let wildcard = wildcard_for(&outcome).map_err(prop_failure)?;
                let mut exact = [
                    ReferenceGrants {
                        key: wildcard.key,
                        kind_mask: wildcard.kind_mask,
                        expected: &[Some(&exact_id)],
                    },
                    wildcard_for(section.entries().last().ok_or_else(|| prop_failure("missing second claim"))?)
                        .map_err(prop_failure)?,
                ];
                exact.sort_unstable_by_key(|row| row.key);
                let exact_records = committed(entries, &exact).map_err(prop_failure)?;
                let exact_evidence = exact_records.evidence(entries).map_err(prop_failure)?;
                let verified = ReferenceSection::decode_with_evidence(&section_bytes, &exact_evidence)
                    .map_err(prop_failure)?;
                assert_section_edges(&verified, from_endpoint, first, resolved_endpoint, provenance, &key_refs, &other_key_refs)?;
            }
            consume(&section_bytes)
        })?;
    }
}
