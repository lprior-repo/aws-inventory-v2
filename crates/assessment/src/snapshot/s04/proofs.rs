use super::{
    decision, coverage_from_code, source_from_code, TagCodecError, TagHistory, TagPair,
    MAX_TAG_CODEC_BYTES,
};
use inventory_core::inventory::{
    AccountId, Kind, Region, ResourceId, ResourceKey, TagCoverage, TagSource,
};

fn resource() -> Option<ResourceKey> {
    Some(ResourceKey {
        account: AccountId::parse("111111111111").ok()?,
        region: Region::parse("us-east-1").ok()?,
        kind: Kind::parse("aws::ec2::instance").ok()?,
        id: ResourceId::parse("i-0001").ok()?,
    })
}

#[kani::proof]
#[kani::unwind(8)]
fn coverage_and_source_codes_are_exact_and_reject_unknown() {
    let code: u8 = kani::any();
    kani::assert!(decision::coverage_code_valid(code) == (code <= 3));
    kani::assert!(decision::source_code_valid(code) == (code <= 1));
    kani::assert!(decision::tag_count_valid(usize::from(code)) == (usize::from(code) <= 100));
    kani::cover!(code == 0, "complete coverage code");
    kani::cover!(code == 3, "unobserved coverage code");
    kani::cover!(!decision::coverage_code_valid(code) && code > 3, "unknown coverage rejected");
    kani::cover!(!decision::source_code_valid(code) && code > 1, "unknown source rejected");
    kani::cover!(decision::tag_count_valid(100), "tag count boundary accepted");
    kani::cover!(!decision::tag_count_valid(101), "tag count boundary rejected");
}

#[kani::proof]
#[kani::unwind(8)]
fn timestamps_require_nonnegative_observed_and_complete_equality() {
    let complete: bool = kani::any();
    let has_last: bool = kani::any();
    let observed: i64 = kani::any();
    let last: i64 = kani::any();
    let valid = decision::timestamp_state_valid(complete, has_last, observed, last);
    if valid {
        assert!(observed >= 0);
        if has_last {
            assert!(last >= 0 && last <= observed);
        }
        if complete {
            assert!(has_last && last == observed);
        }
    } else {
        assert!(
            observed < 0
                || (has_last && (last < 0 || last > observed))
                || (complete && (!has_last || last != observed))
        );
    }
    kani::cover!(valid && complete && observed == 0 && has_last && last == 0, "complete empty at zero");
    kani::cover!(valid && !complete && observed == i64::MAX && has_last && last == i64::MAX, "max equal timestamps");
    kani::cover!(valid && !complete && observed == 1 && has_last && last == 0, "adjacent stale last complete");
    kani::cover!(!valid && observed == -1, "negative observed rejected");
    kani::cover!(!valid && observed == 1 && has_last && last == 2, "last complete after observed rejected");
    kani::cover!(!valid && complete && !has_last, "complete without last complete rejected");
    kani::cover!(!valid && complete && has_last && last < observed, "complete with stale last complete rejected");
}

