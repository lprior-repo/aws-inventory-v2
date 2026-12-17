use super::{ProvenanceError, SourceKind, parse_source_provenance};

fn symbolic_ascii<const N: usize>() -> ([u8; N], usize) {
    let len: usize = kani::any();
    kani::assume(len <= N);
    let mut buf: [u8; N] = kani::any();
    for byte in &mut buf {
        *byte &= 0x7f;
    }
    (buf, len)
}

const fn as_text(bytes: &[u8]) -> &str {
    match core::str::from_utf8(bytes) {
        Ok(text) => text,
        Err(_) => {
            assert!(false, "bounded alphabet is ASCII");
            ""
        }
    }
}

fn encode_scalar_pair(tail: &mut [u8], first: char, last: char) -> usize {
    let first_len = first.encode_utf8(tail).len();
    first_len + last.encode_utf8(&mut tail[first_len..]).len()
}

fn spec_label(label: &[u8]) -> bool {
    !label.is_empty()
        && label.len() <= 63
        && label.first() != Some(&b'-')
        && label.last() != Some(&b'-')
        && label
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || *b == b'-')
}

fn spec_host(host: &[u8]) -> bool {
    !host.is_empty() && host.len() <= 253 && host.split(|b| *b == b'.').all(spec_label)
}

fn spec_port(port: &[u8]) -> bool {
    !port.is_empty()
        && port.len() <= 5
        && port.iter().all(u8::is_ascii_digit)
        && port.first() != Some(&b'0')
        && port
            .iter()
            .fold(0u32, |acc, b| acc * 10 + u32::from(*b - b'0'))
            <= 65535
}

fn spec_authority(authority: &[u8]) -> bool {
    match authority.iter().position(|b| *b == b':') {
        None => spec_host(authority),
        Some(index) => {
            let host = authority.get(..index).unwrap_or(&[]);
            let port = authority.get(index + 1..).unwrap_or(&[]);
            spec_host(host) && spec_port(port)
        }
    }
}

fn spec_location_ascii_byte_admitted(byte: u8) -> bool {
    byte.is_ascii_alphanumeric()
        || matches!(
            byte,
            b'-' | b'.'
                | b'_'
                | b'~'
                | b'!'
                | b'$'
                | b'&'
                | b'\''
                | b'('
                | b')'
                | b'*'
                | b'+'
                | b','
                | b';'
                | b'='
                | b':'
                | b'@'
                | b'/'
        )
}

fn spec_location(location: &[u8]) -> bool {
    !location.is_empty()
        && location
            .split(|b| *b == b'/')
            .all(|segment| !segment.is_empty() && segment != b"." && segment != b"..")
        && core::str::from_utf8(location).is_ok_and(|text| {
            text.chars().all(|character| {
                if character.is_ascii() {
                    u8::try_from(character).is_ok_and(spec_location_ascii_byte_admitted)
                } else {
                    spec_iri_ucschar(character)
                        && !character.is_whitespace()
                        && !character.is_control()
                }
            })
        })
}

fn spec_repository_location_char(c: char) -> bool {
    if c.is_ascii() {
        u8::try_from(c).is_ok_and(spec_location_ascii_byte_admitted)
    } else {
        spec_iri_ucschar(c)
    }
}

#[kani::proof]
#[kani::unwind(2)]
fn repository_location_character_class_matches_iri_ranges_before_whitespace_filtering() {
    let character: char = kani::any();
    assert_eq!(
        super::is_repository_location_char(character),
        spec_repository_location_char(character)
    );
    kani::cover!(character == 'é' && spec_repository_location_char(character));
    kani::cover!(character == '\u{00a0}' && spec_repository_location_char(character));
    kani::cover!(character == '\u{e000}' && !spec_repository_location_char(character));
    kani::cover!(character == '\u{85}' && !spec_repository_location_char(character));
}
fn spec_identity_unsafe(b: u8) -> bool {
    b == b' ' || b < 0x20 || b == 0x7f || matches!(b, b'\\' | b'%')
}
fn spec_iri_ucschar(c: char) -> bool {
    matches!(
        u32::from(c),
        0x00a0..=0xd7ff
            | 0xf900..=0xfdcf
            | 0xfdf0..=0xffef
            | 0x10000..=0x1fffd
            | 0x20000..=0x2fffd
            | 0x30000..=0x3fffd
            | 0x40000..=0x4fffd
            | 0x50000..=0x5fffd
            | 0x60000..=0x6fffd
            | 0x70000..=0x7fffd
            | 0x80000..=0x8fffd
            | 0x90000..=0x9fffd
            | 0xa0000..=0xafffd
            | 0xb0000..=0xbfffd
            | 0xc0000..=0xcfffd
            | 0xd0000..=0xdfffd
            | 0xe1000..=0xefffd
    )
}

