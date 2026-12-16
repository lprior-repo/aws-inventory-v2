use super::decision::{
    absent_never_zero, amount_basis_code, estimate_is_absent, estimate_is_known_zero,
    observation_key_eq, AmountBasis, BASIS_ABSENT, BASIS_GROSS, BASIS_KNOWN_ZERO,
};
use super::{frame_into, stable_digest, Field};

#[kani::proof]
#[kani::unwind(4)]
fn distinct_periods_never_collapse() {
    let digest: [u8; 32] = kani::any();
    let period: u64 = kani::any();
    let same = observation_key_eq(digest, period, digest, period);
    assert!(same);
    let adjacent = observation_key_eq(digest, period, digest, period.wrapping_add(1));
    assert!(!adjacent);
    let max_boundary = observation_key_eq(digest, u64::MAX, digest, u64::MAX - 1);
    assert!(!max_boundary);
    let zero_boundary = observation_key_eq(digest, 0, digest, 1);
    assert!(!zero_boundary);
    let flipped: [u8; 32] = digest.map(|byte| byte ^ 1);
    let digest_diff = observation_key_eq(digest, period, flipped, period);
    assert!(!digest_diff);
    kani::cover!(same, "identical observation key deduplicates");
    kani::cover!(!adjacent, "adjacent periods stay separate");
    kani::cover!(period == u64::MAX, "max period boundary");
    kani::cover!(period == 0, "zero period boundary");
    kani::cover!(digest[0] == 0xFF && digest[31] == 0xFF, "all-ones digest boundary");
}

#[kani::proof]
fn absent_estimate_never_presents_as_zero() {
    let absent_code = amount_basis_code(AmountBasis::Absent);
    let zero_code = amount_basis_code(AmountBasis::KnownZero);
    assert!(absent_never_zero(absent_code));
    assert!(absent_never_zero(zero_code));
    assert_ne!(absent_code, zero_code);
    assert!(!absent_never_zero(amount_basis_code(AmountBasis::Gross { usd_micros: 0 })));
    assert!(estimate_is_absent(AmountBasis::Absent));
    assert!(!estimate_is_known_zero(AmountBasis::Absent));
    assert!(estimate_is_known_zero(AmountBasis::KnownZero));
    assert!(!estimate_is_absent(AmountBasis::KnownZero));
    let code: u8 = kani::any();
    assert_eq!(
        absent_never_zero(code),
        code == BASIS_ABSENT || code == BASIS_KNOWN_ZERO
    );
    kani::cover!(code == BASIS_ABSENT, "absent code domain hit");
    kani::cover!(code == BASIS_KNOWN_ZERO, "known-zero code domain hit");
    kani::cover!(code == BASIS_GROSS, "gross code domain hit");
    kani::cover!(absent_code == BASIS_ABSENT, "absent basis maps to absent code");
}

#[kani::proof]
#[kani::unwind(18)]
fn length_delimited_framing_has_no_boundary_confusion() {
    let len_a: u8 = kani::any();
    let len_b: u8 = kani::any();
    kani::assume(len_a <= 16);
    kani::assume(len_b <= 16);
    let field_a: [u8; 16] = kani::any();
    let field_b: [u8; 16] = kani::any();
    let mut stream_a = [0u8; 24];
    let mut stream_b = [0u8; 24];
    let written_a = frame_into(&mut stream_a, &field_a[..len_a as usize], Field::SubjectKey).unwrap();
    let written_b = frame_into(&mut stream_b, &field_b[..len_b as usize], Field::SubjectKey).unwrap();
    assert_eq!(written_a, 8 + len_a as usize);
    assert_eq!(written_b, 8 + len_b as usize);
    if stream_a[..8] == stream_b[..8] {
        assert_eq!(len_a, len_b);
    }
    if len_a != len_b {
        assert_ne!(stream_a[..8], stream_b[..8]);
    }
    if written_a == written_b && stream_a[..written_a] == stream_b[..written_b] {
        assert_eq!(len_a, len_b);
    }
    let digest_ab_c = stable_digest(b"ab", b"c", b"subj", b"src").unwrap();
    let digest_a_bc = stable_digest(b"a", b"bc", b"subj", b"src").unwrap();
    assert_ne!(digest_ab_c, digest_a_bc);
    kani::cover!(
        len_a == len_b && stream_a[..written_a] == stream_b[..written_b],
        "identical framed streams dedup"
    );
    kani::cover!(len_a != len_b, "distinct length prefixes separate frames");
    kani::cover!(len_a == 0, "empty field boundary");
    kani::cover!(len_a == 16, "max field boundary");
    kani::cover!(digest_ab_c[0] != digest_a_bc[0], "digest byte divergence");
}