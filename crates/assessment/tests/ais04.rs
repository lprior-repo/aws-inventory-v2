#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_assessment::snapshot::s04::{
    MAX_TAG_CODEC_BYTES, TagCodecError, TagHistory, TagPair,
};
use inventory_core::inventory::{
    AccountId, Kind, Region, ResourceId, ResourceKey, TagCoverage, TagObservation, TagSource,
};
use proptest::prelude::*;

#[macro_use]
#[path = "support/checks.rs"]
mod checks;

type TestResult = Result<(), Box<dyn std::error::Error>>;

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

struct WireFixture<'a> {
    version: u8,
    account: &'a str,
    region: &'a str,
    kind: &'a str,
    id: &'a str,
    coverage: u8,
    source: u8,
    observed_at_ms: i64,
    last_complete_at_ms: Option<i64>,
    tags: &'a [(&'a str, &'a str)],
}

impl Default for WireFixture<'static> {
    fn default() -> Self {
        Self {
            version: 1,
            account: "123456789012",
            region: "us-east-1",
            kind: "aws::ec2::instance",
            id: "i-0abc123",
            coverage: 0,
            source: 1,
            observed_at_ms: 100,
            last_complete_at_ms: Some(100),
            tags: &[],
        }
    }
}

impl WireFixture<'_> {
    fn bytes(&self) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        let mut output = Vec::new();
        let mut encoder = minicbor::Encoder::new(&mut output);
        encoder.array(10).map_err(|_| "fixture")?;
        encoder.u8(self.version).map_err(|_| "fixture")?;
        encoder.str(self.account).map_err(|_| "fixture")?;
        encoder.str(self.region).map_err(|_| "fixture")?;
        encoder.str(self.kind).map_err(|_| "fixture")?;
        encoder.str(self.id).map_err(|_| "fixture")?;
        encoder.u8(self.coverage).map_err(|_| "fixture")?;
        encoder.u8(self.source).map_err(|_| "fixture")?;
        encoder.i64(self.observed_at_ms).map_err(|_| "fixture")?;
        match self.last_complete_at_ms {
            Some(value) => {
                encoder.i64(value).map_err(|_| "fixture")?;
            }
            None => {
                encoder.null().map_err(|_| "fixture")?;
            }
        }
        encoder
            .array(u64::try_from(self.tags.len()).map_err(|_| "fixture")?)
            .map_err(|_| "fixture")?;
        for (key, value) in self.tags {
            encoder.array(2).map_err(|_| "fixture")?;
            encoder.str(key).map_err(|_| "fixture")?;
            encoder.str(value).map_err(|_| "fixture")?;
        }
        Ok(output)
    }
}

fn valid_wire(
    coverage: u8,
    source: u8,
    tags: &[(&str, &str)],
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    WireFixture {
        coverage,
        source,
        tags,
        ..WireFixture::default()
    }
    .bytes()
}

fn history_with<'a>(
    coverage: TagCoverage,
    source: TagSource,
    observed_at_ms: i64,
    last_complete_at_ms: Option<i64>,
    tags: Vec<TagPair<'a>>,
) -> Result<TagHistory<'a>, TagCodecError> {
    TagHistory::new(
        resource().map_err(|_| TagCodecError::InvalidResource)?,
        coverage,
        source,
        observed_at_ms,
        last_complete_at_ms,
        tags,
    )
}

fn inline_history<'a>(
    coverage: TagCoverage,
    observed_at_ms: i64,
    last_complete_at_ms: Option<i64>,
    tags: Vec<TagPair<'a>>,
) -> Result<TagHistory<'a>, TagCodecError> {
    history_with(
        coverage,
        TagSource::Inline,
        observed_at_ms,
        last_complete_at_ms,
        tags,
    )
}

fn keyed_pairs(count: usize) -> Vec<(String, String)> {
    (0..count)
        .map(|index| (format!("k{index:03}"), "v".to_owned()))
        .collect()
}

fn borrowed_pairs(pairs: &[(String, String)]) -> Vec<TagPair<'_>> {
    pairs
        .iter()
        .map(|(key, value)| TagPair {
            key: key.as_str(),
            value: value.as_str(),
        })
        .collect()
}