fn spec_parser_outcome(
    repository: &[u8],
    revision: &[u8],
    path: &[u8],
) -> Result<(), ProvenanceError> {
    if repository.is_empty() {
        Err(ProvenanceError::IncompleteRepository)
    } else if !spec_repository(repository) {
        Err(ProvenanceError::InvalidRepository)
    } else if revision.is_empty() {
        Err(ProvenanceError::IncompleteRevision)
    } else if !spec_revision(revision) {
        Err(ProvenanceError::InvalidRevision)
    } else if !spec_path(path) {
        Err(ProvenanceError::InvalidArtifactPath)
    } else {
        Ok(())
    }
}

#[kani::proof]
#[kani::unwind(128)]
fn public_parser_matches_two_way_ascii_grammar_through_64_bytes() {
    let (repository, repository_len) = symbolic_ascii::<64>();
    let (revision, revision_len) = symbolic_ascii::<64>();
    let (path, path_len) = symbolic_ascii::<64>();
    let repository = &repository[..repository_len];
    let revision = &revision[..revision_len];
    let path = &path[..path_len];
    let expected = spec_parser_outcome(repository, revision, path);
    let parsed = parse_source_provenance(
        as_text(repository),
        as_text(revision),
        as_text(path),
        SourceKind::Terraform,
    );
    assert_eq!(
        parsed.as_ref().map(|_| ()).map_err(|error| *error),
        expected
    );
    kani::cover!(
        expected.is_ok(),
        "all three lexical gates admit valid metadata"
    );
    kani::cover!(expected == Err(ProvenanceError::IncompleteRepository));
    kani::cover!(expected == Err(ProvenanceError::InvalidRepository));
    kani::cover!(expected == Err(ProvenanceError::IncompleteRevision));
    kani::cover!(expected == Err(ProvenanceError::InvalidRevision));
    kani::cover!(expected == Err(ProvenanceError::InvalidArtifactPath));
    if let Ok(source) = parsed {
        assert_eq!(source.key().repository.as_bytes(), repository);
        assert_eq!(source.key().revision.as_bytes(), revision);
        assert_eq!(source.key().path.as_bytes(), path);
        assert_eq!(source.kind(), SourceKind::Terraform);
    }
}

fn spec_repository(text: &[u8]) -> bool {
    if text.len() > super::MAX_REPOSITORY_BYTES {
        return false;
    }
    let rest = text
        .strip_prefix(&b"https://"[..])
        .or_else(|| text.strip_prefix(&b"ssh://"[..]));
    let Some(rest) = rest else {
        return false;
    };
    let (authority, location) = match rest.iter().position(|b| *b == b'/') {
        Some(index) => (
            rest.get(..index).unwrap_or(&[]),
            rest.get(index + 1..).unwrap_or(&[]),
        ),
        None => (rest, &[][..]),
    };
    spec_authority(authority)
        && spec_location(location)
        && !text
            .iter()
            .any(|b| matches!(b, b'?' | b'#') || spec_identity_unsafe(*b))
}

#[kani::proof]
fn production_byte_limit_predicate_covers_the_configured_boundary() {
    let length: usize = kani::any();
    let admitted = super::decision::byte_length_admitted(length, super::MAX_REPOSITORY_BYTES);
    assert_eq!(admitted, length <= super::MAX_REPOSITORY_BYTES);
    kani::cover!(length == 0);
    kani::cover!(length == super::MAX_REPOSITORY_BYTES);
    kani::cover!(length == super::MAX_REPOSITORY_BYTES + 1);
    assert!(!super::decision::byte_length_admitted(
        super::MAX_REPOSITORY_BYTES + 1,
        super::MAX_REPOSITORY_BYTES
    ));
    assert!(super::decision::byte_length_admitted(
        super::MAX_ARTIFACT_PATH_BYTES,
        super::MAX_ARTIFACT_PATH_BYTES
    ));
    assert!(!super::decision::byte_length_admitted(
        super::MAX_ARTIFACT_PATH_BYTES + 1,
        super::MAX_ARTIFACT_PATH_BYTES
    ));
}

