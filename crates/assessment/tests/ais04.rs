use inventory_assessment::snapshot::s04::{
    MAX_TAG_CODEC_BYTES, TagCodecError, TagHistory, TagPair,
};
use inventory_core::inventory::{
    AccountId, Kind, Region, ResourceId, ResourceKey, TagCoverage, TagObservation, TagSource,
};
use proptest::prelude::*;

fn resource() -> Result<ResourceKey, Box<dyn std::error::Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("aws::ec2::instance")?,
        id: ResourceId::parse("i-0abc123")?,
    })
}

fn other_resource() -> Result<ResourceKey, Box<dyn std::error::Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::Global,
        kind: Kind::parse("aws::s3::bucket")?,
        id: ResourceId::parse("i-0abc123")?,
    })
}

#[allow(clippy::too_many_arguments)]
fn wire(
    version: u8,
    account: &str,
    region: &str,
    kind: &str,
    id: &str,
    coverage: u8,
    source: u8,
    observed_at_ms: i64,
    last_complete_at_ms: Option<i64>,
    tags: &[(&str, &str)],
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut output = Vec::new();
    let mut encoder = minicbor::Encoder::new(&mut output);
    encoder.array(10).map_err(|_| "fixture")?;
    encoder.u8(version).map_err(|_| "fixture")?;
    encoder.str(account).map_err(|_| "fixture")?;
    encoder.str(region).map_err(|_| "fixture")?;
    encoder.str(kind).map_err(|_| "fixture")?;
    encoder.str(id).map_err(|_| "fixture")?;
    encoder.u8(coverage).map_err(|_| "fixture")?;
    encoder.u8(source).map_err(|_| "fixture")?;
    encoder.i64(observed_at_ms).map_err(|_| "fixture")?;
    match last_complete_at_ms {
        Some(value) => {
            encoder.i64(value).map_err(|_| "fixture")?;
        }
        None => {
            encoder.null().map_err(|_| "fixture")?;
        }
    }
    encoder
        .array(u64::try_from(tags.len()).map_err(|_| "fixture")?)
        .map_err(|_| "fixture")?;
    for (key, value) in tags {
        encoder.array(2).map_err(|_| "fixture")?;
        encoder.str(key).map_err(|_| "fixture")?;
        encoder.str(value).map_err(|_| "fixture")?;
    }
    Ok(output)
}

fn valid_wire(
    coverage: u8,
    source: u8,
    tags: &[(&str, &str)],
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    wire(
        1,
        "123456789012",
        "us-east-1",
        "aws::ec2::instance",
        "i-0abc123",
        coverage,
        source,
        100,
        Some(100),
        tags,
    )
}

#[test]
fn complete_empty_set_survives_roundtrip_and_consuming_observation()
-> Result<(), Box<dyn std::error::Error>> {
    let history = TagHistory::new(
        resource()?,
        TagCoverage::Complete,
        TagSource::Dedicated,
        1_700_000_000_000,
        Some(1_700_000_000_000),
        Vec::new(),
    )?;
    let bytes = history.to_bytes()?;
    let decoded = TagHistory::decode(&bytes)?;
    assert_eq!(decoded, history);
    assert_eq!(decoded.coverage(), TagCoverage::Complete);
    assert_eq!(decoded.source(), TagSource::Dedicated);
    assert_eq!(decoded.observed_at_ms(), 1_700_000_000_000);
    assert_eq!(decoded.last_complete_at_ms(), Some(1_700_000_000_000));
    assert!(decoded.tags().is_empty());

    let consumed: TagObservation = decoded.observation()?;
    assert_eq!(consumed.resource(), &resource()?);
    assert_eq!(consumed.coverage(), TagCoverage::Complete);
    assert_eq!(consumed.source(), TagSource::Dedicated);
    assert!(consumed.tags().is_empty());

    let reopened = TagHistory::decode(&bytes)?.observation()?;
    assert_eq!(reopened, consumed);
    Ok(())
}

#[test]
fn unknown_coverage_code_is_rejected_immediately_after_valid_decode()
-> Result<(), Box<dyn std::error::Error>> {
    let valid_bytes = valid_wire(0, 1, &[])?;
    let accepted = TagHistory::decode(&valid_bytes)?;
    assert_eq!(accepted.coverage(), TagCoverage::Complete);
    assert!(accepted.tags().is_empty());

    for code in [4_u8, 5, 127, 128, 255] {
        let rejected = valid_wire(code, 1, &[])?;
        assert_eq!(
            TagHistory::decode(&rejected),
            Err(TagCodecError::UnknownCoverage(code))
        );
    }
    let rejected = valid_wire(0, 2, &[])?;
    assert_eq!(
        TagHistory::decode(&rejected),
        Err(TagCodecError::UnknownSource(2))
    );
    assert_eq!(TagHistory::decode(&valid_bytes)?, accepted);
    Ok(())
}

