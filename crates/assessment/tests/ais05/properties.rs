use crate::support::{
    ACCOUNTS, REGIONS, RELATIONS, lookup, prop_failure, test_mode, test_provenance,
};
use inventory_assessment::snapshot::s05::{
    MAX_PATH_FIELDS, Reference, ReferenceOutcome, ReferenceSection, Resolution,
};
use proptest::prelude::*;
use proptest::test_runner::{RngSeed, TestCaseError};

fn endpoint_fixture<'a>(
    account: &'a str,
    region: &'a str,
    kind: &'a str,
    id: &'a str,
) -> Result<inventory_assessment::snapshot::s05::Endpoint<'a>, TestCaseError> {
    inventory_assessment::snapshot::s05::Endpoint::new(account, region, kind, id)
        .map_err(prop_failure)
}

proptest! {
    #![proptest_config(ProptestConfig { rng_seed: RngSeed::Fixed(505), ..ProptestConfig::default() })]

    #[test]
    fn arbitrary_bytes_decode_only_to_reencodable_outcomes_and_sections(
        bytes in proptest::collection::vec(any::<u8>(), 0..=512),
    ) {
        if let Ok(outcome) = ReferenceOutcome::decode(&bytes) {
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
        let target_path: Vec<u32> = if mode_code == 0 || mode_code == 2 {
            let mut values = path;
            values.truncate(MAX_PATH_FIELDS);
            if values.is_empty() {
                values.push(1);
            }
            values.into_iter().map(|value| value.max(1)).collect()
        } else {
            Vec::new()
        };
        let target_value = format!("i-{target_value_byte}");
        let resolved_endpoint_id = if mode_code == 4 {
            target_value.clone()
        } else {
            format!("i-r{resolved_id_byte:03}")
        };
        let from_id = format!("i-s{from_id_byte:03}");
        let from_endpoint = endpoint_fixture(
            from_account_value,
            from_region_value,
            primary_kind,
            &from_id,
        )?;
        let target = Reference::new(
            target_account_value,
            target_region_value,
            primary_kind,
            test_mode(mode_code),
            &target_path,
            &target_value,
            &kind_refs,
        )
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
        let resolved_id = resolved_endpoint_id.as_str();
        let resolved_endpoint = endpoint_fixture(
            target_account_value,
            target_region_value,
            primary_kind,
            resolved_id,
        )?;
        let candidate_strings: Vec<String> = candidate_ids
            .iter()
            .map(|value| format!("i-{value:03}"))
            .collect();
        let candidate_endpoints: Vec<_> = candidate_strings
            .iter()
            .map(|id| {
                endpoint_fixture(
                    target_account_value,
                    target_region_value,
                    primary_kind,
                    id.as_str(),
                )
            })
            .collect::<Result<_, _>>()?;
        let expected_resolution = match resolution_kind {
            0 => Resolution::Resolved(resolved_endpoint),
            1 => Resolution::Ambiguous(candidate_endpoints.clone().into_boxed_slice()),
            _ => Resolution::Unresolved,
        };
        let outcome = match resolution_kind {
            0 => ReferenceOutcome::resolved(
                from_endpoint,
                relation,
                provenance,
                target.clone(),
                resolved_endpoint,
                &key_refs,
            ),
            1 => ReferenceOutcome::ambiguous(
                from_endpoint,
                relation,
                provenance,
                target.clone(),
                &candidate_endpoints,
                &key_refs,
            ),
            _ => ReferenceOutcome::unresolved(
                from_endpoint,
                relation,
                provenance,
                target.clone(),
                &key_refs,
            ),
        }
        .map_err(prop_failure)?;
        let bytes = outcome.encode_to_vec().map_err(prop_failure)?;
        let decoded = ReferenceOutcome::decode(&bytes).map_err(prop_failure)?;
        prop_assert_eq!(&decoded, &outcome);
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
        prop_assert_eq!(decoded.resolution(), &expected_resolution);
        prop_assert_eq!(decoded.evidence_keys(), key_refs.as_slice());
        let reencoded = decoded.encode_to_vec().map_err(prop_failure)?;
        prop_assert_eq!(reencoded.as_slice(), bytes.as_slice());
        let decoded_again = ReferenceOutcome::decode(&reencoded).map_err(prop_failure)?;
        prop_assert_eq!(&decoded_again, &decoded);
        let section = ReferenceSection::new(vec![decoded.clone()]).map_err(prop_failure)?;
        let section_bytes = section.encode_to_vec().map_err(prop_failure)?;
        let decoded_section = ReferenceSection::decode(&section_bytes).map_err(prop_failure)?;
        prop_assert_eq!(&decoded_section, &section);
        let section_again =
            decoded_section.encode_to_vec().map_err(prop_failure)?;
        prop_assert_eq!(section_again.as_slice(), section_bytes.as_slice());
    }
}
