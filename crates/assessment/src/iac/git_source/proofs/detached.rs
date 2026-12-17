use super::{ProvenanceError, SourceKind, parse_source_provenance};

fn symbolic_detached<const N: usize>() {
    let raw: [u8; N] = kani::any();
    let digits = raw.map(|byte| match byte & 15 {
        n @ 0..=9 => b'0' + n,
        n => b'a' + (n - 10),
    });
    let Some(ascii) = digits.as_ascii() else {
        assert!(false);
        return;
    };
    let result = parse_source_provenance("ssh://h/r", ascii.as_str(), "x", SourceKind::Terraform);
    if digits.iter().all(|byte| *byte == b'0') {
        assert_eq!(result, Err(ProvenanceError::InvalidRevision));
        kani::cover!(result.is_err());
    } else {
        let Ok(source) = result else {
            assert!(false);
            return;
        };
        assert_eq!(source.key().revision.as_bytes(), &digits);
        assert_eq!(source.key().repository, "ssh://h/r");
        assert_eq!(source.key().path, "x");
        kani::cover!(source.key().revision.as_bytes().first() == Some(&b'f'));
    }
}

#[kani::proof]
#[kani::unwind(48)]
fn detached_sha1_preserves_each_digit() {
    symbolic_detached::<40>();
}

#[kani::proof]
#[kani::unwind(72)]
fn detached_sha256_preserves_each_digit() {
    symbolic_detached::<64>();
}
