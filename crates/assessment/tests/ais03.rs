use inventory_assessment::snapshot::s03::{
    CodecError, MAX_PROVENANCE_BYTES, ObservationHistory, ResourceIdentity,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use proptest::prelude::*;
use std::collections::BTreeMap;

fn history<'a>(
    account: &'a str,
    id: &'a str,
    hash: &'a [u8; 32],
    first: u64,
    changed: u64,
    provenance: &'a str,
) -> Result<ObservationHistory<'a>, CodecError> {
    let identity = ResourceIdentity::new(account, "us-east-1", "aws::ec2::instance", id)?;
    ObservationHistory::new(identity, hash, first, changed, provenance)
}

fn key(
    identity: &ResourceIdentity<'_>,
) -> Result<ResourceKey, inventory_core::inventory::InventoryError> {
    Ok(ResourceKey {
        account: AccountId::parse(identity.account())?,
        region: Region::parse(identity.region())?,
        kind: Kind::parse(identity.kind())?,
        id: ResourceId::parse(identity.id())?,
    })
}

fn check_roundtrip(decoded: &ObservationHistory<'_>, hash: &[u8; 32], encoded: &[u8]) {
    assert_eq!(decoded.identity().account(), "123456789012");
    assert_eq!(decoded.identity().id(), "same-name");
    assert_eq!(decoded.content_hash(), hash);
    assert_eq!(decoded.first_seen(), 0);
    assert_eq!(decoded.last_changed(), u64::MAX);
    assert_eq!(decoded.provenance(), "inventory-api");
    let id_offset = encoded
        .windows(b"same-name".len())
        .position(|window| window == b"same-name");
    let decoded_ptr = id_offset
        .and_then(|offset| encoded.get(offset..))
        .map(<[u8]>::as_ptr);
    assert_eq!(Some(decoded.identity().id().as_ptr()), decoded_ptr);
}

fn check_account_histories(
    records: &BTreeMap<ResourceKey, ObservationHistory<'_>>,
    left_key: &ResourceKey,
    right_key: &ResourceKey,
    left_hash: &[u8; 32],
    right_hash: &[u8; 32],
) {
    assert_ne!(left_key, right_key);
    assert_eq!(records.len(), 2);
    assert!(matches!(
        (records.get(left_key), records.get(right_key)),
        (Some(left), Some(right))
            if left.identity() != right.identity()
    ));
    assert_eq!(
        records
            .get(left_key)
            .map(|record| record.identity().account()),
        Some("123456789012")
    );
    assert_eq!(
        records
            .get(right_key)
            .map(|record| record.identity().account()),
        Some("123456789013")
    );
    assert_eq!(
        records.get(left_key).map(|record| record.identity().id()),
        records.get(right_key).map(|record| record.identity().id())
    );
    assert_eq!(
        records.get(left_key).map(|record| record.content_hash()),
        Some(left_hash)
    );
    assert_eq!(
        records.get(right_key).map(|record| record.content_hash()),
        Some(right_hash)
    );
    assert_eq!(
        records
            .get(left_key)
            .map(|record| (record.first_seen(), record.last_changed())),
        Some((0, u64::MAX))
    );
    assert_eq!(
        records
            .get(right_key)
            .map(|record| (record.first_seen(), record.last_changed())),
        Some((5, 7))
    );
}

fn digest_survives_roundtrip(bytes: &[u8], expected_hash: &[u8; 32]) -> bool {
    let Ok(decoded) = ObservationHistory::decode(bytes) else {
        return false;
    };
    if decoded.content_hash() != expected_hash {
        return false;
    }
    let mut encoded = Vec::new();
    if decoded.encode(&mut encoded).is_err() {
        return false;
    }
    match ObservationHistory::decode(&encoded) {
        Ok(roundtrip) => roundtrip.content_hash() == expected_hash,
        Err(_) => false,
    }
}

fn check_history_boundaries(
    maximum: &Result<ObservationHistory<'_>, CodecError>,
    reversed: &Result<ObservationHistory<'_>, CodecError>,
    oversized: &Result<ObservationHistory<'_>, CodecError>,
    trailing: &Result<ObservationHistory<'_>, CodecError>,
) {
    assert!(maximum.is_ok());
    assert_eq!(reversed, &Err(CodecError::InvalidHistory));
    assert_eq!(oversized, &Err(CodecError::InvalidHistory));
    assert_eq!(trailing, &Err(CodecError::Trailing));
}