#[kani::proof]
#[kani::unwind(80)]
fn public_parser_matches_unicode_repository_location_grammar() {
    let first: char = kani::any();
    let last: char = kani::any();
    let mut bytes = *b"https://h.invalid/org/........";
    let prefix_len = b"https://h.invalid/org/".len();
    let pair_len = encode_scalar_pair(&mut bytes[prefix_len..], first, last);
    let repository = as_text(&bytes[..prefix_len + pair_len]);
    let revision = "0123456789abcdef0123456789abcdef01234567";
    let path = "infra/main.tf";
    let expected = spec_parser_outcome(repository.as_bytes(), revision.as_bytes(), path.as_bytes());
    let parsed = parse_source_provenance(repository, revision, path, SourceKind::Terraform);
    assert_eq!(
        parsed.as_ref().map(|_| ()).map_err(|error| *error),
        expected
    );
    let rejected = parsed == Err(ProvenanceError::InvalidRepository);
    kani::cover!(first == 'é' && last == '\u{1f980}' && parsed.is_ok());
    kani::cover!(first == '\u{00a0}' && last == 'é' && rejected);
    kani::cover!(first == 'é' && last == '\u{fdd0}' && rejected);
    kani::cover!(first == '\u{e000}' && last == 'é' && rejected);
    kani::cover!(first == 'é' && last == '\u{85}' && rejected);
    kani::cover!(first == '.' && last == '.' && rejected);
    if let Ok(source) = parsed {
        assert_eq!(source.key().repository, repository);
        assert_eq!(source.key().revision, revision);
        assert_eq!(source.key().path, path);
        assert_eq!(source.kind(), SourceKind::Terraform);
    }
}

#[kani::proof]
#[kani::unwind(2)]
fn repository_location_ascii_grammar_matches_the_production_gate() {
    let byte: u8 = kani::any();
    let admitted = super::decision::repository_location_ascii_byte_admitted(byte);
    assert_eq!(admitted, spec_location_ascii_byte_admitted(byte));
    kani::cover!(!admitted, "unsupported ASCII punctuation is rejected");
    kani::cover!(admitted, "URI path characters are admitted");
}

#[kani::proof]
#[kani::unwind(128)]
fn public_parser_matches_repository_grammar_and_recovers_after_rejection() {
    let good_revision = "0123456789abcdef0123456789abcdef01234567";
    let valid = parse_source_provenance(
        "https://h.invalid/org/repo",
        good_revision,
        "infra/main.tf",
        SourceKind::Terraform,
    );
    let Ok(source) = valid else {
        assert!(false);
        return;
    };
    assert_eq!(source.key().repository, "https://h.invalid/org/repo");
    assert_eq!(source.key().revision, good_revision);
    assert_eq!(source.key().path, "infra/main.tf");

    let byte: u8 = kani::any();
    let byte = byte & 0x7f;
    let prefix = b"https://h.invalid/org/";
    let suffix = b"repo";
    let mut raw = [0u8; 32];
    raw[..prefix.len()].copy_from_slice(prefix);
    raw[prefix.len()] = byte;
    raw[prefix.len() + 1..prefix.len() + 1 + suffix.len()].copy_from_slice(suffix);
    let repository = as_text(&raw[..prefix.len() + 1 + suffix.len()]);
    let expected = spec_repository(repository.as_bytes());
    let parsed = parse_source_provenance(
        repository,
        good_revision,
        "infra/main.tf",
        SourceKind::Terraform,
    );
    assert_eq!(parsed.is_ok(), expected);
    match parsed {
        Ok(parsed) => {
            assert_eq!(parsed.key().repository, repository);
            assert_eq!(parsed.key().revision, good_revision);
            assert_eq!(parsed.key().path, "infra/main.tf");
            assert_eq!(parsed.kind(), SourceKind::Terraform);
        }
        Err(error) => assert_eq!(error, ProvenanceError::InvalidRepository),
    }
    kani::cover!(expected, "accepted location byte reaches the public parser");
    kani::cover!(
        !expected,
        "rejected location byte reaches the public parser"
    );
    kani::cover!(
        byte == b'|' && !expected,
        "unsupported punctuation rejected"
    );

    let recovered = parse_source_provenance(
        "https://h.invalid/org/repo",
        good_revision,
        "infra/main.tf",
        SourceKind::Terraform,
    );
    let Ok(recovered) = recovered else {
        assert!(false);
        return;
    };
    assert_eq!(recovered.key(), source.key());
    assert_eq!(recovered.kind(), source.kind());
}

fn spec_path(path: &[u8]) -> bool {
    core::str::from_utf8(path).is_ok_and(|text| {
        !text.is_empty()
            && text.len() <= super::MAX_ARTIFACT_PATH_BYTES
            && text
                .split('/')
                .all(|segment| !segment.is_empty() && segment != "." && segment != "..")
            && text
                .chars()
                .all(|character| !character.is_control() && !matches!(character, '\\' | '%'))
    })
}