#[test]
fn failed_observation_keeps_stale_values_and_last_complete()
-> Result<(), Box<dyn std::error::Error>> {
    let stale = [
        TagPair { key: "env", value: "prod" },
        TagPair { key: "owner", value: "ops" },
    ];
    let complete = TagHistory::new(
        resource()?,
        TagCoverage::Complete,
        TagSource::Dedicated,
        20,
        Some(20),
        stale.to_vec(),
    )?;
    for observed in [20, 21] {
        let failed = complete.failed(TagSource::Inline, observed)?;
        assert_eq!(failed.coverage(), TagCoverage::Failed);
        assert_eq!(failed.source(), TagSource::Inline);
        assert_eq!(failed.observed_at_ms(), observed);
        assert_eq!(failed.last_complete_at_ms(), Some(20));
        assert_eq!(failed.tags(), stale.as_slice());
        let bytes = failed.to_bytes()?;
        let decoded = TagHistory::decode(&bytes)?;
        assert_eq!(decoded, failed);
        let consumed = decoded.observation()?;
        assert_eq!(consumed.coverage(), TagCoverage::Failed);
        assert_eq!(consumed.source(), TagSource::Inline);
        assert_eq!(consumed.tags().len(), 2);
        let first = consumed.tags().first().ok_or("missing first failed tag")?;
        assert_eq!(first.key(), "env");
        assert_eq!(first.value(), "prod");
    }
    assert_eq!(
        complete.failed(TagSource::Inline, 19),
        Err(TagCodecError::InvalidTimestamps)
    );
    let preserved = wire(
        1,
        "123456789012",
        "us-east-1",
        "aws::ec2::instance",
        "i-0abc123",
        2,
        0,
        21,
        None,
        &[("env", "prod")],
    )?;
    let decoded = TagHistory::decode(&preserved)?;
    assert_eq!(decoded.coverage(), TagCoverage::Failed);
    assert_eq!(decoded.last_complete_at_ms(), None);
    assert_eq!(
        decoded.tags(),
        &[TagPair { key: "env", value: "prod" }]
    );
    Ok(())
}

#[test]
fn every_coverage_and_source_roundtrips_independently_of_values()
-> Result<(), Box<dyn std::error::Error>> {
    let cases = [
        (TagCoverage::Complete, 5_i64, Some(5_i64), false),
        (TagCoverage::Partial, 11, Some(7), true),
        (TagCoverage::Failed, 12, Some(7), true),
        (TagCoverage::Unobserved, 0, None, false),
    ];
    for (coverage, observed, last, has_stale_tag) in cases {
        for source in [TagSource::Inline, TagSource::Dedicated] {
            let tags = if has_stale_tag {
                vec![TagPair { key: "stale", value: "yes" }]
            } else {
                Vec::new()
            };
            let expected = tags.as_slice();
            let history = TagHistory::new(
                resource()?,
                coverage,
                source,
                observed,
                last,
                tags,
            )?;
            assert_eq!(history.tags(), expected);
            let bytes = history.to_bytes()?;
            let decoded = TagHistory::decode(&bytes)?;
            assert_eq!(decoded.coverage(), coverage);
            assert_eq!(decoded.source(), source);
            assert_eq!(decoded.observed_at_ms(), observed);
            assert_eq!(decoded.last_complete_at_ms(), last);
            assert_eq!(decoded.tags(), expected);
            let consumed = decoded.observation()?;
            assert_eq!(consumed.coverage(), coverage);
            assert_eq!(consumed.source(), source);
        }
    }
    Ok(())
}

