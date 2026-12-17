use inventory_assessment::release::z01::{
    Capture, CollectionMode, Presence, Reproduction, Resource, delta,
};
use inventory_assessment::snapshot::s03::{
    CodecError, MAX_PROVENANCE_BYTES, ObservationHistory, ResourceIdentity,
};
use inventory_core::inventory::{
    AccountId, Kind, OperationId, Region, ResourceId, ResourceKey, ScopeKey, ScopeOutcome,
    ServiceId,
};
use proptest::prelude::*;
use std::collections::{BTreeMap, BTreeSet};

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
    assert!(
        encoded
            .as_ptr_range()
            .contains(&decoded.identity().id().as_ptr()),
        "decoded id must borrow its bytes from the input"
    );
}

fn wire_record(
    account: &str,
    region: &str,
    kind: &str,
    id: &str,
    hash: &[u8; 32],
    first_seen: u64,
    last_changed: u64,
    provenance: &str,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut wire = Vec::new();
    minicbor::Encoder::new(&mut wire)
        .array(9)?
        .u8(1)?
        .str(account)?
        .str(region)?
        .str(kind)?
        .str(id)?
        .bytes(hash)?
        .u64(first_seen)?
        .u64(last_changed)?
        .str(provenance)?;
    Ok(wire)
}

fn consume_records(
    base: &Capture,
    records: &[&[u8]],
) -> Result<(Capture, inventory_assessment::release::z01::Delta), Box<dyn std::error::Error>> {
    let decoded = records
        .iter()
        .map(|wire| ObservationHistory::decode(wire))
        .collect::<Result<Vec<_>, _>>()?;
    let decoded_refs = decoded.iter().collect::<Vec<_>>();
    let head = account_capture(&decoded_refs)?;
    let changes = delta(base, &head)?;
    Ok((head, changes))
}