#[kani::proof]
#[kani::unwind(80)]
fn public_parser_matches_unicode_relative_path_grammar() {
    let first: char = kani::any();
    let last: char = kani::any();
    let mut bytes = *b"infra/........";
    let prefix_len = b"infra/".len();
    let pair_len = encode_scalar_pair(&mut bytes[prefix_len..], first, last);
    let path = as_text(&bytes[..prefix_len + pair_len]);
    let repository = "https://h.invalid/org/repo";
    let revision = "0123456789abcdef0123456789abcdef01234567";
    let expected = spec_path(path.as_bytes());
    let parsed = parse_source_provenance(repository, revision, path, SourceKind::Terraform);
    assert_eq!(parsed.is_ok(), expected);
    if let Ok(source) = parsed {
        assert_eq!(source.key().repository, repository);
        assert_eq!(source.key().revision, revision);
        assert_eq!(source.key().path, path);
        assert_eq!(source.kind(), SourceKind::Terraform);
    } else {
        assert_eq!(parsed, Err(ProvenanceError::InvalidArtifactPath));
    }
    let rejected = parsed == Err(ProvenanceError::InvalidArtifactPath);
    kani::cover!(first == 'é' && last == '\u{1f980}' && parsed.is_ok());
    kani::cover!(first == '\u{85}' && last == 'é' && rejected);
    kani::cover!(first == 'é' && last == '\\' && rejected);
    kani::cover!(first == '%' && last == 'é' && rejected);
    kani::cover!(first == '.' && last == '.' && rejected);
}

fn spec_revision(revision: &[u8]) -> bool {
    (revision.len() == 40 || revision.len() == 64)
        && revision.iter().any(|byte| *byte != b'0')
        && revision
            .iter()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(b))
}

fn spec_revision_outcome(revision: &[u8]) -> Result<(), ProvenanceError> {
    if revision.is_empty() {
        Err(ProvenanceError::IncompleteRevision)
    } else if spec_revision(revision) {
        Ok(())
    } else {
        Err(ProvenanceError::InvalidRevision)
    }
}

#[kani::proof]
#[kani::unwind(80)]
fn public_parser_matches_bounded_revision_grammar() {
    let (buf, len) = symbolic_ascii::<64>();
    let revision = &buf[..len];
    let revision = as_text(revision);
    let repository = "https://h.invalid/org/repo";
    let path = "infra/main.tf";
    let parsed = parse_source_provenance(repository, revision, path, SourceKind::Terraform);
    let expected = spec_revision_outcome(revision.as_bytes());
    assert_eq!(
        parsed.as_ref().map(|_| ()).map_err(|error| *error),
        expected
    );
    kani::cover!(
        revision.len() == 40 && parsed.is_ok(),
        "40-byte id accepted by public parser"
    );
    kani::cover!(
        revision.len() == 64 && parsed.is_ok(),
        "64-byte id accepted by public parser"
    );
    kani::cover!(
        parsed == Err(ProvenanceError::IncompleteRevision),
        "empty revision rejected"
    );
    if let Ok(source) = parsed {
        assert_eq!(source.key().repository, repository);
        assert_eq!(source.key().revision, revision);
        assert_eq!(source.key().path, path);
        assert_eq!(source.kind(), SourceKind::Terraform);
    }
}

#[kani::proof]
#[kani::unwind(72)]
fn public_parser_checks_full_revision_length_boundaries() {
    const REVISION_41: &str = concat!("aaaaaaaaaa", "aaaaaaaaaa", "aaaaaaaaaa", "aaaaaaaaaaa");
    const REVISION_65: &str = concat!(
        "bbbbbbbbbbbbbbbb",
        "bbbbbbbbbbbbbbbb",
        "bbbbbbbbbbbbbbbb",
        "bbbbbbbbbbbbbbbbb",
    );
    let cases = [
        (const { REVISION_41.split_at(39).0 }, false),
        (const { REVISION_41.split_at(40).0 }, true),
        (REVISION_41, false),
        (const { REVISION_65.split_at(63).0 }, false),
        (const { REVISION_65.split_at(64).0 }, true),
        (REVISION_65, false),
    ];
    for (revision, expected_valid) in cases {
        let parsed = parse_source_provenance(
            "https://h.invalid/org/repo",
            revision,
            "infra/main.tf",
            SourceKind::Terraform,
        );
        if expected_valid {
            let Ok(source) = parsed else {
                assert!(false);
                return;
            };
            assert_eq!(source.key().repository, "https://h.invalid/org/repo");
            assert_eq!(source.key().revision, revision);
            assert_eq!(source.key().path, "infra/main.tf");
            assert_eq!(source.kind(), SourceKind::Terraform);
            kani::cover!(revision.len() == 40);
            kani::cover!(revision.len() == 64);
        } else {
            assert_eq!(parsed, Err(ProvenanceError::InvalidRevision));
        }
    }
}