#[test]
fn borrowed_record_roundtrips_and_account_is_part_of_identity()
-> Result<(), Box<dyn std::error::Error>> {
    let hash = [0x5a; 32];
    let left = history(
        "123456789012",
        "same-name",
        &hash,
        0,
        u64::MAX,
        "inventory-api",
    )?;
    let mut encoded = Vec::new();
    left.encode(&mut encoded)?;
    let decoded = ObservationHistory::decode(&encoded)?;
    check_roundtrip(&decoded, &hash, &encoded);

    let unchanged = decoded.observe(&hash, u64::MAX, "next-source");
    let changed_hash = [0x5b; 32];
    let changed = decoded.observe(&changed_hash, u64::MAX, "next-source");
    check_observation_history(&decoded, &unchanged, &changed, &changed_hash);

    let right_hash = [0xa5; 32];
    let right = history(
        "123456789013",
        "same-name",
        &right_hash,
        5,
        7,
        "inventory-api",
    )?;
    let mut right_encoded = Vec::new();
    right.encode(&mut right_encoded)?;
    let decoded_right = ObservationHistory::decode(&right_encoded)?;
    let left_key = key(decoded.identity())?;
    let right_key = key(decoded_right.identity())?;
    let mut histories = BTreeMap::new();
    histories.insert(left_key.clone(), decoded);
    histories.insert(right_key.clone(), decoded_right);
    check_account_histories(&histories, &left_key, &right_key, &hash, &right_hash);
    Ok(())
}

fn check_observation_history(
    decoded: &ObservationHistory<'_>,
    unchanged: &Result<ObservationHistory<'_>, CodecError>,
    changed: &Result<ObservationHistory<'_>, CodecError>,
    changed_hash: &[u8; 32],
) {
    assert!(unchanged.is_ok());
    if let Ok(record) = unchanged {
        assert_eq!((record.first_seen(), record.last_changed()), (0, u64::MAX));
    }
    assert!(changed.is_ok());
    if let Ok(record) = changed {
        assert_eq!((record.first_seen(), record.last_changed()), (0, u64::MAX));
        assert_eq!(record.content_hash(), changed_hash);
    }
    assert_eq!(
        decoded.observe(changed_hash, 5, "next-source"),
        Err(CodecError::InvalidHistory)
    );
}

#[test]
fn wrong_version_is_rejected_after_valid_decode() -> Result<(), Box<dyn std::error::Error>> {
    let hash = [0x5a; 32];
    let record = history("123456789012", "versioned", &hash, 1, 2, "source")?;
    let mut encoded = Vec::new();
    record.encode(&mut encoded)?;
    assert!(ObservationHistory::decode(&encoded).is_ok());
    let version = encoded
        .get_mut(1)
        .ok_or("version byte missing from encoded array")?;
    *version = 2;
    assert_eq!(
        ObservationHistory::decode(&encoded),
        Err(CodecError::Version)
    );
    Ok(())
}

#[test]
fn out_of_order_duplicate_preserves_recorded_history() -> Result<(), Box<dyn std::error::Error>> {
    let original_hash = [0x41; 32];
    let record = history(
        "123456789012",
        "out-of-order",
        &original_hash,
        10,
        20,
        "source",
    )?;
    let duplicate = record.observe(&original_hash, 3, "duplicate-source")?;
    assert_eq!(duplicate.first_seen(), 10);
    assert_eq!(duplicate.last_changed(), 20);
    let changed_hash = [0x42; 32];
    assert_eq!(
        record.observe(&changed_hash, 19, "stale-change"),
        Err(CodecError::InvalidHistory)
    );
    let changed = record.observe(&changed_hash, 21, "changed-source")?;
    assert_eq!(changed.first_seen(), 10);
    assert_eq!(changed.last_changed(), 21);
    Ok(())
}

#[test]
fn invalid_encoded_key_fails_after_valid_decode() -> Result<(), Box<dyn std::error::Error>> {
    let hash = [7; 32];
    let valid = history("123456789012", "ok", &hash, 1, 1, "source")?;
    let mut encoded = Vec::new();
    valid.encode(&mut encoded)?;
    let prior_succeeded = ObservationHistory::decode(&encoded).is_ok();
    let invalid_identity =
        ResourceIdentity::new("not-an-account", "us-east-1", "aws::ec2::instance", "ok");
    assert_eq!(invalid_identity, Err(CodecError::InvalidKey));
    let account_offset = unique_field_offset(&encoded, b"123456789012")?;
    let mut bad_cbor = encoded;
    let invalid_account_byte = bad_cbor
        .get_mut(account_offset)
        .ok_or("encoded account field is not mutable")?;
    *invalid_account_byte = b'x';
    let rejected = ObservationHistory::decode(&bad_cbor);
    assert!(prior_succeeded);
    assert_eq!(rejected, Err(CodecError::InvalidKey));
    Ok(())
}