#[test]
fn complete_empty_set_survives_roundtrip_and_consuming_observation() -> TestResult {
    let history = history_with(
        TagCoverage::Complete,
        TagSource::Dedicated,
        1_700_000_000_000,
        Some(1_700_000_000_000),
        Vec::new(),
    )?;
    let bytes = history.to_bytes()?;
    let decoded = TagHistory::decode(&bytes)?;
    check_eq!(decoded, history);
    check_eq!(decoded.coverage(), TagCoverage::Complete);
    check_eq!(decoded.source(), TagSource::Dedicated);
    check_eq!(decoded.observed_at_ms(), 1_700_000_000_000);
    check_eq!(decoded.last_complete_at_ms(), Some(1_700_000_000_000));
    check!(decoded.tags().is_empty());

    let consumed: TagObservation = decoded.observation()?;
    check_eq!(consumed.resource(), &resource()?);
    check_eq!(consumed.coverage(), TagCoverage::Complete);
    check_eq!(consumed.source(), TagSource::Dedicated);
    check!(consumed.tags().is_empty());

    let reopened = TagHistory::decode(&bytes)?.observation()?;
    check_eq!(reopened, consumed);
    Ok(())
}

#[test]
fn unknown_coverage_code_is_rejected_immediately_after_valid_decode() -> TestResult {
    let valid_bytes = valid_wire(0, 1, &[])?;
    let accepted = TagHistory::decode(&valid_bytes)?;
    check_eq!(accepted.coverage(), TagCoverage::Complete);
    check!(accepted.tags().is_empty());

    for code in [4_u8, 5, 127, 128, 255] {
        let rejected = valid_wire(code, 1, &[])?;
        check_eq!(
            TagHistory::decode(&rejected),
            Err(TagCodecError::UnknownCoverage(code))
        );
    }
    let rejected = valid_wire(0, 2, &[])?;
    check_eq!(
        TagHistory::decode(&rejected),
        Err(TagCodecError::UnknownSource(2))
    );
    check_eq!(TagHistory::decode(&valid_bytes)?, accepted);
    Ok(())
}

#[test]
fn failed_observation_keeps_stale_values_and_last_complete() -> TestResult {
    let stale = [
        TagPair {
            key: "env",
            value: "prod",
        },
        TagPair {
            key: "owner",
            value: "ops",
        },
    ];
    let complete = history_with(
        TagCoverage::Complete,
        TagSource::Dedicated,
        20,
        Some(20),
        stale.to_vec(),
    )?;
    for observed in [20, 21] {
        let failed = complete.failed(TagSource::Inline, observed)?;
        check_eq!(failed.resource(), &resource()?);
        check_eq!(failed.coverage(), TagCoverage::Failed);
        check_eq!(failed.source(), TagSource::Inline);
        check_eq!(failed.observed_at_ms(), observed);
        check_eq!(failed.last_complete_at_ms(), Some(20));
        check_eq!(failed.tags(), stale.as_slice());
        let bytes = failed.to_bytes()?;
        let decoded = TagHistory::decode(&bytes)?;
        check_eq!(decoded, failed);
        let consumed = decoded.observation()?;
        check_eq!(consumed.coverage(), TagCoverage::Failed);
        check_eq!(consumed.source(), TagSource::Inline);
        let first = consumed.tags().first().ok_or("missing first failed tag")?;
        check_eq!(first.key(), "env");
        check_eq!(first.value(), "prod");
    }
    check_eq!(
        complete.failed(TagSource::Inline, 19),
        Err(TagCodecError::InvalidTimestamps)
    );
    Ok(())
}

#[test]
fn failed_wire_without_last_complete_preserves_stale_tags() -> TestResult {
    let preserved = WireFixture {
        coverage: 2,
        source: 0,
        observed_at_ms: 21,
        last_complete_at_ms: None,
        tags: &[("env", "prod")],
        ..WireFixture::default()
    }
    .bytes()?;
    let decoded = TagHistory::decode(&preserved)?;
    check_eq!(decoded.coverage(), TagCoverage::Failed);
    check_eq!(decoded.last_complete_at_ms(), None);
    check_eq!(
        decoded.tags(),
        &[TagPair {
            key: "env",
            value: "prod"
        }]
    );
    Ok(())
}