fn account_capture(
    records: &[&ObservationHistory<'_>],
) -> Result<Capture, Box<dyn std::error::Error>> {
    let mut scopes = BTreeMap::new();
    for account in ["123456789012", "123456789013"] {
        let scope = ScopeKey::new(
            AccountId::parse(account)?,
            Region::parse("us-east-1")?,
            ServiceId::parse("ec2")?,
            OperationId::parse("DescribeInstances")?,
            None,
        )?;
        scopes.insert(scope, ScopeOutcome::Complete);
    }
    let mut resources = BTreeMap::new();
    for record in records {
        resources.insert(key(record.identity())?, Resource::default());
    }
    let resource_count = u32::try_from(resources.len())?;
    Ok(Capture {
        reproduction: Reproduction {
            seed: 303,
            mode: CollectionMode::Full,
        },
        scopes,
        kinds: BTreeMap::from([(
            Kind::parse("aws::ec2::instance")?,
            Presence::Present(resource_count),
        )]),
        services: BTreeMap::from([(Kind::parse("aws::ec2::instance")?, ServiceId::parse("ec2")?)]),
        resources,
    })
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

    let unchanged = decoded.observe(&hash, u64::MAX, "next-source")?;
    let changed_hash = [0x5b; 32];
    let changed = decoded.observe(&changed_hash, u64::MAX, "next-source")?;
    assert_eq!(
        (unchanged.first_seen(), unchanged.last_changed()),
        (0, u64::MAX)
    );
    assert_eq!(unchanged.identity(), decoded.identity());
    assert_eq!(unchanged.content_hash(), &hash);
    assert_eq!(unchanged.provenance(), "next-source");
    assert_eq!(decoded.provenance(), "inventory-api");
    assert_eq!(
        (decoded.first_seen(), decoded.last_changed()),
        (0, u64::MAX)
    );
    assert_eq!(
        (changed.first_seen(), changed.last_changed()),
        (0, u64::MAX)
    );
    assert_eq!(changed.content_hash(), &changed_hash);
    assert_eq!(
        decoded.observe(&changed_hash, 5, "next-source"),
        Err(CodecError::InvalidHistory)
    );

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
    assert_eq!(decoded_right, right);
    assert_ne!(decoded.identity(), decoded_right.identity());
    let one_account = account_capture(&[&decoded])?;
    let both_accounts = account_capture(&[&decoded, &decoded_right])?;
    let left_key = key(left.identity())?;
    let right_key = key(right.identity())?;
    assert_eq!(
        both_accounts
            .resources
            .keys()
            .cloned()
            .collect::<BTreeSet<_>>(),
        BTreeSet::from([left_key.clone(), right_key.clone()])
    );
    let changes = delta(&one_account, &both_accounts)?;
    assert!(changes.removed.is_empty());
    assert_eq!(changes.added, BTreeSet::from([right_key]));
    assert!(changes.unproven.is_empty());
    Ok(())
}

#[test]
fn repeated_consumption_is_stable_and_invalid_batch_yields_no_delta()
-> Result<(), Box<dyn std::error::Error>> {
    let hash = [0x5a; 32];
    let baseline = account_capture(&[])?;
    let left = wire_record(
        "123456789012",
        "us-east-1",
        "aws::ec2::instance",
        "same-name",
        &hash,
        1,
        1,
        "inventory-api",
    )?;
    let right = wire_record(
        "123456789013",
        "us-east-1",
        "aws::ec2::instance",
        "same-name",
        &hash,
        1,
        1,
        "inventory-api",
    )?;
    let records = [left.as_slice(), right.as_slice()];
    let (published, first) = consume_records(&baseline, &records)?;
    let expected_keys = BTreeSet::from([
        ResourceKey {
            account: AccountId::parse("123456789012")?,
            region: Region::parse("us-east-1")?,
            kind: Kind::parse("aws::ec2::instance")?,
            id: ResourceId::parse("same-name")?,
        },
        ResourceKey {
            account: AccountId::parse("123456789013")?,
            region: Region::parse("us-east-1")?,
            kind: Kind::parse("aws::ec2::instance")?,
            id: ResourceId::parse("same-name")?,
        },
    ]);
    assert_eq!(published.resources.len(), 2);
    assert_eq!(
        published.resources.keys().cloned().collect::<BTreeSet<_>>(),
        expected_keys
    );
    assert_eq!(first.added, expected_keys);
    assert!(first.removed.is_empty());
    assert!(first.unproven.is_empty());
    let (repeated_published, repeated) = consume_records(&baseline, &records)?;
    assert_eq!(repeated, first);
    assert_eq!(repeated_published, published);
    let duplicated = [left.as_slice(), right.as_slice(), left.as_slice()];
    let (deduplicated, duplicate_delta) = consume_records(&baseline, &duplicated)?;
    assert_eq!(deduplicated, published);
    assert_eq!(duplicate_delta, first);

    let invalid = wire_record(
        "not-an-account",
        "us-east-1",
        "aws::ec2::instance",
        "same-name",
        &hash,
        1,
        1,
        "inventory-api",
    )?;
    let rejected = consume_records(&baseline, &[left.as_slice(), invalid.as_slice()]);
    assert!(matches!(
        rejected,
        Err(error) if error.downcast_ref::<CodecError>() == Some(&CodecError::InvalidKey)
    ));
    let (replayed_published, replayed) = consume_records(&baseline, &records)?;
    assert_eq!(replayed, first);
    assert_eq!(replayed_published, published);
    Ok(())
}

#[test]
fn maximum_wire_fields_roundtrip_and_first_excess_byte_is_rejected()
-> Result<(), Box<dyn std::error::Error>> {
    let account = "123456789012";
    let region = format!("{}-1", "r".repeat(62));
    let kind = format!("a::b::{}", "c".repeat(250));
    let id = "é".repeat(2048);
    let provenance = "p".repeat(MAX_PROVENANCE_BYTES);
    let hash = [0x5a; 32];
    let maximum = wire_record(
        account,
        &region,
        &kind,
        &id,
        &hash,
        0,
        u64::MAX,
        &provenance,
    )?;
    let decoded = ObservationHistory::decode(&maximum)?;
    assert_eq!(decoded.identity().account(), account);
    assert_eq!(decoded.identity().region(), region);
    assert_eq!(decoded.identity().kind(), kind);
    assert_eq!(decoded.identity().id(), id);
    assert_eq!(decoded.content_hash(), &hash);
    assert_eq!(
        (decoded.first_seen(), decoded.last_changed()),
        (0, u64::MAX)
    );
    assert_eq!(decoded.provenance(), provenance);
    assert!(
        maximum
            .as_ptr_range()
            .contains(&decoded.identity().id().as_ptr())
    );

    let oversized_account = "1234567890123";
    let wire = wire_record(oversized_account, &region, &kind, "x", &hash, 0, 0, "p")?;
    assert_eq!(
        ObservationHistory::decode(&wire),
        Err(CodecError::InvalidKey)
    );
    let oversized_region = format!("{}-1", "r".repeat(63));
    let wire = wire_record(account, &oversized_region, &kind, "x", &hash, 0, 0, "p")?;
    assert_eq!(
        ObservationHistory::decode(&wire),
        Err(CodecError::InvalidKey)
    );
    let oversized_kind = format!("{kind}c");
    let wire = wire_record(account, &region, &oversized_kind, "x", &hash, 0, 0, "p")?;
    assert_eq!(
        ObservationHistory::decode(&wire),
        Err(CodecError::InvalidKey)
    );
    let oversized_id = format!("{id}x");
    let wire = wire_record(account, &region, &kind, &oversized_id, &hash, 0, 0, "p")?;
    assert_eq!(
        ObservationHistory::decode(&wire),
        Err(CodecError::InvalidKey)
    );
    let oversized_provenance = format!("{provenance}p");
    let wire = wire_record(
        account,
        &region,
        &kind,
        "x",
        &hash,
        0,
        0,
        &oversized_provenance,
    )?;
    assert_eq!(
        ObservationHistory::decode(&wire),
        Err(CodecError::InvalidHistory)
    );
    Ok(())
}

#[test]
fn every_identity_component_distinguishes_an_observation() -> Result<(), CodecError> {
    let account = "123456789012";
    let region = "us-east-1";
    let kind = "aws::ec2::instance";
    let id = "same-name";
    let expected = ResourceIdentity::new(account, region, kind, id)?;
    for other in [
        ResourceIdentity::new("123456789013", region, kind, id)?,
        ResourceIdentity::new(account, "us-west-2", kind, id)?,
        ResourceIdentity::new(account, region, "aws::ec2::volume", id)?,
        ResourceIdentity::new(account, region, kind, "other")?,
    ] {
        assert_ne!(expected, other);
    }
    Ok(())
}

#[test]
fn identity_limits_reject_only_out_of_range_inputs() -> Result<(), Box<dyn std::error::Error>> {
    let account = "123456789012";
    let maximum_hash = [0x39; 32];
    let region = format!("{}-1", "r".repeat(62));
    let kind = format!("a::b::{}", "c".repeat(250));
    let id = "i".repeat(4096);
    let valid = ResourceIdentity::new(account, &region, &kind, &id)?;
    assert_eq!(valid.id(), id);
    let wire = wire_record(
        account,
        &region,
        &kind,
        &id,
        &maximum_hash,
        0,
        u64::MAX,
        "p",
    )?;
    let decoded = ObservationHistory::decode(&wire)?;
    assert_eq!(decoded.identity().account(), account);
    assert_eq!(decoded.identity().region(), region);
    assert_eq!(decoded.identity().kind(), kind);
    assert_eq!(decoded.identity().id(), id);
    assert_eq!(decoded.content_hash(), &maximum_hash);
    assert_eq!(
        (decoded.first_seen(), decoded.last_changed()),
        (0, u64::MAX)
    );
    assert_eq!(
        ResourceIdentity::new(account, &region, &kind, ""),
        Err(CodecError::InvalidKey)
    );
    assert_eq!(
        ResourceIdentity::new(account, &region, &kind, &format!("{id}i")),
        Err(CodecError::InvalidKey)
    );
    assert_eq!(
        ResourceIdentity::new(account, &format!("r{region}"), &kind, &id),
        Err(CodecError::InvalidKey)
    );
    let oversized_unseparated_region = "r".repeat(1_048_576);
    assert_eq!(
        ResourceIdentity::new(account, &oversized_unseparated_region, &kind, &id),
        Err(CodecError::InvalidKey)
    );
    assert_eq!(
        ResourceIdentity::new(account, &region, &format!("{kind}c"), &id),
        Err(CodecError::InvalidKey)
    );
    Ok(())
}

#[test]
fn decoder_requires_nine_fields_and_exactly_32_digest_bytes()
-> Result<(), Box<dyn std::error::Error>> {
    for (fields, width) in [(9, 32), (9, 31), (9, 33), (8, 32), (10, 32)] {
        let mut wire = Vec::new();
        minicbor::Encoder::new(&mut wire)
            .array(fields)?
            .u8(1)?
            .str("123456789012")?
            .str("us-east-1")?
            .str("aws::ec2::instance")?
            .str("x")?
            .bytes([7; 33].get(..width).ok_or("invalid test width")?)?
            .u64(1)?
            .u64(2)?
            .str("source")?;
        let result = ObservationHistory::decode(&wire);
        if fields == 9 && width == 32 {
            assert_eq!(
                result?,
                history("123456789012", "x", &[7; 32], 1, 2, "source")?
            );
        } else {
            assert_eq!(result, Err(CodecError::Malformed));
        }
    }
    Ok(())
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
    let later = record.observe(&original_hash, 21, "later-source")?;
    assert_eq!((later.first_seen(), later.last_changed()), (10, 20));
    assert_eq!(later.provenance(), "later-source");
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
    assert_eq!(
        ResourceIdentity::new("x23456789012", "us-east-1", "aws::ec2::instance", "ok"),
        Err(CodecError::InvalidKey)
    );
    let account_offset = unique_field_offset(&encoded, b"123456789012")?;
    let mut bad_cbor = encoded;
    let invalid_account_byte = bad_cbor
        .get_mut(account_offset)
        .ok_or("encoded account field is not mutable")?;
    *invalid_account_byte = b'x';
    let rejected = ObservationHistory::decode(&bad_cbor);
    assert!(prior_succeeded);
    assert_eq!(rejected, Err(CodecError::InvalidKey));
    *bad_cbor.get_mut(account_offset).ok_or("missing account")? = 0xff;
    assert_eq!(
        ObservationHistory::decode(&bad_cbor),
        Err(CodecError::Malformed)
    );
    *bad_cbor.get_mut(account_offset).ok_or("missing account")? = b'1';
    assert_eq!(ObservationHistory::decode(&bad_cbor)?, valid);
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
fn oversized_text_is_rejected_before_utf8_validation() -> Result<(), Box<dyn std::error::Error>> {
    let hash = [0x5a; 32];
    let record = history("123456789012", "x", &hash, 1, 2, "source")?;
    let mut encoded = Vec::new();
    record.encode(&mut encoded)?;

    let id_offset = unique_field_offset(&encoded, b"x")?;
    let id_head = id_offset.checked_sub(1).ok_or("id head missing")?;
    assert_eq!(encoded.get(id_head), Some(&0x61));
    let id_end = id_offset.checked_add(1).ok_or("id end overflow")?;
    let mut oversized_id = Vec::with_capacity(encoded.len() + 4100);
    oversized_id.extend_from_slice(encoded.get(..id_head).ok_or("id prefix missing")?);
    oversized_id.extend_from_slice(&[0x79, 0x10, 0x01]);
    oversized_id.extend_from_slice(&[0xff; 4097]);
    oversized_id.extend_from_slice(encoded.get(id_end..).ok_or("id suffix missing")?);
    assert_eq!(
        ObservationHistory::decode(&oversized_id),
        Err(CodecError::InvalidKey)
    );

    let provenance_offset = unique_field_offset(&encoded, b"source")?;
    let provenance_head = provenance_offset
        .checked_sub(1)
        .ok_or("provenance head missing")?;
    assert_eq!(encoded.get(provenance_head), Some(&0x66));
    let provenance_end = provenance_offset
        .checked_add(6)
        .ok_or("provenance end overflow")?;
    let mut oversized_provenance = Vec::with_capacity(encoded.len() + 260);
    oversized_provenance.extend_from_slice(
        encoded
            .get(..provenance_head)
            .ok_or("provenance prefix missing")?,
    );
    oversized_provenance.extend_from_slice(&[0x79, 0x01, 0x01]);
    oversized_provenance.extend_from_slice(&[0xff; 257]);
    oversized_provenance.extend_from_slice(
        encoded
            .get(provenance_end..)
            .ok_or("provenance suffix missing")?,
    );
    assert_eq!(
        ObservationHistory::decode(&oversized_provenance),
        Err(CodecError::InvalidHistory)
    );
    Ok(())
}

#[test]
fn one_byte_hash_changes_advance_fresh_history_without_mutating_prior() -> Result<(), CodecError> {
    let original_hash = [0x31; 32];
    let original = history(
        "123456789012",
        "one-byte-change",
        &original_hash,
        10,
        20,
        "original-source",
    )?;
    for position in 0..original_hash.len() {
        let mut changed_hash = original_hash;
        let byte = changed_hash
            .get_mut(position)
            .ok_or(CodecError::InvalidHistory)?;
        *byte ^= 1;
        assert_eq!(
            original.observe(&changed_hash, 19, "stale-source"),
            Err(CodecError::InvalidHistory)
        );
        let observed = original.observe(&changed_hash, 21, "fresh-source")?;
        assert_eq!(observed.content_hash(), &changed_hash);
        assert_eq!((observed.first_seen(), observed.last_changed()), (10, 21));
        assert_eq!(observed.provenance(), "fresh-source");
        assert_eq!(original.content_hash(), &original_hash);
        assert_eq!((original.first_seen(), original.last_changed()), (10, 20));
        assert_eq!(original.provenance(), "original-source");
    }
    Ok(())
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
    ) {
        let record = history("123456789012", "property-record", &hash, 1, 2, "source")?;
        let mut encoded = Vec::new();
        record.encode(&mut encoded)?;
        let decoded = ObservationHistory::decode(&encoded)?;
        prop_assert_eq!(decoded.content_hash(), &hash);
        let hash_offset = encoded.iter().position(|byte| std::ptr::eq(byte, decoded.content_hash().as_ptr()))
            .ok_or_else(|| TestCaseError::fail("digest not borrowed from input"))?;
        let mut expected_hash = hash;
        let replacement = expected_hash.get_mut(hash_position).ok_or_else(|| TestCaseError::fail("digest index"))?;
        *replacement = replacement.wrapping_add(1);
        *encoded.get_mut(hash_offset + hash_position).ok_or_else(|| TestCaseError::fail("wire digest index"))? = *replacement;
        let mutated = ObservationHistory::decode(&encoded)?;
        prop_assert_eq!(mutated.content_hash(), &expected_hash);
        let mut reencoded = Vec::new();
        mutated.encode(&mut reencoded)?;
        prop_assert_eq!(ObservationHistory::decode(&reencoded)?, mutated);
        *encoded.first_mut().ok_or_else(|| TestCaseError::fail("missing header"))? = 0xff;
        prop_assert_eq!(ObservationHistory::decode(&encoded), Err(CodecError::Malformed));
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
            prop_assert_eq!(record.content_hash(), &first_hash);
            prop_assert_eq!((record.first_seen(), record.last_changed()), (first, previous));
        }
    }
}

#[test]
fn provenance_wire_bounds_preserve_empty_and_reject_overlong()
-> Result<(), Box<dyn std::error::Error>> {
    let hash = [3; 32];
    let maximum = "p".repeat(MAX_PROVENANCE_BYTES);
    for provenance in ["", maximum.as_str()] {
        let record = history("123456789012", "x", &hash, 1, 2, provenance)?;
        let mut encoded = Vec::new();
        record.encode(&mut encoded)?;
        let decoded = ObservationHistory::decode(&encoded)?;
        assert_eq!(decoded, record);
        assert_eq!(decoded.provenance(), provenance);
    }
    let mut oversized = Vec::new();
    minicbor::Encoder::new(&mut oversized)
        .array(9)?
        .u8(1)?
        .str("123456789012")?
        .str("us-east-1")?
        .str("aws::ec2::instance")?
        .str("x")?
        .bytes(&hash)?
        .u64(1)?
        .u64(2)?
        .str(&format!("{maximum}p"))?;
    assert_eq!(
        ObservationHistory::decode(&oversized),
        Err(CodecError::InvalidHistory)
    );
    Ok(())
}
