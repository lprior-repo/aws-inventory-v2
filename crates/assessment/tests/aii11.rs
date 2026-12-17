use inventory_assessment::iac::git_source::{
    ProvenanceError, SourceKey, SourceKind, parse_source_provenance,
};
use proptest::prelude::*;

const REPOSITORY: &str = "https://example.invalid/org/repo";
const REVISION: &str = "0123456789abcdef0123456789abcdef01234567";
const PATH: &str = "infra/main.tf";
const REPOSITORY_PREFIX: &str = "https://h/";

const REJECTED_SOURCE_CASES: [(&str, &str, &str, ProvenanceError); 12] = {
    use ProvenanceError::{
        IncompleteRepository, IncompleteRevision, InvalidArtifactPath, InvalidRepository,
        InvalidRevision,
    };

    const BAD_REPOSITORY: &str = "https://example.invalid/org/repo|bad";
    const BAD_REVISION: &str = "refs/heads/main";
    const BAD_PATH: &str = "infra/../secret";

    [
        (BAD_REPOSITORY, REVISION, PATH, InvalidRepository),
        ("", REVISION, PATH, IncompleteRepository),
        (REPOSITORY, BAD_REVISION, PATH, InvalidRevision),
        (REPOSITORY, "", PATH, IncompleteRevision),
        (REPOSITORY, REVISION, BAD_PATH, InvalidArtifactPath),
        (BAD_REPOSITORY, BAD_REVISION, PATH, InvalidRepository),
        (BAD_REPOSITORY, "", PATH, InvalidRepository),
        ("", BAD_REVISION, PATH, IncompleteRepository),
        (BAD_REPOSITORY, REVISION, BAD_PATH, InvalidRepository),
        (REPOSITORY, BAD_REVISION, BAD_PATH, InvalidRevision),
        (REPOSITORY, "", BAD_PATH, IncompleteRevision),
        (BAD_REPOSITORY, BAD_REVISION, BAD_PATH, InvalidRepository),
    ]
};

fn key<'a>(repository: &'a str, revision: &'a str, path: &'a str) -> SourceKey<'a> {
    SourceKey {
        repository,
        revision,
        path,
    }
}

#[test]
fn parsed_sources_link_exact_repository_revision_and_path_then_fail_closed()
-> Result<(), ProvenanceError> {
    use inventory_assessment::iac::source_association::{
        DeclarationAssociation, associate_declaration,
    };

    let declaration = "aws_instance.example";
    let expected = key(REPOSITORY, REVISION, PATH);
    let kind = SourceKind::Terraform;
    let parse_valid = || parse_source_provenance(REPOSITORY, REVISION, PATH, kind);

    let valid = parse_valid()?;
    let linked = associate_declaration(&declaration, expected, kind, Some(&valid));
    assert!(matches!(
        &linked,
        DeclarationAssociation::SourceLinked(linked)
            if linked.source() == expected
                && linked.kind() == kind
                && core::ptr::eq(linked.declaration(), &declaration)
    ));

    let replayed = parse_valid()?;
    assert_eq!(replayed, valid);
    assert_eq!(
        associate_declaration(&declaration, expected, kind, Some(&replayed)),
        linked
    );

    for &(repository, revision, path, expected_error) in &REJECTED_SOURCE_CASES {
        let rejected = parse_source_provenance(repository, revision, path, kind);
        assert_eq!(
            rejected,
            Err(expected_error),
            "repository {repository:?}, revision {revision:?}, path {path:?}"
        );
        assert_eq!(
            associate_declaration(&declaration, expected, kind, rejected.as_ref().ok()),
            DeclarationAssociation::SourceUnknown {
                declaration: &declaration,
                artifact_path: PATH,
            },
            "repository {repository:?}, revision {revision:?}, path {path:?}"
        );

        let recovered = parse_valid()?;
        assert_eq!(recovered, valid);
        assert_eq!(
            associate_declaration(&declaration, expected, kind, Some(&recovered)),
            linked
        );
    }
    Ok(())
}