#[test]
fn construction_and_cbor_bounds_are_checked() -> Result<(), Box<dyn std::error::Error>> {
    let long_key = "k".repeat(128);
    let long_value = "v".repeat(256);
    let maximum = vec![TagPair {
        key: &long_key,
        value: &long_value,
    }];
    let boundary = TagHistory::new(
        resource()?,
        TagCoverage::Complete,
        TagSource::Inline,
        i64::MAX,
        Some(i64::MAX),
        maximum,
    )?;
    assert_eq!(TagHistory::decode(&boundary.to_bytes()?)?, boundary);
    let zero = TagHistory::new(
        resource()?,
        TagCoverage::Complete,
        TagSource::Inline,
        0,
        Some(0),
        Vec::new(),
    )?;
    assert_eq!(TagHistory::decode(&zero.to_bytes()?)?, zero);

    let too_long_key = "k".repeat(129);
    assert_eq!(
        TagHistory::new(
            resource()?,
            TagCoverage::Complete,
            TagSource::Inline,
            1,
            Some(1),
            vec![TagPair {
                key: &too_long_key,
                value: "v"
            }],
        ),
        Err(TagCodecError::InvalidTag)
    );
    let too_long_value = "v".repeat(257);
    assert_eq!(
        TagHistory::new(
            resource()?,
            TagCoverage::Complete,
            TagSource::Inline,
            1,
            Some(1),
            vec![TagPair {
                key: "k",
                value: &too_long_value
            }],
        ),
        Err(TagCodecError::InvalidTag)
    );
    for (key, value) in [("", "v"), ("bad\nkey", "v"), ("k", "bad\0value")] {
        assert_eq!(
            TagHistory::new(
                resource()?,
                TagCoverage::Complete,
                TagSource::Inline,
                1,
                Some(1),
                vec![TagPair { key, value }],
            ),
            Err(TagCodecError::InvalidTag)
        );
    }
    assert_eq!(
        TagHistory::new(
            resource()?,
            TagCoverage::Complete,
            TagSource::Inline,
            1,
            Some(1),
            vec![
                TagPair { key: "b", value: "1" },
                TagPair { key: "a", value: "2" },
            ],
        )?
        .tags(),
        &[
            TagPair { key: "a", value: "2" },
            TagPair { key: "b", value: "1" },
        ]
    );
    assert_eq!(
        TagHistory::new(
            resource()?,
            TagCoverage::Complete,
            TagSource::Inline,
            1,
            Some(1),
            vec![
                TagPair { key: "a", value: "1" },
                TagPair { key: "a", value: "2" },
            ],
        ),
        Err(TagCodecError::DuplicateTag)
    );
    let mut pairs = Vec::new();
    for index in 0..100 {
        pairs.push((format!("k{index:03}"), "v".to_owned()));
    }
    let borrowed: Vec<TagPair<'_>> = pairs
        .iter()
        .map(|(key, value)| TagPair {
            key: key.as_str(),
            value: value.as_str(),
        })
        .collect();
    assert!(TagHistory::new(
        resource()?,
        TagCoverage::Complete,
        TagSource::Inline,
        1,
        Some(1),
        borrowed,
    )
    .is_ok());
    let mut pairs = Vec::new();
    for index in 0..101 {
        pairs.push((format!("k{index:03}"), "v".to_owned()));
    }
    let borrowed: Vec<TagPair<'_>> = pairs
        .iter()
        .map(|(key, value)| TagPair {
            key: key.as_str(),
            value: value.as_str(),
        })
        .collect();
    assert_eq!(
        TagHistory::new(
            resource()?,
            TagCoverage::Complete,
            TagSource::Inline,
            1,
            Some(1),
            borrowed,
        ),
        Err(TagCodecError::TooManyTags)
    );
    Ok(())
}

#[test]
fn timestamp_invariants_reject_incomplete_and_regressing_states()
-> Result<(), Box<dyn std::error::Error>> {
    let bad = [
        (TagCoverage::Complete, 5_i64, None),
        (TagCoverage::Complete, 5, Some(4)),
        (TagCoverage::Complete, -1, Some(-1)),
        (TagCoverage::Partial, 5, Some(6)),
        (TagCoverage::Partial, 5, Some(-1)),
        (TagCoverage::Failed, -2, None),
        (TagCoverage::Unobserved, 1, Some(-5)),
    ];
    for (coverage, observed, last) in bad {
        assert_eq!(
            TagHistory::new(
                resource()?,
                coverage,
                TagSource::Inline,
                observed,
                last,
                Vec::new(),
            ),
            Err(TagCodecError::InvalidTimestamps)
        );
    }
    let partial_none = TagHistory::new(
        resource()?,
        TagCoverage::Partial,
        TagSource::Inline,
        5,
        None,
        Vec::new(),
    )?;
    assert_eq!(partial_none.last_complete_at_ms(), None);
    assert_eq!(TagHistory::decode(&partial_none.to_bytes()?)?, partial_none);
    let stale_partial = TagHistory::new(
        resource()?,
        TagCoverage::Partial,
        TagSource::Inline,
        9,
        Some(5),
        Vec::new(),
    )?;
    assert_eq!(stale_partial.last_complete_at_ms(), Some(5));
    Ok(())
}