#[kani::proof]
#[kani::unwind(16)]
fn authority_accepts_exactly_host_and_optional_port() {
    let (buf, len) = symbolic_ascii::<8>();
    let bytes = &buf[..len];
    let got = super::authority_ok(as_text(bytes));
    assert_eq!(got, spec_authority(bytes));
    kani::cover!(got && bytes == b"h:1", "host:port accepted");
    kani::cover!(
        !got && bytes.contains(&b'#'),
        "authority with hash rejected"
    );
    kani::cover!(
        !got && bytes.iter().any(|b| *b < 0x20),
        "authority with control byte rejected"
    );
    kani::cover!(
        !got && bytes.iter().filter(|b| **b == b':').count() > 1,
        "authority with multiple colons rejected"
    );
}

#[kani::proof]
#[kani::unwind(12)]
fn port_accepts_exactly_nonzero_unpadded_u16() {
    let (buf, len) = symbolic_ascii::<7>();
    let bytes = &buf[..len];
    assert_eq!(super::port_ok(as_text(bytes)), spec_port(bytes));
    kani::cover!(spec_port(bytes) && len == 5, "five-digit port accepted");
    kani::cover!(!spec_port(bytes) && len == 6, "six-digit port rejected");
    kani::cover!(
        !spec_port(bytes) && len == 5,
        "five-digit overflow or zero-padded port rejected"
    );
}

#[kani::proof]
#[kani::unwind(48)]
fn public_parser_matches_bounded_ascii_repository_grammar() {
    let scheme: usize = kani::any();
    kani::assume(scheme < 4);
    let prefixes: [&[u8]; 4] = [b"https://", b"ssh://", b"http://", b"git@"];
    let prefix = prefixes[scheme];
    let (tail, tail_len) = symbolic_ascii::<24>();
    let mut buf = [0u8; 32];
    buf[..prefix.len()].copy_from_slice(prefix);
    buf[prefix.len()..prefix.len() + tail_len].copy_from_slice(&tail[..tail_len]);
    let bytes = &buf[..prefix.len() + tail_len];
    let repository = as_text(bytes);
    let expected = spec_repository(bytes);
    let revision = "0123456789abcdef0123456789abcdef01234567";
    let parsed =
        parse_source_provenance(repository, revision, "infra/main.tf", SourceKind::Terraform);
    assert_eq!(parsed.is_ok(), expected);
    match parsed {
        Ok(parsed) => {
            assert_eq!(parsed.key().repository, repository);
            assert_eq!(parsed.key().revision, revision);
            assert_eq!(parsed.key().path, "infra/main.tf");
            assert_eq!(parsed.kind(), SourceKind::Terraform);
        }
        Err(error) => assert_eq!(error, ProvenanceError::InvalidRepository),
    }
    kani::cover!(expected && scheme == 0, "https repository accepted");
    kani::cover!(expected && scheme == 1, "ssh repository accepted");
    let authority_has_userinfo = scheme < 2
        && tail[..tail_len].contains(&b'@')
        && tail[..tail_len]
            .iter()
            .position(|byte| *byte == b'@')
            .zip(tail[..tail_len].iter().position(|byte| *byte == b'/'))
            .is_some_and(|(at, slash)| at < slash);
    kani::cover!(
        !expected && authority_has_userinfo,
        "supported-scheme authority userinfo rejected"
    );
    kani::cover!(
        !expected && bytes.contains(&b'?'),
        "query-bearing repository rejected"
    );
    kani::cover!(
        !expected && bytes.contains(&b'#'),
        "fragment-bearing repository rejected"
    );
    kani::cover!(
        !expected && bytes.iter().any(|b| *b < 0x20 || *b == 0x7f),
        "control-byte repository rejected"
    );
}

#[kani::proof]
#[kani::unwind(80)]
fn public_parser_matches_bounded_path_grammar() {
    let (buf, len) = symbolic_ascii::<10>();
    let path = &buf[..len];
    let path = as_text(path);
    let repository = "https://h.invalid/org/repo";
    let revision = "0123456789abcdef0123456789abcdef01234567";
    let parsed = parse_source_provenance(repository, revision, path, SourceKind::Terraform);
    let expected = spec_path(path.as_bytes());
    assert_eq!(parsed.is_ok(), expected);
    kani::cover!(expected, "bounded clean path accepted by public parser");
    kani::cover!(!expected, "bounded invalid path rejected by public parser");
    if let Ok(source) = parsed {
        assert_eq!(source.key().repository, repository);
        assert_eq!(source.key().revision, revision);
        assert_eq!(source.key().path, path);
        assert_eq!(source.kind(), SourceKind::Terraform);
    } else {
        assert_eq!(parsed, Err(ProvenanceError::InvalidArtifactPath));
    }
}