#[test]
fn sha256_association_rejects_invalid_and_mismatched_sources_then_recovers()
-> Result<(), ProvenanceError> {
    use inventory_assessment::iac::source_association::{
        DeclarationAssociation, associate_declaration,
    };

    let revision = "0123456789abcdef".repeat(4);
    let invalid_revision = format!("{revision}0");
    let declaration = "db-prod-resource";
    let expected = key(REPOSITORY, &revision, PATH);
    let kind = SourceKind::Terraform;
    let valid = parse_source_provenance(REPOSITORY, &revision, PATH, kind)?;
    let linked = associate_declaration(&declaration, expected, kind, Some(&valid));
    assert!(matches!(
        &linked,
        DeclarationAssociation::SourceLinked(source)
            if core::ptr::eq(source.declaration(), &declaration)
                && source.source() == expected
                && source.kind() == kind
    ));

    let rejected = parse_source_provenance(REPOSITORY, &invalid_revision, PATH, kind);
    assert_eq!(rejected, Err(ProvenanceError::InvalidRevision));
    assert!(matches!(
        associate_declaration(&declaration, expected, kind, rejected.as_ref().ok()),
        DeclarationAssociation::SourceUnknown {
            declaration: found,
            artifact_path,
        } if core::ptr::eq(found, &declaration) && artifact_path == PATH
    ));

    let recovered = parse_source_provenance(REPOSITORY, &revision, PATH, kind)?;
    assert_eq!(recovered, valid);
    let recovered_association =
        associate_declaration(&declaration, expected, kind, Some(&recovered));
    assert_eq!(recovered_association, linked);

    let alternate_revision = "f123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    for (repository, candidate_revision, path, candidate_kind) in [
        (
            "https://example.invalid/other",
            revision.as_str(),
            PATH,
            kind,
        ),
        (REPOSITORY, alternate_revision, PATH, kind),
        (
            REPOSITORY,
            "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdee",
            PATH,
            kind,
        ),
        (REPOSITORY, revision.as_str(), "infra/other.tf", kind),
        (REPOSITORY, revision.as_str(), PATH, SourceKind::OpenTofu),
    ] {
        let candidate =
            parse_source_provenance(repository, candidate_revision, path, candidate_kind)?;
        let candidate_key = key(repository, candidate_revision, path);
        assert_eq!(candidate.key(), candidate_key);
        assert!(matches!(
            associate_declaration(&declaration, candidate_key, candidate_kind, Some(&candidate)),
            DeclarationAssociation::SourceLinked(source)
                if core::ptr::eq(source.declaration(), &declaration)
                    && source.source() == candidate_key
                    && source.kind() == candidate_kind
        ));
        assert!(matches!(
            associate_declaration(&declaration, candidate_key, candidate_kind, Some(&valid)),
            DeclarationAssociation::SourceUnknown {
                declaration: found,
                artifact_path,
            } if core::ptr::eq(found, &declaration) && artifact_path == path
        ));
        assert!(matches!(
            associate_declaration(&declaration, expected, kind, Some(&candidate)),
            DeclarationAssociation::SourceUnknown {
                declaration: found,
                artifact_path,
            } if core::ptr::eq(found, &declaration) && artifact_path == PATH
        ));
        assert_eq!(
            associate_declaration(&declaration, expected, kind, Some(&recovered)),
            linked
        );
    }

    for (repository, candidate_revision, path, error) in [
        (
            "https://example.invalid/repo|invalid",
            revision.as_str(),
            PATH,
            ProvenanceError::InvalidRepository,
        ),
        (REPOSITORY, "", PATH, ProvenanceError::IncompleteRevision),
        (
            "",
            revision.as_str(),
            PATH,
            ProvenanceError::IncompleteRepository,
        ),
    ] {
        let candidate = parse_source_provenance(repository, candidate_revision, path, kind);
        assert_eq!(candidate, Err(error));
        assert!(matches!(
            associate_declaration(&declaration, expected, kind, candidate.as_ref().ok()),
            DeclarationAssociation::SourceUnknown {
                declaration: found,
                artifact_path,
            } if core::ptr::eq(found, &declaration) && artifact_path == PATH
        ));
    }
    Ok(())
}

#[test]
fn valid_terraform_source_is_keyed_by_repository_revision_and_path() {
    let provenance = parse_source_provenance(REPOSITORY, REVISION, PATH, SourceKind::Terraform);
    assert_eq!(
        provenance.as_ref().map(|p| p.key()),
        Ok(key(REPOSITORY, REVISION, PATH))
    );
}