#[test]
fn every_coverage_and_source_roundtrips_independently_of_values() -> TestResult {
    let cases = [
        (TagCoverage::Complete, 5_i64, Some(5_i64), false),
        (TagCoverage::Partial, 11, Some(7), true),
        (TagCoverage::Failed, 12, Some(7), true),
        (TagCoverage::Unobserved, 0, None, false),
    ];
    for (coverage, observed, last, has_stale_tag) in cases {
        for source in [TagSource::Inline, TagSource::Dedicated] {
            let stale = [TagPair {
                key: "stale",
                value: "yes",
            }];
            let expected = if has_stale_tag { stale.as_slice() } else { &[] };
            let history = history_with(coverage, source, observed, last, expected.to_vec())?;
            check_eq!(history.tags(), expected);
            let bytes = history.to_bytes()?;
            let decoded = TagHistory::decode(&bytes)?;
            check_eq!(decoded.coverage(), coverage);
            check_eq!(decoded.source(), source);
            check_eq!(decoded.observed_at_ms(), observed);
            check_eq!(decoded.last_complete_at_ms(), last);
            check_eq!(decoded.tags(), expected);
            let consumed = decoded.observation()?;
            check_eq!(consumed.coverage(), coverage);
            check_eq!(consumed.source(), source);
        }
    }
    Ok(())
}

#[test]
fn construction_accepts_boundary_identity_and_timestamps() -> TestResult {
    let long_key = "k".repeat(128);
    let long_value = "v".repeat(256);
    let boundary = inline_history(
        TagCoverage::Complete,
        i64::MAX,
        Some(i64::MAX),
        vec![TagPair {
            key: &long_key,
            value: &long_value,
        }],
    )?;
    let boundary_bytes = boundary.to_bytes()?;
    check_eq!(TagHistory::decode(&boundary_bytes)?, boundary);
    let zero = inline_history(TagCoverage::Complete, 0, Some(0), Vec::new())?;
    let zero_bytes = zero.to_bytes()?;
    check_eq!(TagHistory::decode(&zero_bytes)?, zero);
    Ok(())
}

#[test]
fn construction_rejects_invalid_tag_shapes() -> TestResult {
    let too_long_key = "k".repeat(129);
    let too_long_value = "v".repeat(257);
    for (key, value) in [
        (too_long_key.as_str(), "v"),
        ("k", too_long_value.as_str()),
        ("", "v"),
        ("bad\nkey", "v"),
        ("k", "bad\0value"),
    ] {
        let result = inline_history(
            TagCoverage::Complete,
            1,
            Some(1),
            vec![TagPair { key, value }],
        );
        check!(matches!(result, Err(TagCodecError::InvalidTag)));
    }
    Ok(())
}

#[test]
fn construction_sorts_tags_and_rejects_duplicate_keys() -> TestResult {
    let sorted = inline_history(
        TagCoverage::Complete,
        1,
        Some(1),
        vec![
            TagPair {
                key: "b",
                value: "1",
            },
            TagPair {
                key: "a",
                value: "2",
            },
        ],
    )?;
    check_eq!(
        sorted.tags(),
        &[
            TagPair {
                key: "a",
                value: "2"
            },
            TagPair {
                key: "b",
                value: "1"
            },
        ]
    );
    let duplicate = inline_history(
        TagCoverage::Complete,
        1,
        Some(1),
        vec![
            TagPair {
                key: "a",
                value: "1",
            },
            TagPair {
                key: "a",
                value: "2",
            },
        ],
    );
    check!(matches!(duplicate, Err(TagCodecError::DuplicateTag)));
    Ok(())
}

#[test]
fn construction_enforces_tag_count_bound() -> TestResult {
    let pairs_at_bound = keyed_pairs(100);
    let borrowed = borrowed_pairs(&pairs_at_bound);
    check!(inline_history(TagCoverage::Complete, 1, Some(1), borrowed).is_ok());
    let pairs_over_bound = keyed_pairs(101);
    let next_borrowed = borrowed_pairs(&pairs_over_bound);
    check!(matches!(
        inline_history(TagCoverage::Complete, 1, Some(1), next_borrowed),
        Err(TagCodecError::TooManyTags)
    ));
    Ok(())
}

#[test]
fn timestamp_invariants_reject_incomplete_and_regressing_states() -> TestResult {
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
        let result = inline_history(coverage, observed, last, Vec::new());
        check!(matches!(result, Err(TagCodecError::InvalidTimestamps)));
    }
    let partial_none = inline_history(TagCoverage::Partial, 5, None, Vec::new())?;
    check_eq!(partial_none.last_complete_at_ms(), None);
    let partial_bytes = partial_none.to_bytes()?;
    check_eq!(TagHistory::decode(&partial_bytes)?, partial_none);
    let stale_partial = inline_history(TagCoverage::Partial, 9, Some(5), Vec::new())?;
    check_eq!(stale_partial.last_complete_at_ms(), Some(5));
    Ok(())
}