fn path_case<const N: usize>() {
    let mut raw: [u8; N] = kani::any();
    for byte in &mut raw {
        *byte &= 0x7f;
    }
    let bytes = raw.as_slice();
    let got = super::validate_path(bytes).is_ok();
    assert_eq!(got, spec_path(bytes));
    kani::cover!(got, "clean path accepted");
    kani::cover!(
        !got && bytes.contains(&b'%'),
        "percent-encoded path rejected"
    );
    kani::cover!(!got && bytes.contains(&b'\\'), "backslash path rejected");
    kani::cover!(
        !got && bytes.iter().any(|b| *b < 0x20 || *b == 0x7f),
        "control-byte path rejected"
    );
}

#[kani::proof]
fn empty_path_is_invalid() {
    assert_eq!(
        super::validate_path(b""),
        Err(ProvenanceError::InvalidArtifactPath)
    );
}

macro_rules! path_cases {
    ($($harness:ident: $len:literal),*) => {
        $(
            #[kani::proof]
            #[kani::unwind(16)]
            fn $harness() { path_case::<$len>(); }
        )*
    };
}

path_cases!(path_width_1:1, path_width_2:2, path_width_3:3, path_width_4:4, path_width_5:5,
    path_width_6:6, path_width_7:7, path_width_8:8, path_width_9:9, path_width_10:10);

#[kani::proof]
#[kani::unwind(65)]
fn label_full_width_63_bytes_matches_spec() {
    let label: [u8; 63] = kani::any();
    let got = super::host_ok(&label) && !label.contains(&b'.');
    assert_eq!(got, spec_label(&label));
    kani::cover!(got, "full-width 63-byte label accepted");
    kani::cover!(!got, "full-width 63-byte label with bad byte rejected");
}

#[kani::proof]
#[kani::unwind(66)]
fn label_length_gate_over_0_to_64_bytes_matches_spec() {
    let buf: [u8; 64] = kani::any();
    let len: usize = kani::any();
    kani::assume(len <= 64);
    let label = &buf[..len];
    let got = super::host_ok(label) && !label.contains(&b'.');
    assert_eq!(got, spec_label(label));
    kani::cover!(got && len == 63, "63-byte label accepted");
    kani::cover!(!got && len == 64, "64-byte label rejected");
}

#[kani::proof]
fn arbitrary_host_prefix_preserves_label_grammar() {
    let remaining: u8 = kani::any();
    let previous: u8 = kani::any();
    let byte: u8 = kani::any();
    kani::assume(remaining <= 63);
    kani::assume(if remaining == 63 {
        previous == b'.'
    } else {
        previous.is_ascii_alphanumeric() || (previous == b'-' && remaining < 62)
    });
    let state = (63 - remaining, previous == b'-');
    assert_eq!(
        super::decision::label_complete(state.0, state.1),
        previous.is_ascii_alphanumeric()
    );
    let next = super::advance_label(state, byte);
    let legal = match byte {
        b'.' => previous.is_ascii_alphanumeric(),
        b'-' => previous != b'.' && remaining != 0,
        _ => byte.is_ascii_alphanumeric() && remaining != 0,
    };
    assert_eq!(next.is_some(), legal);
    if let Some((width, dash)) = next {
        let budget = if byte == b'.' { 63 } else { remaining - 1 };
        assert_eq!(width, 63 - budget);
        assert_eq!(dash, byte == b'-');
        assert_eq!(
            super::decision::label_complete(width, dash),
            byte.is_ascii_alphanumeric()
        );
    }
    kani::cover!(remaining == 0 && byte == b'.' && legal);
    kani::cover!(remaining == 0 && byte == b'a' && !legal);
    kani::cover!(remaining == 63 && byte == b'-' && !legal);
    kani::cover!(previous == b'-' && byte == b'.' && !legal);
    kani::cover!(remaining == 1 && byte == b'-' && legal);
}

#[kani::proof]
#[kani::unwind(256)]
fn host_length_gate_near_253_matches_spec() {
    let len: usize = kani::any();
    assert_eq!(
        super::decision::host_length_admitted(len),
        len > 0 && len <= 253
    );
    let mut host = [b'a'; 254];
    let four_labels: bool = kani::any();
    if four_labels {
        host[63] = b'.';
        host[127] = b'.';
        host[191] = b'.';
    } else {
        host[50] = b'.';
        host[101] = b'.';
        host[152] = b'.';
        host[203] = b'.';
    }
    let first: u8 = kani::any();
    let last: u8 = kani::any();
    host[0] = first;
    host[252] = last;
    let expected = first.is_ascii_alphanumeric() && last.is_ascii_alphanumeric();
    let admitted = super::host_ok(&host[..253]);
    assert_eq!(admitted, expected);
    let oversized_admitted = super::host_ok(&host);
    assert!(!oversized_admitted);
    kani::cover!(four_labels && admitted, "253-byte four-label host accepted");
    kani::cover!(
        !four_labels && admitted,
        "253-byte five-label host accepted"
    );
    kani::cover!(
        expected && !oversized_admitted,
        "otherwise valid 254-byte host rejected"
    );
    kani::cover!(first == b'A' && last == b'-' && !admitted);
}