#[test]
fn repository_port_is_kept_in_the_key() {
    let repository = "https://example.invalid:8443/org/repo";
    let provenance = parse_source_provenance(repository, REVISION, PATH, SourceKind::Terraform);
    assert_eq!(
        provenance.as_ref().map(|p| p.key()),
        Ok(key(repository, REVISION, PATH))
    );
}

#[test]
fn ssh_repository_is_accepted_when_credential_free() {
    for repository in [
        "ssh://example.invalid/org/repo",
        "ssh://EXAMPLE.invalid/Org/Repo",
    ] {
        let provenance =
            parse_source_provenance(repository, REVISION, PATH, SourceKind::CloudFormation);
        assert_eq!(
            provenance.as_ref().map(|p| p.key()),
            Ok(key(repository, REVISION, PATH))
        );
    }
}

#[test]
fn dotted_artifact_paths_are_accepted_and_kept_verbatim() {
    for path in [
        ".github/x.tf",
        ".terraform/modules/x/main.tf",
        "..x/y.tf",
        "infra/...tf",
        "infra/main.tf.bak",
        "infra/a..b/main.tf",
    ] {
        let provenance = parse_source_provenance(REPOSITORY, REVISION, path, SourceKind::Terraform);
        assert_eq!(
            provenance.as_ref().map(|p| p.key().path),
            Ok(path),
            "{path:?}"
        );
    }
}

#[test]
fn empty_revision_is_incomplete() {
    assert_eq!(
        parse_source_provenance(REPOSITORY, "", PATH, SourceKind::Terraform),
        Err(ProvenanceError::IncompleteRevision)
    );
}

#[test]
fn revision_length_boundaries_accept_40_and_64_only() {
    let sha1 = "a".repeat(40);
    let sha256 = "f".repeat(64);
    for revision in [&sha1, &sha256] {
        let parsed = parse_source_provenance(REPOSITORY, revision, PATH, SourceKind::Cdk);
        assert_eq!(
            parsed.map(|source| source.key()),
            Ok(key(REPOSITORY, revision, PATH))
        );
        let null = "0".repeat(revision.len());
        assert_eq!(
            parse_source_provenance(REPOSITORY, &null, PATH, SourceKind::Cdk),
            Err(ProvenanceError::InvalidRevision)
        );
    }
    for length in (1..=65).filter(|length| *length != 40 && *length != 64) {
        let revision = "a".repeat(length);
        assert_eq!(
            parse_source_provenance(REPOSITORY, &revision, PATH, SourceKind::Cdk),
            Err(ProvenanceError::InvalidRevision),
            "length {length}"
        );
    }
}

#[test]
fn uppercase_and_non_hex_revisions_are_rejected() {
    let upper = "A".repeat(40);
    let non_hex = format!("{}g", "a".repeat(39));
    for revision in [upper.as_str(), non_hex.as_str()] {
        assert_eq!(
            parse_source_provenance(REPOSITORY, revision, PATH, SourceKind::OpenTofu),
            Err(ProvenanceError::InvalidRevision)
        );
    }
}

#[test]
fn branch_tag_and_symbolic_revisions_are_rejected() {
    let sha = "0123456789abcdef0123456789abcdef01234567";
    let suffixed_sha = format!("{sha}^");
    let newline_sha = format!("{sha}\n");
    let spaced_sha = format!(" {sha}");
    for revision in [
        "main",
        "HEAD",
        "refs/heads/main",
        "v1.0.0",
        "origin/main",
        suffixed_sha.as_str(),
        newline_sha.as_str(),
        spaced_sha.as_str(),
    ] {
        assert_eq!(
            parse_source_provenance(REPOSITORY, revision, PATH, SourceKind::Terraform),
            Err(ProvenanceError::InvalidRevision),
            "{revision:?}"
        );
    }
}

#[test]
fn repository_credentials_are_rejected_in_every_shape() {
    for repository in [
        "https://user:token@example.invalid/org/repo",
        "https://token@example.invalid/org/repo",
        "https://@example.invalid/org/repo",
        "ssh://git@example.invalid/org/repo",
    ] {
        assert_eq!(
            parse_source_provenance(repository, REVISION, PATH, SourceKind::Terraform),
            Err(ProvenanceError::InvalidRepository),
            "{repository}"
        );
    }
}