#[test]
fn decoded_tags_borrow_input_and_reject_bad_identity_or_version() -> TestResult {
    let wire_bytes = valid_wire(1, 1, &[("env", "prod"), ("team", "core")])?;
    let decoded = TagHistory::decode(&wire_bytes)?;
    let first = decoded.tags().first().ok_or("missing first decoded tag")?;
    check_eq!(first.key, "env");
    check_eq!(first.value, "prod");
    let range = wire_bytes.as_ptr_range();
    for pair in decoded.tags() {
        check!(range.contains(&pair.key.as_ptr()));
        check!(range.contains(&pair.value.as_ptr()));
    }
    let unsupported_version = WireFixture {
        version: 2,
        coverage: 1,
        source: 1,
        ..WireFixture::default()
    }
    .bytes()?;
    check_eq!(
        TagHistory::decode(&unsupported_version),
        Err(TagCodecError::Version(2))
    );
    let bad_account = WireFixture {
        account: "bad-account",
        id: "i-1",
        observed_at_ms: 1,
        last_complete_at_ms: Some(1),
        ..WireFixture::default()
    }
    .bytes()?;
    check_eq!(
        TagHistory::decode(&bad_account),
        Err(TagCodecError::InvalidResource)
    );
    let bad_timestamps = WireFixture {
        id: "i-1",
        observed_at_ms: 1,
        last_complete_at_ms: None,
        ..WireFixture::default()
    }
    .bytes()?;
    check_eq!(
        TagHistory::decode(&bad_timestamps),
        Err(TagCodecError::InvalidTimestamps)
    );
    Ok(())
}

#[test]
fn decoded_wire_rejects_order_duplicates_trailing_and_short_input() -> TestResult {
    let unsorted = WireFixture {
        id: "i-1",
        observed_at_ms: 1,
        last_complete_at_ms: Some(1),
        tags: &[("b", "1"), ("a", "2")],
        ..WireFixture::default()
    }
    .bytes()?;
    check_eq!(
        TagHistory::decode(&unsorted),
        Err(TagCodecError::NonCanonical)
    );
    let duplicate = WireFixture {
        id: "i-1",
        observed_at_ms: 1,
        last_complete_at_ms: Some(1),
        tags: &[("a", "1"), ("a", "2")],
        ..WireFixture::default()
    }
    .bytes()?;
    check_eq!(
        TagHistory::decode(&duplicate),
        Err(TagCodecError::DuplicateTag)
    );
    let mut trailing = valid_wire(0, 0, &[])?;
    trailing.push(0);
    check_eq!(TagHistory::decode(&trailing), Err(TagCodecError::Trailing));
    let valid = valid_wire(0, 0, &[])?;
    for length in 0..valid.len() {
        let prefix = valid.get(..length).ok_or("prefix bounds")?;
        check!(TagHistory::decode(prefix).is_err());
    }
    Ok(())
}

#[test]
fn decoded_wire_rejects_malformed_header_and_oversized_input() -> TestResult {
    let mut wrong_fields = Vec::new();
    let mut encoder = minicbor::Encoder::new(&mut wrong_fields);
    encoder.array(9).map_err(|_| "fixture")?;
    check_eq!(
        TagHistory::decode(&wrong_fields),
        Err(TagCodecError::Malformed)
    );
    let oversized = vec![0_u8; MAX_TAG_CODEC_BYTES.saturating_add(1)];
    check_eq!(TagHistory::decode(&oversized), Err(TagCodecError::Bytes));
    Ok(())
}

#[test]
fn identity_is_part_of_preserved_tag_observation() -> TestResult {
    let left = history_with(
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
    check!(left.observation()?.resource() != right.observation()?.resource());
    let left_bytes = left.to_bytes()?;
    let right_bytes = right.to_bytes()?;
    check_eq!(TagHistory::decode(&left_bytes)?.resource(), &resource()?);
    check_eq!(
        TagHistory::decode(&right_bytes)?.resource(),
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
            let bytes = match decoded.to_bytes() {
                Ok(bytes) => bytes,
                Err(error) => {
                    prop_assert!(false, "decoded history failed to encode: {error}");
                    return Ok(());
                }
            };
            match TagHistory::decode(&bytes) {
                Ok(roundtrip) => prop_assert_eq!(roundtrip, decoded),
                Err(error) => prop_assert!(false, "encoded history failed to decode: {error}"),
            }
        }
    }
}
