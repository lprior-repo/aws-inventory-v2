use inventory_assessment::snapshot::s03::{CodecError, ObservationHistory, ResourceIdentity, MAX_PROVENANCE_BYTES};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use proptest::prelude::*;


fn history<'a>(
account: &'a str, id: &'a str, hash: &'a [u8; 32], first: u64, changed: u64, provenance: &'a str) -> Result<ObservationHistory<'a>, CodecError> {
    
    ObservationHistory::new(ResourceIdentity { account, region: "us-east-1", kind: "aws::ec2::instance", id }, hash, first, changed, provenance)
}

fn key(identity: &ResourceIdentity<'_>) -> Result<ResourceKey, inventory_core::inventory::InventoryError> {
    Ok(ResourceKey {
        account: AccountId::parse(identity.account)?,
        region: Region::parse(identity.region)?,
        kind: Kind::parse(identity.kind)?,
        id: ResourceId::parse(identity.id)?,
    })
}

#[test]
fn borrowed_record_roundtrips_and_account_is_part_of_identity() -> Result<(), Box<dyn std::error::Error>> {
    let hash = [0x5a; 32];
    let left = history("123456789012", "same-name", &hash, 0, u64::MAX, "inventory-api")?;
    let mut encoded = Vec::new();
    left.encode(&mut encoded)?;
    let decoded = ObservationHistory::decode(&encoded)?;
    assert_eq!(decoded.identity.account, "123456789012");
    assert_eq!(decoded.identity.id, "same-name");
    assert_eq!(decoded.content_hash, &hash);
    assert_eq!(decoded.first_seen, 0);
    assert_eq!(decoded.last_changed, u64::MAX);
    assert_eq!(decoded.provenance, "inventory-api");

    let unchanged = decoded.observe(&hash, u64::MAX, "next-source")?;
    assert_eq!((unchanged.first_seen, unchanged.last_changed), (0, u64::MAX));
    let changed_hash = [0x5b; 32];
    let changed = decoded.observe(&changed_hash, u64::MAX, "next-source")?;
    assert_eq!((changed.first_seen, changed.last_changed), (0, u64::MAX));
    assert_eq!(decoded.observe(&changed_hash, 5, "next-source"), Err(CodecError::InvalidHistory));
    let id_offset = encoded.windows(b"same-name".len()).position(|window| window == b"same-name").ok_or("missing id bytes")?;
    assert_eq!(decoded.identity.id.as_ptr(), encoded[id_offset..].as_ptr());
    let right = history("123456789013", "same-name", &hash, 0, u64::MAX, "inventory-api")?;
    assert_ne!(key(&left.identity)?, key(&right.identity)?);
    assert_eq!(left.identity.id, right.identity.id);
    Ok(())
}

#[test]
fn invalid_key_after_success_does_not_reuse_prior_decoded_record() -> Result<(), Box<dyn std::error::Error>> {
    let hash = [7; 32];
    let valid = history("123456789012", "ok", &hash, 1, 1, "source")?;
    let mut encoded = Vec::new();
    valid.encode(&mut encoded)?;
    assert!(ObservationHistory::decode(&encoded).is_ok());
    let invalid = ObservationHistory::new(ResourceIdentity { account: "not-an-account", region: "us-east-1", kind: "aws::ec2::instance", id: "ok" }, &hash, 1, 1, "source");
    assert_eq!(invalid, Err(CodecError::InvalidKey));
    let mut bad_cbor = encoded;
    bad_cbor[3] = b'x';
    assert_eq!(ObservationHistory::decode(&bad_cbor), Err(CodecError::InvalidKey));
    Ok(())
}

#[test]
fn history_and_codec_boundaries_are_checked() -> Result<(), Box<dyn std::error::Error>> {
    let hash = [0; 32];
    assert!(history("123456789012", "x", &hash, 9, 9, &"p".repeat(MAX_PROVENANCE_BYTES)).is_ok());
    assert_eq!(history("123456789012", "x", &hash, 10, 9, "p"), Err(CodecError::InvalidHistory));
    assert_eq!(history("123456789012", "x", &hash, 0, 0, &"p".repeat(MAX_PROVENANCE_BYTES + 1)), Err(CodecError::InvalidHistory));
    let record = history("123456789012", "x", &hash, 0, 0, "source")?;
    let mut bytes = Vec::new();
    record.encode(&mut bytes)?;
    bytes.push(0);
    assert_eq!(ObservationHistory::decode(&bytes), Err(CodecError::Trailing));
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: proptest::test_runner::RngSeed::Fixed(303),
        cases: 64,
        ..ProptestConfig::default()
    })]

    #[test]
    fn arbitrary_cbor_is_rejected_or_decodes_to_a_roundtrippable_borrowed_record(
        input in proptest::collection::vec(any::<u8>(), 0..512)
    ) {
        if let Ok(decoded) = ObservationHistory::decode(&input) {
            let mut encoded = Vec::new();
            prop_assert!(decoded.encode(&mut encoded).is_ok());
            let second = ObservationHistory::decode(&encoded);
            prop_assert_eq!(second, Ok(decoded));
        }
    }
}

#[test]
fn every_truncated_record_is_rejected() -> Result<(), Box<dyn std::error::Error>> {
    let hash = [3; 32];
    let record = history("123456789012", "truncate", &hash, 1, 2, "source")?;
    let mut bytes = Vec::new();
    record.encode(&mut bytes)?;
    (0..bytes.len()).try_for_each(|end| match ObservationHistory::decode(&bytes[..end]) {
        Ok(_) => Err(Box::<dyn std::error::Error>::from("truncated record decoded")),
        Err(_) => Ok(()),
    })?;
    Ok(())
}