#[test]
fn repository_scheme_must_be_https_or_ssh() {
    for repository in [
        "http://example.invalid/org/repo",
        "HTTPS://example.invalid/org/repo",
        "SSH://example.invalid/org/repo",
        "ftp://example.invalid/org/repo",
        "file:///tmp/repo",
        "git@example.invalid:org/repo",
        "example.invalid/org/repo",
    ] {
        assert_eq!(
            parse_source_provenance(repository, REVISION, PATH, SourceKind::Terraform),
            Err(ProvenanceError::InvalidRepository),
            "{repository}"
        );
    }
}

#[test]
fn repository_host_port_and_location_shape_is_enforced() {
    for repository in [
        "https://example.invalid",
        "https://éxample.invalid/org/repo",
        "https://",
        "https:///org/repo",
        "https://example.invalid/",
        "https://example.invalid/org/repo/",
        "https://example.invalid//org/repo",
        "https://example.invalid/org/../repo",
        "https://example.invalid/./org/repo",
        "https://-h/r",
        "https://example.invalid:/org/repo",
        "https://example.invalid:abc/org/repo",
        "https://example.invalid:80a/org/repo",
    ] {
        assert_eq!(
            parse_source_provenance(repository, REVISION, PATH, SourceKind::Terraform),
            Err(ProvenanceError::InvalidRepository),
            "{repository}"
        );
    }
}

#[test]
fn repository_location_rejects_non_iri_unicode_and_preserves_allowed_unicode() {
    for (repository, path) in [
        ("https://example.invalid/org/équipe", PATH),
        ("https://example.invalid/org/\u{1fffd}", PATH),
        ("https://example.invalid/org/repo", "src/\u{20000}/main.tf"),
    ] {
        let parsed = parse_source_provenance(repository, REVISION, path, SourceKind::Terraform);
        assert_eq!(
            parsed.as_ref().map(|source| {
                let key = source.key();
                (key.repository, key.revision, key.path)
            }),
            Ok((repository, REVISION, path))
        );
    }

    for excluded in [
        "https://example.invalid/org/\u{e000}",
        "https://example.invalid/org/\u{1fffe}",
    ] {
        assert_eq!(
            parse_source_provenance(excluded, REVISION, PATH, SourceKind::Terraform),
            Err(ProvenanceError::InvalidRepository)
        );
    }
}
#[test]
fn repository_url_grammar_rejects_unsupported_symbols_and_preserves_allowed_identity() {
    for repository in [
        "https://example.invalid/org/repo?ref=main",
        "https://example.invalid/org/repo#main",
        "https://example.invalid/org/repo with space",
        "https://example.invalid/org/repo\ttab",
        "https://example.invalid/org/repo\nnewline",
        "https://example.invalid/org/repo\u{1}soh",
        "https://example.invalid/org/repo\u{7f}del",
        "https://example.invalid/org\\repo",
        "https://example.invalid/%2e%2e/repo",
        "https://example.invalid/org/repo%40evil",
        "https://example.invalid/org/repo|bad",
        "https://example.invalid/org/repo<bad>",
        "https://example.invalid/org/repo[bad]",
        "https://example.invalid/org/repo{bad}",
        "https://example.invalid/org/repo^bad",
        "https://example.invalid/org/repo`bad",
        "https://example.invalid/org/repo\"bad",
        "https://example.invalid/org/repo\u{e000}bad",
        "https://example.invalid/org/repo\u{00a0}bad",
    ] {
        assert_eq!(
            parse_source_provenance(repository, REVISION, PATH, SourceKind::Terraform),
            Err(ProvenanceError::InvalidRepository),
            "{repository:?}"
        );
    }

    for repository in [
        "https://example.invalid/org/!$&'()*+,;=:@~_-.",
        "https://example.invalid/org/repo!name",
        "https://example.invalid/org/repo&name",
        "https://example.invalid/org/repo+name",
        "https://example.invalid/org/équipe",
        "https://example.invalid/org/repoéquipe",
    ] {
        let parsed = parse_source_provenance(repository, REVISION, PATH, SourceKind::Terraform);
        assert_eq!(
            parsed.as_ref().map(|source| source.key().repository),
            Ok(repository),
            "{repository:?}"
        );
    }
}

