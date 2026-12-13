use super::*;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn given_reviewed_relation_when_hashed_then_legacy_input_bytes_are_unchanged() -> TestResult {
    let legacy = concat!(
        "\x0e\0\0\0AWS::Oam::Link",
        "\0\x01\0\0\0\x01\0\0\0",
        "\x0e\0\0\0AWS::Oam::Sink",
        "\x01\0\0\0\x0e\0\0\0AWS::Oam::Sink",
        "\x01\0\0\0\x02\0\0\0",
        "\x0a\0\0\0REFERENCES\0\0",
    );
    let rule = super::super::tests::declared_rule()?;
    let mut hash = Sha256::new();
    relation(&mut hash, &rule)?;
    let actual: [u8; 32] = hash.finalize().into();
    let expected: [u8; 32] = Sha256::digest(legacy.as_bytes()).into();
    if actual != expected {
        return Err(format!("legacy digest mismatch: {actual:?} != {expected:?}").into());
    }
    Ok(())
}

#[test]
fn given_identical_relations_when_provenance_changes_then_authority_digests_differ() -> TestResult {
    let mut rule = super::super::tests::declared_rule()?;
    let mut reviewed = Sha256::new();
    relation(&mut reviewed, &rule)?;
    rule.edge_source = inventory_core::inventory::EdgeSource::Model;
    let mut model = Sha256::new();
    relation(&mut model, &rule)?;
    let reviewed: [u8; 32] = reviewed.finalize().into();
    let model: [u8; 32] = model.finalize().into();
    if reviewed == model {
        return Err("distinct provenance produced the same authority digest".into());
    }
    Ok(())
}

#[test]
fn given_cached_source_facet_when_building_page_authority_then_digest_matches_legacy_encoding()
-> TestResult {
    let registry_digest = [0x31; 32];
    let source_facet = b"encoded ownership scope";
    let bindings = b"bound request bytes";

    let actual = page_authority_base(&registry_digest, source_facet, bindings)?;
    // Frozen v3 input: domain, registry digest, little-endian u32 length,
    // source bytes, then SHA-256 of the bound request.
    let expected = [
        0x55, 0xce, 0xb9, 0x69, 0xa7, 0x9e, 0xac, 0x68, 0xba, 0x72, 0xcb, 0xc7, 0x9a, 0x51, 0x47,
        0xd3, 0x8c, 0x65, 0x87, 0x98, 0x38, 0x1f, 0x4a, 0xe8, 0xab, 0xa7, 0xba, 0xf1, 0xe7, 0xe6,
        0x2a, 0xe5,
    ];
    if actual != expected {
        return Err(format!("legacy digest mismatch: {actual:?} != {expected:?}").into());
    }
    Ok(())
}