#[kani::proof]
#[kani::unwind(44)]
fn revision_bytes_40_arbitrary_bytes_match_object_id_grammar() {
    let bytes: [u8; 40] = kani::any();
    let outcome = super::validate_revision_bytes(&bytes);
    assert_eq!(outcome, spec_revision_outcome(&bytes));
    kani::cover!(outcome.is_ok(), "40 lowercase-hex bytes accepted");
    kani::cover!(outcome.is_err(), "40 non-object-id bytes rejected");
}

#[kani::proof]
#[kani::unwind(66)]
fn revision_bytes_64_arbitrary_bytes_match_object_id_grammar() {
    let bytes: [u8; 64] = kani::any();
    let outcome = super::validate_revision_bytes(&bytes);
    assert_eq!(outcome, spec_revision_outcome(&bytes));
    kani::cover!(outcome.is_ok(), "64 lowercase-hex bytes accepted");
    kani::cover!(outcome.is_err(), "64 non-object-id bytes rejected");
}

#[kani::proof]
#[kani::unwind(66)]
fn revision_bytes_length_gate_over_0_to_65_matches_spec() {
    let buf: [u8; 65] = kani::any();
    let len: usize = kani::any();
    kani::assume(len <= 65);
    let bytes = &buf[..len];
    let outcome = super::validate_revision_bytes(bytes);
    assert_eq!(outcome, spec_revision_outcome(bytes));
    kani::cover!(len == 40 && outcome.is_ok(), "40-byte revision accepted");
    kani::cover!(len == 64 && outcome.is_ok(), "64-byte revision accepted");
    kani::cover!(len == 0, "empty revision incomplete");
}

#[kani::proof]
#[kani::unwind(4100)]
fn public_parser_rejects_oversized_repository_and_artifact_path() {
    const LIMIT: usize = 4096;
    static REPOSITORY_BYTES: [u8; LIMIT + 1] = {
        let mut bytes = [b'a'; LIMIT + 1];
        let prefix = b"https://h/";
        bytes.split_at_mut(prefix.len()).0.copy_from_slice(prefix);
        bytes
    };
    static REPOSITORY: &str = as_text(&REPOSITORY_BYTES);
    static PATH: &str = as_text(&[b'a'; LIMIT + 1]);

    let revision = "0123456789abcdef0123456789abcdef01234567";
    let kind = SourceKind::Terraform;
    let (at_limit_repository, _) = REPOSITORY.split_at(LIMIT);
    let (at_limit_path, _) = PATH.split_at(LIMIT);
    let at_limit = parse_source_provenance(at_limit_repository, revision, at_limit_path, kind);
    assert_eq!(
        at_limit.map(|source| source.key()),
        Ok(super::SourceKey {
            repository: at_limit_repository,
            revision,
            path: at_limit_path,
        })
    );
    kani::cover!(
        at_limit.is_ok(),
        "4096-byte repository and artifact path accepted"
    );

    let oversized_repository = parse_source_provenance(REPOSITORY, revision, "x", kind);
    assert_eq!(
        oversized_repository,
        Err(ProvenanceError::InvalidRepository)
    );
    kani::cover!(
        oversized_repository.is_err(),
        "4097-byte repository rejected"
    );

    let oversized_path = parse_source_provenance("https://h/r", revision, PATH, kind);
    assert_eq!(oversized_path, Err(ProvenanceError::InvalidArtifactPath));
    kani::cover!(oversized_path.is_err(), "4097-byte artifact path rejected");
}

#[kani::proof]
#[kani::unwind(64)]
fn revision_bytes_rejects_every_length_42_through_63() {
    let buf: [u8; 63] = kani::any();
    let len: usize = kani::any();
    kani::assume((42..=63).contains(&len));
    let outcome = super::validate_revision_bytes(&buf[..len]);
    assert_eq!(outcome, Err(ProvenanceError::InvalidRevision));
    kani::cover!(len == 42 && outcome.is_err(), "length 42 rejected by gate");
    kani::cover!(len == 63 && outcome.is_err(), "length 63 rejected by gate");
}

#[kani::proof]
fn revision_bytes_empty_is_incomplete() {
    assert_eq!(
        super::validate_revision_bytes(&[]),
        Err(ProvenanceError::IncompleteRevision)
    );
}