#[test]
fn decoded_tags_borrow_input_and_bad_wire_is_rejected() -> Result<(), Box<dyn std::error::Error>> {
    let wire_bytes = valid_wire(1, 1, &[("env", "prod"), ("team", "core")])?;
    let decoded = TagHistory::decode(&wire_bytes)?;
    let first = decoded.tags().first().ok_or("missing first decoded tag")?;
    assert_eq!(first.key, "env");
    assert_eq!(first.value, "prod");
    let range = wire_bytes.as_ptr_range();
    for pair in decoded.tags() {
        assert!(range.contains(&pair.key.as_ptr()));
        assert!(range.contains(&pair.value.as_ptr()));
    }
    assert_eq!(
        TagHistory::decode(&valid_wire(2, 1, &[])?),
        Err(TagCodecError::Version(2))
    );
    assert_eq!(
        TagHistory::decode(&wire(
            1,
            "bad-account",
            "us-east-1",
            "aws::ec2::instance",
            "i-1",
            0,
            1,
            1,
            Some(1),
            &[],
        )?),
        Err(TagCodecError::InvalidResource)
    );
    assert_eq!(
        TagHistory::decode(&wire(
            1,
            "123456789012",
            "us-east-1",
            "aws::ec2::instance",
            "i-1",
            0,
            1,
            1,
            None,
            &[],
        )?),
        Err(TagCodecError::InvalidTimestamps)
    );
    assert_eq!(
        TagHistory::decode(&wire(
            1,
            "123456789012",
            "us-east-1",
            "aws::ec2::instance",
            "i-1",
            0,
            1,
            1,
            Some(1),
            &[("b", "1"), ("a", "2")],
        )?),
        Err(TagCodecError::NonCanonical)
    );
    assert_eq!(
        TagHistory::decode(&wire(
            1,
            "123456789012",
            "us-east-1",
            "aws::ec2::instance",
            "i-1",
            0,
            1,
            1,
            Some(1),
            &[("a", "1"), ("a", "2")],
        )?),
        Err(TagCodecError::DuplicateTag)
    );
    let mut trailing = valid_wire(0, 0, &[])?;
    trailing.push(0);
    assert_eq!(TagHistory::decode(&trailing), Err(TagCodecError::Trailing));
    let valid = valid_wire(0, 0, &[])?;
    for length in 0..valid.len() {
        let prefix = valid.get(..length).ok_or("prefix bounds")?;
        assert!(TagHistory::decode(prefix).is_err());
    }
    let mut wrong_fields = Vec::new();
    let mut encoder = minicbor::Encoder::new(&mut wrong_fields);
    encoder.array(9).map_err(|_| "fixture")?;
    assert_eq!(
        TagHistory::decode(&wrong_fields),
        Err(TagCodecError::Malformed)
    );
    let oversized = vec![0_u8; MAX_TAG_CODEC_BYTES.saturating_add(1)];
    assert_eq!(TagHistory::decode(&oversized), Err(TagCodecError::Bytes));
    Ok(())
}

#[test]
fn identity_is_part_of_preserved_tag_observation() -> Result<(), Box<dyn std::error::Error>> {
    let left = TagHistory::new(
        resource()?,
        TagCoverage::Complete,
        TagSource::Dedicated,
        2,
        Some(2),
        Vec::new(),
    )?;
    let right = TagHistory::new(
        other_resource()?,
        TagCoverage::Complete,
        TagSource::Dedicated,
        2,
        Some(2),
        Vec::new(),
    )?;
    assert_ne!(left.observation()?.resource(), right.observation()?.resource());
    assert_eq!(TagHistory::decode(&left.to_bytes()?)?.resource(), &resource()?);
    assert_eq!(
        TagHistory::decode(&right.to_bytes()?)?.resource(),
        &other_resource()?
    );
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: proptest::test_runner::RngSeed::Fixed(404),
        cases: 64,
        ..ProptestConfig::default()
    })]

    #[test]
    fn arbitrary_wire_bytes_are_rejected_or_roundtrip(
        input in proptest::collection::vec(any::<u8>(), 0..512)
    ) {
        if let Ok(decoded) = TagHistory::decode(&input) {
            match decoded.to_bytes() {
                Ok(bytes) => {
                    prop_assert_eq!(TagHistory::decode(&bytes), Ok(decoded));
                }
                Err(error) => {
                    prop_assert_eq!(error, TagCodecError::Bytes);
                }
            }
        }
    }
}