#[test]
fn multibyte_metadata_limits_count_utf8_bytes() {
    use inventory_assessment::iac::git_source::{MAX_ARTIFACT_PATH_BYTES, MAX_REPOSITORY_BYTES};

    let repository = format!(
        "{REPOSITORY_PREFIX}{}",
        "é".repeat(const { (MAX_REPOSITORY_BYTES - REPOSITORY_PREFIX.len()) / 2 })
    );
    assert_eq!(repository.len(), MAX_REPOSITORY_BYTES);
    assert!(repository.chars().count() < MAX_REPOSITORY_BYTES);
    assert_eq!(
        parse_source_provenance(&repository, REVISION, "x", SourceKind::Terraform)
            .as_ref()
            .map(|source| source.key().repository),
        Ok(repository.as_str())
    );
    let oversized_repository = format!("{repository}é");
    assert!(oversized_repository.chars().count() < MAX_REPOSITORY_BYTES);
    assert!(oversized_repository.len() > MAX_REPOSITORY_BYTES);
    assert_eq!(
        parse_source_provenance(&oversized_repository, REVISION, "x", SourceKind::Terraform),
        Err(ProvenanceError::InvalidRepository)
    );

    let path = "é".repeat(MAX_ARTIFACT_PATH_BYTES / 2);
    assert_eq!(path.len(), MAX_ARTIFACT_PATH_BYTES);
    assert_eq!(
        parse_source_provenance(REPOSITORY, REVISION, &path, SourceKind::Terraform)
            .as_ref()
            .map(|source| source.key().path),
        Ok(path.as_str())
    );
    let oversized_path = format!("{path}é");
    assert!(oversized_path.chars().count() < MAX_ARTIFACT_PATH_BYTES);
    assert_eq!(
        parse_source_provenance(REPOSITORY, REVISION, &oversized_path, SourceKind::Terraform),
        Err(ProvenanceError::InvalidArtifactPath)
    );
}

#[test]
fn empty_repository_is_incomplete() {
    assert_eq!(
        parse_source_provenance("", REVISION, PATH, SourceKind::Terraform),
        Err(ProvenanceError::IncompleteRepository)
    );
}

#[test]
fn traversal_path_is_rejected_as_invalid_artifact_path() {
    assert_eq!(
        parse_source_provenance(REPOSITORY, REVISION, "../secret", SourceKind::Terraform),
        Err(ProvenanceError::InvalidArtifactPath)
    );
}

#[test]
fn unclean_artifact_paths_are_rejected() {
    for path in [
        "",
        "/etc/passwd",
        "infra//main.tf",
        "infra/./main.tf",
        "infra/.",
        "infra/..",
        "infra/main.tf/",
        "infra\\main.tf",
        "infra/\u{0}main.tf",
        "infra/\u{1b}main.tf",
        "infra/\u{7f}main.tf",
        "infra/\tmain.tf",
        "infra/../secret",
        "infra/%2e%2e/secret",
        "infra/%2E%2E/secret",
    ] {
        assert_eq!(
            parse_source_provenance(REPOSITORY, REVISION, path, SourceKind::Terraform),
            Err(ProvenanceError::InvalidArtifactPath),
            "{path:?}"
        );
    }
}

#[test]
fn every_source_kind_is_metadata_on_the_same_lexical_key() {
    for kind in [
        SourceKind::CloudFormation,
        SourceKind::Cdk,
        SourceKind::Terraform,
        SourceKind::OpenTofu,
        SourceKind::Pulumi,
    ] {
        let provenance = parse_source_provenance(REPOSITORY, REVISION, PATH, kind);
        assert_eq!(provenance.as_ref().map(|p| p.kind()), Ok(kind));
        assert_eq!(
            provenance.map(|p| p.key()),
            Ok(key(REPOSITORY, REVISION, PATH))
        );
    }
}