#[kani::proof]
#[kani::unwind(80)]
fn public_parser_rejects_repository_and_revision_without_reusing_prior_success() {
    let good_repository = "https://h.invalid/org/repo";
    let good_revision = "0123456789abcdef0123456789abcdef01234567";
    let valid = parse_source_provenance(
        good_repository,
        good_revision,
        "infra/main.tf",
        SourceKind::Terraform,
    );
    let Ok(valid) = valid else {
        assert!(false);
        return;
    };
    assert_eq!(
        valid.key(),
        super::SourceKey {
            repository: good_repository,
            revision: good_revision,
            path: "infra/main.tf",
        }
    );
    assert_eq!(valid.kind(), SourceKind::Terraform);

    let invalid_repository = parse_source_provenance(
        "https://h.invalid/org/repo|bad",
        good_revision,
        "infra/main.tf",
        SourceKind::Terraform,
    );
    assert_eq!(invalid_repository, Err(ProvenanceError::InvalidRepository));
    assert_eq!(
        super::validate_repository("https://user@h.invalid/org/repo"),
        Err(ProvenanceError::InvalidRepository)
    );

    let empty_repository =
        parse_source_provenance("", good_revision, "infra/main.tf", SourceKind::Terraform);
    assert_eq!(empty_repository, Err(ProvenanceError::IncompleteRepository));

    let invalid_revision = parse_source_provenance(
        good_repository,
        "refs/heads/main",
        "infra/main.tf",
        SourceKind::Terraform,
    );
    assert_eq!(invalid_revision, Err(ProvenanceError::InvalidRevision));

    let empty_revision =
        parse_source_provenance(good_repository, "", "infra/main.tf", SourceKind::Terraform);
    assert_eq!(empty_revision, Err(ProvenanceError::IncompleteRevision));

    let recovered = parse_source_provenance(
        good_repository,
        good_revision,
        "infra/main.tf",
        SourceKind::Terraform,
    );
    let Ok(recovered) = recovered else {
        assert!(false);
        return;
    };
    assert_eq!(recovered.key(), valid.key());
    assert_eq!(recovered.kind(), valid.kind());
}

#[kani::proof]
#[kani::unwind(2)]
fn unsafe_path_chars_are_exactly_controls_backslash_and_percent() {
    let c: char = kani::any();
    let expected = matches!(c, '\0'..='\u{1f}' | '\u{7f}'..='\u{9f}' | '\\' | '%');
    assert_eq!(super::is_unsafe_path_char(c), expected);
    kani::cover!(c == '\u{85}' && expected);
}

#[kani::proof]
#[kani::unwind(2)]
fn iri_ucschar_gate_matches_the_production_unicode_ranges() {
    let character: char = kani::any();
    assert_eq!(
        super::is_iri_ucschar(character),
        spec_iri_ucschar(character)
    );
    assert!(!super::is_iri_ucschar('\u{fdd0}'));
    assert!(!super::is_iri_ucschar('\u{fdef}'));
    assert!(!super::is_iri_ucschar('\u{fffe}'));
    assert!(!super::is_iri_ucschar('\u{ffff}'));
    assert!(!super::is_iri_ucschar('\u{1fffe}'));
    assert!(!super::is_iri_ucschar('\u{10ffff}'));
    kani::cover!(character == 'é' && spec_iri_ucschar(character));
    kani::cover!(character == '\u{fdd0}' && !spec_iri_ucschar(character));
    kani::cover!(character == '\u{fffe}' && !spec_iri_ucschar(character));
    kani::cover!(character == '\u{e000}' && !spec_iri_ucschar(character));
}
#[kani::proof]
#[kani::unwind(2)]
fn unsafe_identity_chars_add_unicode_whitespace_to_path_rules() {
    let c: char = kani::any();
    let expected = matches!(
        c,
        '\0'..=' ' | '\u{7f}'..='\u{a0}' | '\\' | '%' | '\u{1680}' | '\u{2000}'..='\u{200a}'
            | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}'
    );
    assert_eq!(super::is_unsafe_identity_char(c), expected);
    kani::cover!(c == '\u{3000}' && expected);
    kani::cover!(c == 'é' && !expected);
}

#[kani::proof]
#[kani::unwind(48)]
fn parsed_provenance_keeps_every_kind_and_revision_verbatim() {
    let kind_index: usize = kani::any();
    kani::assume(kind_index < 5);
    let kinds = [
        SourceKind::CloudFormation,
        SourceKind::Cdk,
        SourceKind::Terraform,
        SourceKind::OpenTofu,
        SourceKind::Pulumi,
    ];
    let kind = kinds[kind_index];
    let revision = "0123456789abcdef0123456789abcdef01234567";
    let provenance = parse_source_provenance("https://h.invalid/o/r", revision, "a/b.tf", kind);
    assert!(provenance.as_ref().is_ok_and(|p| {
        let key = p.key();
        p.kind() == kind
            && key.repository == "https://h.invalid/o/r"
            && key.revision == revision
            && key.path == "a/b.tf"
    }));
    kani::cover!(kind_index == 4, "last kind preserved");
}

#[path = "proofs/detached.rs"]
mod detached;