fn unique_field_offset(bytes: &[u8], field: &[u8]) -> Result<usize, Box<dyn std::error::Error>> {
    let mut matches = bytes
        .windows(field.len())
        .enumerate()
        .filter_map(|(offset, value)| (value == field).then_some(offset));
    let offset = matches.next().ok_or("encoded field missing")?;
    if matches.next().is_some() {
        return Err("encoded field must occur exactly once".into());
    }
    Ok(offset)
}

fn decode_after_mutation(field: &[u8], replacement: u8) -> Result<CodecError, &'static str> {
    let hash = [0x5a; 32];
    let record = history("123456789012", "mutation-record", &hash, 1, 2, "source")
        .map_err(|_| "valid fixture rejected")?;
    let mut encoded = Vec::new();
    record
        .encode(&mut encoded)
        .map_err(|_| "valid fixture encode failed")?;
    if ObservationHistory::decode(&encoded).is_err() {
        return Err("valid fixture decode failed");
    }
    let offset = unique_field_offset(&encoded, field).map_err(|_| "field locator ambiguous")?;
    let byte = encoded
        .get_mut(offset)
        .ok_or("field location out of range")?;
    *byte = replacement;
    match ObservationHistory::decode(&encoded) {
        Err(error) => Ok(error),
        Ok(_) => Err("mutated field decoded"),
    }
}

#[test]
fn invalid_region_and_kind_mutations_fail_core_validation() {
    assert_eq!(
        decode_after_mutation(b"us-east-1", b'U'),
        Ok(CodecError::InvalidKey)
    );
    assert_eq!(
        decode_after_mutation(b"aws::ec2::instance", b'!'),
        Ok(CodecError::InvalidKey)
    );
}