#[test]
fn lexical_identity_and_byte_limits_survive_replay() -> Result<(), ProvenanceError> {
    use inventory_assessment::iac::git_source::{MAX_ARTIFACT_PATH_BYTES, MAX_REPOSITORY_BYTES};
    let baseline = parse_source_provenance(REPOSITORY, REVISION, PATH, SourceKind::OpenTofu)?;
    for (repo, rev, path) in [
        ("https://EXAMPLE.invalid/org/repo", REVISION, PATH),
        (REPOSITORY, "1123456789abcdef0123456789abcdef01234567", PATH),
        (REPOSITORY, REVISION, "other/main.tf"),
    ] {
        assert_ne!(
            baseline.key(),
            parse_source_provenance(repo, rev, path, SourceKind::OpenTofu)?.key()
        );
    }
    let repo = format!(
        "{REPOSITORY_PREFIX}{}",
        "a".repeat(const { MAX_REPOSITORY_BYTES - REPOSITORY_PREFIX.len() })
    );
    let path = "é".repeat(MAX_ARTIFACT_PATH_BYTES / 2);
    for _ in 0..2 {
        let parsed = parse_source_provenance(&repo, REVISION, &path, SourceKind::Terraform)?;
        assert_eq!(parsed.key(), key(&repo, REVISION, &path));
    }
    assert_eq!(
        parse_source_provenance(&format!("{repo}a"), REVISION, &path, SourceKind::Terraform),
        Err(ProvenanceError::InvalidRepository)
    );
    assert_eq!(
        parse_source_provenance(&repo, REVISION, &format!("{path}a"), SourceKind::Terraform),
        Err(ProvenanceError::InvalidArtifactPath)
    );
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: proptest::test_runner::RngSeed::Fixed(7391),
        ..ProptestConfig::default()
    })]

    #[test]
    fn revision_acceptance_matches_the_object_id_grammar(
        revision in prop_oneof!["[0-9a-f]{40}", "[0-9a-f]{64}", "[0-9a-zA-Z]{1,80}"],
    ) {
        let object_id = (revision.len() == 40 || revision.len() == 64)
            && revision.bytes().any(|byte| byte != b'0')
            && revision.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        let outcome = parse_source_provenance(REPOSITORY, &revision, PATH, SourceKind::Terraform);
        if object_id {
            prop_assert_eq!(outcome.as_ref().map(|p| p.key().revision), Ok(revision.as_str()));
        } else {
            prop_assert_eq!(outcome, Err(ProvenanceError::InvalidRevision));
        }
    }

    #[test]
    fn path_acceptance_matches_the_segment_grammar(
        segments in prop::collection::vec(
            prop::sample::select(vec!["a", ".", "..", "", ".github", "x.tf", "..x", "...tf", "café", "a b", "a%", "b\\", "\u{85}"]),
            1..12,
        ),
    ) {
        let path = segments.join("/");
        let clean = segments.iter().all(|s| !matches!(*s, "" | "." | ".." | "a%" | "b\\" | "\u{85}"));
        let outcome = parse_source_provenance(REPOSITORY, REVISION, &path, SourceKind::Terraform);
        if clean {
            prop_assert_eq!(outcome.as_ref().map(|p| p.key().path), Ok(path.as_str()));
        } else {
            prop_assert_eq!(outcome, Err(ProvenanceError::InvalidArtifactPath));
        }
    }

    #[test]
    fn repository_host_and_port_follow_the_label_and_port_grammar(
        labels in prop::collection::vec("[a-zA-Z0-9-]{0,66}", 1..9),
        port in prop_oneof!["[0-9a-z]{0,7}", (1..=u16::MAX).prop_map(|value| value.to_string())],
        has_port in any::<bool>(),
    ) {
        let host = labels.join(".");
        let repository = if has_port {
            format!("https://{host}:{port}/org/repo")
        } else {
            format!("https://{host}/org/repo")
        };
        let label_ok = |label: &str| {
            !label.is_empty() && label.len() <= 63 && !label.starts_with('-') && !label.ends_with('-')
        };
        let host_ok = host.len() <= 253 && labels.iter().all(|label| label_ok(label));
        let port_ok = !has_port
            || (!port.is_empty()
                && port.len() <= 5
                && port.bytes().all(|b| b.is_ascii_digit())
                && !port.starts_with('0')
                && matches!(port.parse::<u32>(), Ok(value) if (1..=65535).contains(&value)));
        let outcome = parse_source_provenance(&repository, REVISION, PATH, SourceKind::Terraform);
        if host_ok && port_ok {
            prop_assert_eq!(outcome.as_ref().map(|p| p.key().repository), Ok(repository.as_str()));
        } else {
            prop_assert_eq!(outcome, Err(ProvenanceError::InvalidRepository));
        }
    }
}

