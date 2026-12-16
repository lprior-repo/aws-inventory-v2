use super::decision;
use inventory_core::inventory::TagCoverage;

#[kani::proof]
#[kani::unwind(8)]
fn field_version_and_tag_header_kernels_are_exact() {
    let fields: u64 = kani::any();
    kani::cover!(
        decision::field_count_valid(fields) && fields == 10,
        "valid ten field header"
    );
    kani::cover!(
        !decision::field_count_valid(fields) && fields < 10,
        "short field header rejected"
    );
    kani::cover!(
        !decision::field_count_valid(fields) && fields > 10,
        "long field header rejected"
    );
    assert!(decision::field_count_valid(fields) == (fields == 10));

    let version: u8 = kani::any();
    kani::cover!(
        decision::version_valid(version) && version == 1,
        "valid version"
    );
    kani::cover!(
        !decision::version_valid(version) && version == 0,
        "zero version rejected"
    );
    kani::cover!(
        !decision::version_valid(version) && version == 2,
        "future version rejected"
    );
    assert!(decision::version_valid(version) == (version == 1));

    let tag_fields: u64 = kani::any();
    kani::cover!(
        decision::tag_field_count_valid(tag_fields) && tag_fields == 2,
        "valid tag pair shape"
    );
    kani::cover!(
        !decision::tag_field_count_valid(tag_fields),
        "invalid tag pair shape rejected"
    );
    assert!(decision::tag_field_count_valid(tag_fields) == (tag_fields == 2));
}

#[kani::proof]
#[kani::unwind(8)]
fn coverage_source_and_bound_kernels_reject_unknown_codes() {
    let code: u8 = kani::any();
    assert!(decision::coverage_code_valid(code) == (code <= 3));
    kani::cover!(code == 0, "complete coverage code");
    kani::cover!(code == 3, "unobserved coverage code");
    kani::cover!(
        !decision::coverage_code_valid(code) && code > 3,
        "unknown coverage rejected"
    );
    assert!(decision::source_code_valid(code) == (code <= 1));
    kani::cover!(
        !decision::source_code_valid(code) && code > 1,
        "unknown source rejected"
    );

    let raw_count: u64 = kani::any();
    assert!(decision::raw_tag_count_valid(raw_count) == (raw_count <= 100));
    kani::cover!(raw_count == 0, "empty tag collection accepted");
    kani::cover!(raw_count == 100, "tag collection boundary accepted");
    kani::cover!(
        !decision::raw_tag_count_valid(raw_count) && raw_count > 100,
        "tag collection overflow rejected"
    );

    let count: usize = kani::any();
    assert!(decision::tag_count_valid(count) == (count <= 100));
}

#[kani::proof]
#[kani::unwind(8)]
fn tag_key_and_value_shape_kernels_cover_boundaries() {
    let empty: bool = kani::any();
    let chars: usize = kani::any();
    let control: bool = kani::any();
    let key_valid = decision::tag_key_shape_valid(empty, chars, control);
    assert!(key_valid == (!empty && chars <= 128 && !control));
    kani::cover!(key_valid && chars == 1, "smallest valid key");
    kani::cover!(
        key_valid && chars == 128 && !empty && !control,
        "maximum key accepted"
    );
    kani::cover!(!key_valid && empty, "empty key rejected");
    kani::cover!(
        !key_valid && !empty && chars == 129,
        "overlong key rejected"
    );
    kani::cover!(!key_valid && !empty && control, "control key rejected");

    let value_chars: usize = kani::any();
    let nul: bool = kani::any();
    let value_valid = decision::tag_value_shape_valid(value_chars, nul);
    assert!(value_valid == (value_chars <= 256 && !nul));
    kani::cover!(value_valid && value_chars == 0, "empty value accepted");
    kani::cover!(
        value_valid && value_chars == 256 && !nul,
        "maximum value accepted"
    );
    kani::cover!(
        !value_valid && value_chars == 257 && !nul,
        "overlong value rejected"
    );
    kani::cover!(
        !value_valid && value_chars <= 256 && nul,
        "nul value rejected"
    );
}

#[kani::proof]
#[kani::unwind(8)]
fn timestamps_require_nonnegative_observed_and_complete_equality() {
    let complete: bool = kani::any();
    let has_last: bool = kani::any();
    let observed: i64 = kani::any();
    let last: i64 = kani::any();
    let valid = decision::timestamp_state_valid(complete, has_last, observed, last);
    assert!(
        valid
            == (observed >= 0
                && (!has_last || (last >= 0 && last <= observed))
                && (!complete || (has_last && last == observed)))
    );
    kani::cover!(
        valid && complete && observed == 0 && has_last && last == 0,
        "complete empty at zero"
    );
    kani::cover!(
        valid && !complete && observed == i64::MAX && has_last && last == i64::MAX,
        "max equal timestamps"
    );
    kani::cover!(
        valid && !complete && observed == 1 && has_last && last == 0,
        "adjacent stale last complete"
    );
    kani::cover!(!valid && observed == -1, "negative observed rejected");
    kani::cover!(
        !valid && observed == 1 && has_last && last == 2,
        "last complete after observed rejected"
    );
    kani::cover!(
        !valid && complete && !has_last,
        "complete without last complete rejected"
    );
    kani::cover!(
        !valid && complete && has_last && last < observed,
        "complete with stale last complete rejected"
    );

    let previous: i64 = kani::any();
    let current: i64 = kani::any();
    let transition = decision::failed_observation_valid(previous, current);
    assert!(transition == (current >= previous));
    kani::cover!(
        transition && current == previous,
        "same timestamp failure accepted"
    );
    kani::cover!(
        transition && current > previous,
        "newer timestamp failure accepted"
    );
    kani::cover!(
        !transition && current < previous,
        "regressed timestamp failure rejected"
    );
}

#[kani::proof]
#[kani::unwind(8)]
fn complete_coverage_is_distinct_from_unobserved() {
    let code: u8 = kani::any();
    let decoded = super::coverage_from_code(code);
    match decoded {
        Ok(coverage) => {
            assert!(code <= 3);
            assert_eq!(super::coverage_code(coverage), code);
            assert_eq!(coverage == TagCoverage::Complete, code == 0);
            assert_eq!(coverage == TagCoverage::Unobserved, code == 3);
        }
        Err(error) => {
            assert!(code > 3);
            assert_eq!(error, super::TagCodecError::UnknownCoverage(code));
        }
    }
    kani::cover!(decoded == Ok(TagCoverage::Complete), "complete code mapped");
    kani::cover!(
        decoded == Ok(TagCoverage::Unobserved),
        "unobserved code mapped"
    );
    kani::cover!(decoded.is_err(), "unknown code rejected by decoder");
}