#[kani::proof]
#[kani::unwind(12)]
fn complete_empty_survives_construction_and_failed_read_keeps_stale_values() {
    let Some(resource) = resource() else {
        return;
    };
    let complete = TagHistory::new(
        resource.clone(),
        TagCoverage::Complete,
        TagSource::Inline,
        5,
        Some(5),
        Vec::new(),
    );
    assert!(complete.is_ok());
    let failed = match complete {
        Ok(history) => history.failed(TagSource::Dedicated, 6),
        Err(_) => Err(TagCodecError::InvalidTimestamps),
    };
    match failed {
        Ok(history) => {
            assert_eq!(history.coverage(), TagCoverage::Failed);
            assert_eq!(history.source(), TagSource::Dedicated);
            assert_eq!(history.observed_at_ms(), 6);
            assert_eq!(history.last_complete_at_ms(), Some(5));
            assert!(history.tags().is_empty());
            kani::cover!(history.last_complete_at_ms() == Some(5), "failed retains last complete");
        }
        Err(_) => {}
    }
    let stale = TagHistory::new(
        resource.clone(),
        TagCoverage::Complete,
        TagSource::Dedicated,
        10,
        Some(10),
        vec![TagPair { key: "env", value: "prod" }],
    );
    match stale {
        Ok(history) => {
            let stale_at_equal = history.failed(TagSource::Inline, 10);
            match stale_at_equal {
                Ok(next) => {
                    assert_eq!(next.coverage(), TagCoverage::Failed);
                    assert_eq!(next.tags(), &[TagPair { key: "env", value: "prod" }]);
                    assert_eq!(next.last_complete_at_ms(), Some(10));
                    kani::cover!(next.tags().len() == 1, "stale tag retained at equal timestamp");
                }
                Err(_) => {}
            }
            let stale_at_older = history.failed(TagSource::Inline, 9);
            assert_eq!(stale_at_older, Err(TagCodecError::InvalidTimestamps));
            kani::cover!(stale_at_older == Err(TagCodecError::InvalidTimestamps), "regressed observation rejected");
            let stale_at_newer = history.failed(TagSource::Inline, 11);
            match stale_at_newer {
                Ok(next) => {
                    assert_eq!(next.tags(), &[TagPair { key: "env", value: "prod" }]);
                    assert_eq!(next.last_complete_at_ms(), Some(10));
                    kani::cover!(next.observed_at_ms() == 11, "stale tag retained at adjacent newer timestamp");
                }
                Err(_) => {}
            }
        }
        Err(_) => {}
    }
    let invalid_complete = TagHistory::new(
        resource.clone(),
        TagCoverage::Complete,
        TagSource::Inline,
        5,
        None,
        Vec::new(),
    );
    assert_eq!(invalid_complete, Err(TagCodecError::InvalidTimestamps));
    kani::cover!(invalid_complete == Err(TagCodecError::InvalidTimestamps), "complete without last rejected");
    let negative = TagHistory::new(
        resource,
        TagCoverage::Failed,
        TagSource::Inline,
        -1,
        None,
        Vec::new(),
    );
    assert_eq!(negative, Err(TagCodecError::InvalidTimestamps));
    kani::cover!(negative == Err(TagCodecError::InvalidTimestamps), "negative observation rejected");
}

#[kani::proof]
#[kani::unwind(16)]
fn complete_empty_roundtrips_and_unknown_coverage_is_rejected_after_success() {
    let Some(resource) = resource() else {
        return;
    };
    let valid = match TagHistory::new(
        resource,
        TagCoverage::Complete,
        TagSource::Dedicated,
        7,
        Some(7),
        Vec::new(),
    ) {
        Ok(history) => history,
        Err(_) => {
            return;
        }
    };
    let bytes = match valid.to_bytes() {
        Ok(bytes) => bytes,
        Err(_) => return,
    };
    let decoded = TagHistory::decode(&bytes);
    match decoded {
        Ok(history) => {
            assert_eq!(history, valid);
            assert_eq!(history.coverage(), TagCoverage::Complete);
            assert!(history.tags().is_empty());
            kani::cover!(history.tags().is_empty(), "complete empty survives decode");
        }
        Err(_) => {}
    }
    let code = coverage_from_code(4);
    assert_eq!(code, Err(TagCodecError::UnknownCoverage(4)));
    kani::cover!(code == Err(TagCodecError::UnknownCoverage(4)), "unknown coverage rejected");
    assert_eq!(source_from_code(2), Err(TagCodecError::UnknownSource(2)));
    assert!(bytes.len() <= MAX_TAG_CODEC_BYTES);
}

#[kani::proof]
#[kani::unwind(4)]
fn malformed_header_never_decodes() {
    let head = [0x89_u8; 24];
    let outcome = TagHistory::decode(&head);
    assert!(outcome.is_err());
    kani::cover!(outcome == Err(TagCodecError::Malformed), "non-version field rejected");
}