#[test]
fn history_and_codec_boundaries_are_checked() -> Result<(), Box<dyn std::error::Error>> {
    let hash = [0; 32];
    let max_provenance = "p".repeat(MAX_PROVENANCE_BYTES);
    let oversized_provenance = "p".repeat(MAX_PROVENANCE_BYTES + 1);
    let maximum = history("123456789012", "x", &hash, 9, 9, &max_provenance);
    let reversed = history("123456789012", "x", &hash, 10, 9, "p");
    let oversized = history("123456789012", "x", &hash, 0, 0, &oversized_provenance);
    let record = history("123456789012", "x", &hash, 0, 0, "source")?;
    let mut bytes = Vec::new();
    record.encode(&mut bytes)?;
    bytes.push(0);
    let trailing = ObservationHistory::decode(&bytes);
    check_history_boundaries(&maximum, &reversed, &oversized, &trailing);
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: proptest::test_runner::RngSeed::Fixed(303),
        cases: 64,
        ..ProptestConfig::default()
    })]

    #[test]
    fn input_varying_hash_mutations_and_malformed_cbor_are_checked(
        hash in any::<[u8; 32]>(),
        hash_position in 0_usize..32,
        input in proptest::collection::vec(any::<u8>(), 0..512)
    ) {
        let record = history("123456789012", "property-record", &hash, 1, 2, "source");
        prop_assert!(record.is_ok());
        if let Ok(record) = record {
            let mut encoded = Vec::new();
            prop_assert!(record.encode(&mut encoded).is_ok());
            prop_assert!(digest_survives_roundtrip(&encoded, &hash));
            let hash_offset = encoded.windows(hash.len()).position(|window| window == hash);
            prop_assert!(hash_offset.is_some());
            let mutation_offset = hash_offset.and_then(|offset| offset.checked_add(hash_position));
            prop_assert!(mutation_offset.is_some());
            let mut expected_hash = hash;
            let old_byte = expected_hash.get(hash_position).copied();
            prop_assert!(old_byte.is_some());
            if let Some(byte) = expected_hash.get_mut(hash_position) {
                *byte = byte.wrapping_add(1);
            }
            let replacement = expected_hash.get(hash_position).copied();
            prop_assert!(replacement.is_some());
            if let (Some(offset), Some(replacement)) = (mutation_offset, replacement) {
                if let Some(byte) = encoded.get_mut(offset) {
                    *byte = replacement;
                }
            }
            prop_assert!(digest_survives_roundtrip(&encoded, &expected_hash));

            let mut malformed = encoded;
            if let Some(header) = malformed.first_mut() {
                *header = 0xff;
            }
            prop_assert!(ObservationHistory::decode(&malformed).is_err());

            let arbitrary = ObservationHistory::decode(&input);
            if let Ok(value) = arbitrary {
                let mut reencoded = Vec::new();
                prop_assert!(value.encode(&mut reencoded).is_ok());
                prop_assert_eq!(ObservationHistory::decode(&reencoded), Ok(value));
            }
        }
    }

    #[test]
    fn valid_structured_histories_roundtrip(
        account in "[0-9]{12}",
        region in prop_oneof![
            Just("us-east-1"),
            Just("us-west-2"),
            Just("eu-west-1"),
            Just("ap-southeast-2"),
        ],
        id in "[a-z]{1,24}",
        hash in any::<[u8; 32]>(),
        first in 0_u64..1_000_000,
        elapsed in 0_u64..1000,
    ) {
        let last = first + elapsed;
        let identity = ResourceIdentity::new(
            &account,
            region,
            "aws::ec2::instance",
            &id,
        );
        prop_assert!(identity.is_ok());
        if let Ok(identity) = identity {
            let record = ObservationHistory::new(identity, &hash, first, last, "source");
            prop_assert!(record.is_ok());
            if let Ok(record) = record {
                let mut encoded = Vec::new();
                prop_assert!(record.encode(&mut encoded).is_ok());
                let decoded = ObservationHistory::decode(&encoded);
                prop_assert!(decoded.is_ok());
                if let Ok(decoded) = decoded {
                    prop_assert_eq!(decoded.identity().account(), account);
                    prop_assert_eq!(decoded.identity().region(), region);
                    prop_assert_eq!(decoded.identity().id(), id);
                    prop_assert_eq!(decoded.content_hash(), &hash);
                    prop_assert_eq!((decoded.first_seen(), decoded.last_changed()), (first, last));
                }
            }
        }
    }

    #[test]
    fn truncation_and_hash_changes_preserve_history_contract(
        id in "[a-z]{1,24}",
        first_candidate in 0_u64..1000,
        previous in prop_oneof![Just(0_u64), 1_u64..1000],
        stale in any::<bool>(),
    ) {
        let first = first_candidate.min(previous);
        let stale_observation = stale && previous > 0;
        let observed = if stale_observation { previous.saturating_sub(1) } else { previous };
        let first_hash = [3; 32];
        let changed_hash = [4; 32];
        let record = history("123456789012", &id, &first_hash, first, previous, "source");
        prop_assert!(record.is_ok());
        if let Ok(record) = record {
            let mut encoded = Vec::new();
            prop_assert!(record.encode(&mut encoded).is_ok());
            for end in 0..encoded.len() {
                if let Some(prefix) = encoded.get(..end) {
                    prop_assert!(ObservationHistory::decode(prefix).is_err());
                }
            }
            let same = record.observe(&first_hash, observed, "source");
            prop_assert!(same.as_ref().is_ok_and(|value| (value.first_seen(), value.last_changed()) == (first, previous)));
            let changed = record.observe(&changed_hash, observed, "source");
            if stale_observation {
                prop_assert_eq!(changed, Err(CodecError::InvalidHistory));
            } else {
                prop_assert!(changed.as_ref().is_ok_and(|value| (value.first_seen(), value.last_changed()) == (first, observed)));
            }
        }
    }
}

#[test]
fn every_truncated_record_is_rejected() -> Result<(), Box<dyn std::error::Error>> {
    let hash = [3; 32];
    let record = history("123456789012", "truncate", &hash, 1, 2, "source")?;
    let mut bytes = Vec::new();
    record.encode(&mut bytes)?;
    (0..bytes.len()).try_for_each(|end| match bytes.get(..end) {
        Some(prefix) => match ObservationHistory::decode(prefix) {
            Ok(_) => Err(Box::<dyn std::error::Error>::from(
                "truncated record decoded",
            )),
            Err(_) => Ok(()),
        },
        None => Err(Box::<dyn std::error::Error>::from(
            "truncated prefix unavailable",
        )),
    })?;
    Ok(())
}