#[test]
fn long_authorities_and_unicode_locations_preserve_only_clean_keys() {
    let host = format!("{0}.{0}.{0}.{1}", "a".repeat(63), "a".repeat(61));
    for (suffix, accepted) in [
        ("", true),
        (":65535", true),
        (":443:80", false),
        ("::", false),
        (":123456", false),
        (":42949672960", false),
    ] {
        let repository = format!("ssh://{host}{suffix}/org/équipe");
        let parsed = parse_source_provenance(&repository, REVISION, PATH, SourceKind::Cdk);
        if accepted {
            assert_eq!(
                parsed.as_ref().map(|p| p.key().repository),
                Ok(repository.as_str())
            );
        } else {
            assert_eq!(parsed, Err(ProvenanceError::InvalidRepository));
        }
    }
    for invalid in [
        "-a/b",
        "a-/b",
        "a/b\u{3000}c",
        "a/b\u{85}c",
        "a/b%c",
        "a/b#c",
    ] {
        let repo = format!("https://{invalid}");
        assert_eq!(
            parse_source_provenance(&repo, REVISION, PATH, SourceKind::Cdk),
            Err(ProvenanceError::InvalidRepository)
        );
    }
}

#[test]
fn host_label_boundary_is_63_bytes() {
    let label_63 = "a".repeat(63);
    let label_64 = "a".repeat(64);
    let repository = format!("https://{label_63}.invalid/o/r");
    assert_eq!(
        parse_source_provenance(&repository, REVISION, PATH, SourceKind::Terraform)
            .map(|source| source.key()),
        Ok(key(&repository, REVISION, PATH))
    );
    assert_eq!(
        parse_source_provenance(
            &format!("https://{label_64}.invalid/o/r"),
            REVISION,
            PATH,
            SourceKind::Terraform
        ),
        Err(ProvenanceError::InvalidRepository)
    );
}

#[test]
fn port_boundary_is_1_through_65535() {
    for (port, accepted) in [
        ("1", true),
        ("65535", true),
        ("0", false),
        ("00443", false),
        ("65536", false),
    ] {
        let repository = format!("https://example.invalid:{port}/org/repo");
        let expected = if accepted {
            Ok(key(&repository, REVISION, PATH))
        } else {
            Err(ProvenanceError::InvalidRepository)
        };
        assert_eq!(
            parse_source_provenance(&repository, REVISION, PATH, SourceKind::Terraform)
                .map(|source| source.key()),
            expected,
            "port {port}"
        );
    }
}

#[test]
fn host_length_boundary_is_253_bytes() {
    let host_253 = format!("{0}.{0}.{0}.{1}", "a".repeat(63), "a".repeat(61));
    let host_254 = format!("{0}.{0}.{0}.{1}", "a".repeat(63), "a".repeat(62));
    assert_eq!(host_253.len(), 253);
    assert_eq!(host_254.len(), 254);
    let repository = format!("https://{host_253}/o/r");
    assert_eq!(
        parse_source_provenance(&repository, REVISION, PATH, SourceKind::Terraform)
            .map(|source| source.key()),
        Ok(key(&repository, REVISION, PATH))
    );
    assert_eq!(
        parse_source_provenance(
            &format!("https://{host_254}/o/r"),
            REVISION,
            PATH,
            SourceKind::Terraform
        ),
        Err(ProvenanceError::InvalidRepository)
    );
}

#[test]
fn host_labels_reject_hash_space_control_and_underscore() {
    for bad in ["#", " ", "\u{1}", "\u{7f}", "_"] {
        let repository = format!("https://exa{bad}mple.invalid/org/repo");
        assert_eq!(
            parse_source_provenance(&repository, REVISION, PATH, SourceKind::Terraform),
            Err(ProvenanceError::InvalidRepository),
            "{bad:?}"
        );
    }
}
