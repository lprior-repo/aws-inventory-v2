use super::decision;
use super::{
    PulumiError, PulumiProviderReference, PulumiUrn, StackIdentity, parse_pulumi_export,
    provider_reference_stack,
};

const fn padded_fixture<const N: usize>(prefix: &[u8], suffix: &[u8]) -> [u8; N] {
    let mut bytes = [b'x'; N];
    let (head, rest) = bytes.split_at_mut(prefix.len());
    head.copy_from_slice(prefix);
    let tail_start = rest.len().saturating_sub(suffix.len());
    rest.split_at_mut(tail_start).1.copy_from_slice(suffix);
    bytes
}

const fn fixture_text(bytes: &[u8]) -> &str {
    let Ok(text) = core::str::from_utf8(bytes) else {
        unreachable!();
    };
    text
}

#[kani::proof]
#[kani::unwind(16)]
fn production_parser_accepts_bounded_empty_export() {
    let parsed = parse_pulumi_export(
        br#"{"version":3,"deployment":{"manifest":{"time":"2026-12-16T00:00:00Z","magic":"","version":"v3.0.0"}}}"#,
    );
    let array_export = parse_pulumi_export(br#"{"version":3,"deployment":{"resources":[]}}"#);
    assert!(array_export.is_ok());
    let null_deployment = parse_pulumi_export(br#"{"version":3,"deployment":null}"#);
    assert!(null_deployment.is_ok());
    let Ok(null_deployment) = null_deployment else {
        return;
    };
    assert!(null_deployment.resources().is_empty());
    assert!(null_deployment.declarations().next().is_none());
    assert!(null_deployment.stack().is_none());
    kani::cover!(
        null_deployment.resources().is_empty(),
        "null deployment accepted as an empty new stack"
    );
    let Ok(array_export) = array_export else {
        return;
    };
    assert!(array_export.resources().is_empty());
    assert!(array_export.stack().is_none());
    kani::cover!(
        array_export.resources().is_empty(),
        "empty resources array accepted"
    );
    assert!(parsed.is_ok());
    let Ok(export) = parsed else {
        return;
    };
    assert!(export.resources().is_empty());
    assert!(export.declarations().count() == 0);
    assert!(export.stack().is_none());
    kani::cover!(export.resources().is_empty(), "valid empty export accepted");
}

#[kani::proof]
#[kani::unwind(64)]
fn production_parser_preserves_spaces_and_separators_in_logical_names() {
    let urn = "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::access logs::daily";
    let parsed = parse_pulumi_export(
        br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::aws:s3/bucket:Bucket::access logs::daily","type":"aws:s3/bucket:Bucket","id":"bucket-1"}]}}"#,
    );
    assert!(parsed.is_ok());
    let Ok(export) = parsed else {
        return;
    };
    assert_eq!(
        export.by_urn(urn).map(|resource| resource.id()),
        Some(Some("bucket-1"))
    );
    assert_eq!(
        export
            .resources()
            .first()
            .map(|resource| resource.urn().key()),
        Some(urn)
    );
    kani::cover!(
        export.by_urn(urn).is_some(),
        "logical name is preserved exactly"
    );
}

#[kani::proof]
#[kani::unwind(256)]
fn production_parser_accepts_stack_child_and_replays_deletion() {
    const ROOT: &str = "urn:pulumi:dev::proj::pulumi:pulumi:Stack::proj-dev";
    const CHILD: &str = "urn:pulumi:dev::proj::Group::child";
    const ACCEPTED: &[u8] = br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::pulumi:pulumi:Stack::proj-dev","type":"pulumi:pulumi:Stack","custom":false},{"urn":"urn:pulumi:dev::proj::Group::child","type":"Group","custom":false,"parent":"urn:pulumi:dev::proj::pulumi:pulumi:Stack::proj-dev"}]}}"#;
    const DELETED: &[u8] = br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::pulumi:pulumi:Stack::proj-dev","type":"pulumi:pulumi:Stack","custom":false},{"urn":"urn:pulumi:dev::proj::Group::child","type":"Group","custom":false,"parent":"urn:pulumi:dev::proj::pulumi:pulumi:Stack::proj-dev","id":"old","delete":true},{"urn":"urn:pulumi:dev::proj::Group::child","type":"Group","custom":false,"parent":"urn:pulumi:dev::proj::pulumi:Stack::proj-dev","id":"new"}]}}"#;

    let accepted = parse_pulumi_export(ACCEPTED);
    assert!(accepted.is_ok());
    let Ok(accepted) = accepted else {
        return;
    };
    assert_eq!(
        accepted.stack().map(StackIdentity::as_str),
        Some("dev::proj")
    );
    assert!(
        accepted
            .declarations()
            .map(|row| (row.urn().key(), row.resource_type(), row.id()))
            .eq([(ROOT, "pulumi:pulumi:Stack", None), (CHILD, "Group", None)])
    );
    kani::cover!(
        accepted.by_urn(CHILD).is_some(),
        "child of actual stack root accepted"
    );

    let deleted = parse_pulumi_export(DELETED);
    assert!(deleted.is_ok());
    let Ok(deleted) = deleted else {
        return;
    };
    assert_eq!(
        deleted.stack().map(StackIdentity::as_str),
        Some("dev::proj")
    );
    assert_eq!(deleted.resources().len(), 2);
    assert!(
        deleted
            .declarations()
            .map(|row| (row.urn().key(), row.resource_type(), row.id()))
            .eq([
                (ROOT, "pulumi:pulumi:Stack", None),
                (CHILD, "Group", Some("new"))
            ])
    );
    kani::cover!(
        deleted.by_urn(CHILD).and_then(|row| row.id()) == Some("new"),
        "deleted duplicate omitted and live replacement retained"
    );

    let malformed = parse_pulumi_export(
        br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::pulumi:pulumi:Stack::proj-dev","type":"pulumi:pulumi:Stack","custom":false},{"urn":"invalid-urn","type":"Group","custom":false,"parent":"urn:pulumi:dev::proj::pulumi:pulumi:Stack::proj-dev"}]}}"#,
    );
    assert_eq!(malformed, Err(PulumiError::InvalidUrn));
    kani::cover!(
        malformed == Err(PulumiError::InvalidUrn),
        "malformed row rejected after acceptance"
    );

    let replayed = parse_pulumi_export(DELETED);
    assert_eq!(replayed, Ok(deleted));
    kani::cover!(
        replayed
            .as_ref()
            .is_ok_and(|export| export.by_urn(CHILD).and_then(|row| row.id()) == Some("new")),
        "deletion export replay preserves the live replacement"
    );
}

#[kani::proof]
#[kani::unwind(64)]
fn production_parser_covers_zero_one_and_invalid_component_resources() {
    const URN: &str = "urn:pulumi:dev::proj::app::Group::child";
    let has_component: bool = kani::any();
    let mismatched_type: bool = kani::any();
    let non_map_inputs: bool = kani::any();
    let bytes: &[u8] = if !has_component {
        br#"{"version":3,"deployment":{"resources":[]}}"#
    } else if mismatched_type {
        br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::app::Group::child","type":"app::Other","custom":false}]}}"#
    } else if non_map_inputs {
        br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::app::Group::child","type":"app::Group","custom":false,"inputs":true}]}}"#
    } else {
        br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::app::Group::child","type":"app::Group","custom":false,"inputs":{}}]}}"#
    };
    let parsed = parse_pulumi_export(bytes);
    if !has_component {
        assert!(parsed.is_ok());
        let Ok(export) = parsed else {
            return;
        };
        assert!(export.resources().is_empty());
        assert!(export.declarations().next().is_none());
        assert!(export.stack().is_none());
        kani::cover!(
            export.resources().is_empty(),
            "zero component rows accepted"
        );
    } else if mismatched_type {
        assert_eq!(parsed, Err(PulumiError::InvalidType));
        kani::cover!(
            parsed == Err(PulumiError::InvalidType),
            "component type mismatch rejected"
        );
    } else if non_map_inputs {
        assert_eq!(parsed, Err(PulumiError::InvalidResource));
        kani::cover!(
            parsed == Err(PulumiError::InvalidResource),
            "non-map resource inputs rejected"
        );
    } else {
        assert!(parsed.is_ok());
        let Ok(export) = parsed else {
            return;
        };
        assert_eq!(export.stack().map(StackIdentity::as_str), Some("dev::proj"));
        assert!(
            export
                .declarations()
                .map(|row| (row.urn().key(), row.resource_type()))
                .eq([(URN, "app::Group")])
        );
        assert_eq!(
            export.by_urn(URN).map(|resource| resource.resource_type()),
            Some("app::Group")
        );
        kani::cover!(
            export.by_urn(URN).is_some(),
            "one realistic component row retained by its URN"
        );
    }

    let custom_without_module = parse_pulumi_export(
        br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::aws:s3::bucket","type":"aws:s3","custom":true}]}}"#,
    );
    assert_eq!(custom_without_module, Err(PulumiError::InvalidUrn));
    kani::cover!(
        custom_without_module == Err(PulumiError::InvalidUrn),
        "aws:s3::bucket without a module is rejected as an invalid URN"
    );
}

#[kani::proof]
#[kani::unwind(128)]
fn production_parser_rejects_mixed_dependency_cycles_in_both_orders() {
    const FIRST: &str = "urn:pulumi:s::p::Group::a";
    const SECOND: &str = "urn:pulumi:s::p::Group::b";
    macro_rules! export {
        ($first:ident, $second:ident) => {
            concat!(
                r#"{"version":3,"deployment":{"resources":["#,
                $first!(),
                ",",
                $second!(),
                "]}}"
            )
            .as_bytes()
        };
    }
    macro_rules! first_row {
        () => {
            r#"{"urn":"urn:pulumi:s::p::Group::a","type":"Group","custom":false,"dependencies":["urn:pulumi:s::p::Group::b"]}"#
        };
    }
    macro_rules! second_row {
        () => {
            r#"{"urn":"urn:pulumi:s::p::Group::b","type":"Group","custom":false}"#
        };
    }
    macro_rules! back_edge_row {
        () => {
            r#"{"urn":"urn:pulumi:s::p::Group::b","type":"Group","custom":false,"propertyDependencies":{"name":["urn:pulumi:s::p::Group::a"]}}"#
        };
    }
    let reverse: bool = kani::any();
    let back_edge: bool = kani::any();
    let parsed = parse_pulumi_export(match (reverse, back_edge) {
        (false, false) => export!(first_row, second_row),
        (false, true) => export!(first_row, back_edge_row),
        (true, false) => export!(second_row, first_row),
        (true, true) => export!(back_edge_row, first_row),
    });
    if back_edge {
        assert_eq!(parsed, Err(PulumiError::InvalidResource));
        kani::cover!(!reverse && parsed == Err(PulumiError::InvalidResource));
        kani::cover!(reverse && parsed == Err(PulumiError::InvalidResource));
    } else {
        let expected = if reverse {
            [SECOND, FIRST]
        } else {
            [FIRST, SECOND]
        };
        let published = parsed.is_ok_and(|export| {
            export
                .declarations()
                .map(|row| (row.urn().key(), row.resource_type()))
                .eq(expected.map(|urn| (urn, "Group")))
        });
        assert!(published);
        kani::cover!(!reverse && published);
        kani::cover!(reverse && published);
    }
}

#[kani::proof]
#[kani::unwind(4352)]
fn production_parser_accepts_4096_byte_control_free_resource_id() {
    const URN: &str = "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::object";
    const PREFIX: &[u8] = br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::aws:s3/bucket:Bucket::object","type":"aws:s3/bucket:Bucket","id":""#;
    const SUFFIX: &[u8] = br#""}]}}"#;
    static EXPORT: [u8; PREFIX.len() + 4096 + SUFFIX.len()] = padded_fixture(PREFIX, SUFFIX);

    let parsed = parse_pulumi_export(&EXPORT);
    assert!(parsed.is_ok());
    let Ok(export) = parsed else {
        return;
    };
    let (expected_id, _) = EXPORT.split_at(PREFIX.len()).1.split_at(4096);
    let id = export.by_urn(URN).and_then(|resource| resource.id());
    assert_eq!(id.map(str::as_bytes), Some(expected_id));
    kani::cover!(id.is_some(), "maximum-length resource identifier accepted");
}

#[kani::proof]
#[kani::unwind(160)]
fn production_parser_publishes_one_resource_by_urn() {
    const FIRST_URN: &str = "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::b";
    const SECOND_URN: &str = "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::c";
    let has_row: bool = kani::any();
    let malformed: bool = kani::any();
    let alternate_name: bool = kani::any();
    let (name, urn, absent_urn) = if alternate_name {
        (b'c', SECOND_URN, FIRST_URN)
    } else {
        (b'b', FIRST_URN, SECOND_URN)
    };
    let mut row = *br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::aws:s3/bucket:Bucket::b","type":"aws:s3/bucket:Bucket","id":"bucket-1"}]}}"#;
    let name_at = row.len() - br#"b","type":"aws:s3/bucket:Bucket","id":"bucket-1"}]}}"#.len();
    row[name_at] = name;
    row[name_at - 1] = if malformed { b'-' } else { b':' };
    let bytes: &[u8] = if has_row {
        &row
    } else {
        br#"{"version":3,"deployment":{"resources":[]}}"#
    };
    let parsed = parse_pulumi_export(bytes);
    if has_row && malformed {
        assert_eq!(parsed, Err(PulumiError::InvalidUrn));
        kani::cover!(
            parsed == Err(PulumiError::InvalidUrn),
            "malformed sole row rejected"
        );
        return;
    }
    assert!(parsed.is_ok());
    let Ok(export) = parsed else {
        return;
    };
    let mut declarations = export.declarations();
    if !has_row {
        assert!(export.resources().is_empty());
        assert!(declarations.next().is_none());
        assert!(export.stack().is_none());
        kani::cover!(export.resources().is_empty(), "zero-row neighbor accepted");
        return;
    }
    let found = export.by_urn(urn);
    assert_eq!(export.resources().len(), 1);
    assert_eq!(
        export.stack().map(|stack| stack.as_str()),
        Some("dev::proj")
    );
    assert_eq!(
        found.map(|resource| (
            resource.urn().key(),
            resource.resource_type(),
            resource.id()
        )),
        Some((urn, "aws:s3/bucket:Bucket", Some("bucket-1"))),
    );
    assert_eq!(declarations.next(), found);
    assert!(declarations.next().is_none());
    assert!(export.by_urn(absent_urn).is_none());
    kani::cover!(found.is_some() && !alternate_name, "first URN selected");
    kani::cover!(found.is_some() && alternate_name, "second URN selected");
}

#[kani::proof]
#[kani::unwind(96)]
fn typed_publication_bridge_preserves_unique_declaration_index() {
    const FIRST_URN: &str = "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::first";
    const SECOND_URN: &str = "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::second";
    let parsed = parse_pulumi_export(
        br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::aws:s3/bucket:Bucket::second","type":"aws:s3/bucket:Bucket","id":"second-id"},{"urn":"urn:pulumi:dev::proj::aws:s3/bucket:Bucket::first","type":"aws:s3/bucket:Bucket","id":"first-id"}]}}"#,
    );
    assert!(parsed.is_ok());
    let Ok(export) = parsed else {
        assert!(false);
        return;
    };
    let resources = export.resources();
    assert_eq!(resources.len(), 2);
    let mut declarations = export.declarations();
    assert_eq!(
        declarations.next().map(|resource| (
            resource.urn().key(),
            resource.resource_type(),
            resource.id(),
            resource.provider().map(|provider| provider.as_str()),
        )),
        Some((SECOND_URN, "aws:s3/bucket:Bucket", Some("second-id"), None,)),
    );
    assert_eq!(
        declarations.next().map(|resource| (
            resource.urn().key(),
            resource.resource_type(),
            resource.id(),
            resource.provider().map(|provider| provider.as_str()),
        )),
        Some((FIRST_URN, "aws:s3/bucket:Bucket", Some("first-id"), None,)),
    );
    assert!(declarations.next().is_none());
    let mut keys = [
        (resources[0].urn().key(), 0_usize),
        (resources[1].urn().key(), 1_usize),
    ];
    keys.sort_unstable_by(|left, right| left.0.cmp(right.0));
    assert_eq!(keys, [(FIRST_URN, 1_usize), (SECOND_URN, 0_usize)]);

    let sorted_payloads = keys.map(|(urn, source_index)| {
        let resource = &resources[source_index];
        (
            urn,
            resource.urn().key(),
            resource.resource_type(),
            resource.id(),
            resource.provider().map(|provider| provider.as_str()),
        )
    });
    assert_eq!(
        sorted_payloads,
        [
            (
                FIRST_URN,
                FIRST_URN,
                "aws:s3/bucket:Bucket",
                Some("first-id"),
                None,
            ),
            (
                SECOND_URN,
                SECOND_URN,
                "aws:s3/bucket:Bucket",
                Some("second-id"),
                None,
            ),
        ],
    );
    for (urn, id) in [
        (FIRST_URN, Some("first-id")),
        (SECOND_URN, Some("second-id")),
    ] {
        assert_eq!(
            export
                .by_urn(urn)
                .map(|resource| (resource.urn().key(), resource.id())),
            Some((urn, id)),
        );
    }

    let publication = decision::urn_publication_index(&keys, SECOND_URN);
    assert_eq!(publication, decision::UrnPublication::Unique(0));
    let published_index = match publication {
        decision::UrnPublication::Unique(index) => Some(index),
        decision::UrnPublication::Duplicate
        | decision::UrnPublication::Missing
        | decision::UrnPublication::TooMany => None,
    };
    assert_eq!(published_index, Some(0));
    assert_eq!(
        keys.get(1).map(|(_, source_index)| *source_index),
        published_index
    );
    assert_eq!(
        published_index
            .and_then(|index| resources.get(index))
            .map(|resource| resource.urn().key()),
        Some(SECOND_URN)
    );
    assert_eq!(
        decision::urn_publication_index(&[(SECOND_URN, 4), (SECOND_URN, 9)], SECOND_URN),
        decision::UrnPublication::Duplicate
    );
    assert_eq!(
        decision::urn_publication_index(&[("another-urn", 4)], SECOND_URN),
        decision::UrnPublication::Missing
    );
    kani::cover!(publication == decision::UrnPublication::Unique(0));
    kani::cover!(
        decision::urn_publication_index(&[(SECOND_URN, 4), (SECOND_URN, 9)], SECOND_URN)
            == decision::UrnPublication::Duplicate
    );
    kani::cover!(
        decision::urn_publication_index(&[("another-urn", 4)], SECOND_URN)
            == decision::UrnPublication::Missing
    );
}

#[kani::proof]
#[kani::unwind(320)]
fn public_parse_isolates_invalid_export_after_valid_export() {
    const FIRST_URN: &str = "urn:pulumi:prod::proj::aws:s3/bucket:Bucket::first";
    const RECOVERED_URN: &str = "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::recovered";
    let first = parse_pulumi_export(
        br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:prod::proj::aws:s3/bucket:Bucket::first","type":"aws:s3/bucket:Bucket","id":"first-id"}]}}"#,
    );
    assert!(first.is_ok());
    let Ok(first) = first else {
        return;
    };
    assert_eq!(first.resources().len(), 1);
    assert_eq!(
        first.by_urn(FIRST_URN).map(|resource| resource.id()),
        Some(Some("first-id"))
    );

    let invalid = parse_pulumi_export(
        br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::aws:s3/bucket:Bucket::valid","type":"aws:s3/bucket:Bucket","id":"unpublished-id"},{"urn":"invalid-urn","type":"aws:s3/bucket:Bucket","id":"invalid-id"}]}}"#,
    );
    assert_eq!(invalid, Err(PulumiError::InvalidUrn));
    kani::cover!(
        invalid.is_err(),
        "malformed export rejected after valid parse"
    );

    let recovered = parse_pulumi_export(
        br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::aws:s3/bucket:Bucket::recovered","type":"aws:s3/bucket:Bucket","id":"recovered-id"}]}}"#,
    );
    assert!(recovered.is_ok());
    let Ok(recovered) = recovered else {
        return;
    };
    assert_eq!(recovered.resources().len(), 1);
    assert_eq!(
        recovered.stack().map(|stack| stack.as_str()),
        Some("dev::proj")
    );
    assert!(recovered.by_urn(FIRST_URN).is_none());
    assert_eq!(
        recovered
            .by_urn(RECOVERED_URN)
            .map(|resource| resource.id()),
        Some(Some("recovered-id"))
    );
    assert_eq!(first.resources().len(), 1);
    assert_eq!(
        first.by_urn(FIRST_URN).map(|resource| resource.id()),
        Some(Some("first-id"))
    );
    kani::cover!(
        first.by_urn(FIRST_URN).map(|resource| resource.id()) == Some(Some("first-id")),
        "prior successful parsed export remains unchanged"
    );
    kani::cover!(invalid == Err(PulumiError::InvalidUrn));
    kani::cover!(recovered.by_urn(RECOVERED_URN).is_some());
}

#[kani::proof]
#[kani::unwind(320)]
fn production_parser_keeps_valid_result_when_later_export_is_malformed() {
    const OLD_URN: &str = "urn:pulumi:prod::proj::aws:s3/bucket:Bucket::b";
    const NEXT_URN: &str = "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::c";
    const REPAIRED_URN: &str = "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::d";
    let accepted = parse_pulumi_export(
        br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:prod::proj::aws:s3/bucket:Bucket::b","type":"aws:s3/bucket:Bucket","id":"bucket-1"}]}}"#,
    );
    assert!(accepted.is_ok());
    let Ok(accepted) = accepted else {
        return;
    };
    let mut later = *br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::aws:s3/bucket:Bucket::c","type":"aws:s3/bucket:Bucket","id":"bucket-2"},{"urn":"urn:pulumi:dev::proj::aws:s3/bucket:Bucket::d","type":"aws:s3/bucket:Bucket","id":"bucket-3"}]}}"#;
    let (tail_len, defect, expected) = if kani::any::<bool>() {
        (
            br#":d","type":"aws:s3/bucket:Bucket","id":"bucket-3"}]}}"#.len(),
            b'-',
            PulumiError::InvalidUrn,
        )
    } else {
        (
            br#"Bucket","id":"bucket-3"}]}}"#.len(),
            b'X',
            PulumiError::InvalidType,
        )
    };
    let offset = later.len() - tail_len;
    let original = later[offset];
    later[offset] = defect;
    let rejected = parse_pulumi_export(&later);
    assert_eq!(rejected, Err(expected));
    assert!(
        rejected
            .iter()
            .flat_map(|export| export.declarations())
            .next()
            .is_none()
    );
    assert_eq!(
        accepted.by_urn(OLD_URN).and_then(|resource| resource.id()),
        Some("bucket-1")
    );
    kani::cover!(
        rejected == Err(PulumiError::InvalidUrn),
        "malformed later URN rejected"
    );
    kani::cover!(
        rejected == Err(PulumiError::InvalidType),
        "later type mismatch rejected"
    );

    later[offset] = original;
    let recovered = parse_pulumi_export(&later);
    assert!(recovered.is_ok());
    let Ok(recovered) = recovered else {
        return;
    };
    assert_eq!(
        recovered.stack().map(|stack| stack.as_str()),
        Some("dev::proj")
    );
    assert!(recovered.by_urn(OLD_URN).is_none());
    let mut declarations = recovered.declarations();
    for (urn, id) in [(NEXT_URN, "bucket-2"), (REPAIRED_URN, "bucket-3")] {
        let declaration = declarations.next();
        assert_eq!(
            declaration.map(|row| (row.urn().key(), row.resource_type(), row.id())),
            Some((urn, "aws:s3/bucket:Bucket", Some(id)))
        );
        assert_eq!(recovered.by_urn(urn), declaration);
    }
    assert!(declarations.next().is_none());
    kani::cover!(
        recovered.by_urn(REPAIRED_URN).is_some(),
        "repaired export published"
    );
}

fn live_provider_id_fixtures(
    nested: bool,
    provider_first: bool,
) -> (&'static [u8], &'static [u8], &'static str, &'static str) {
    macro_rules! export {
        ($urn:literal, $id:literal, $before:expr, $after:expr) => {
            concat!(
                r#"{"version":3,"deployment":{"resources":["#,
                $before,
                r#"{"urn":"urn:pulumi:s::p::aws::Topic::r","type":"aws::Topic","provider":""#,
                $urn,
                "::",
                $id,
                r#""}"#,
                $after,
                "]}}",
            )
            .as_bytes()
        };
    }
    macro_rules! fixtures {
        ($urn:literal, $rows:expr) => {{
            let (valid, wrong) = if provider_first {
                (
                    export!($urn, "id", concat!($rows, ","), ""),
                    export!($urn, "ix", concat!($rows, ","), ""),
                )
            } else {
                (
                    export!($urn, "id", "", concat!(",", $rows)),
                    export!($urn, "ix", "", concat!(",", $rows)),
                )
            };
            (valid, wrong, $urn, concat!($urn, "::id"))
        }};
    }

    if nested {
        fixtures!(
            "urn:pulumi:s::p::Group$pulumi:providers:aws::p",
            concat!(
                r#"{"urn":"urn:pulumi:s::p::Group$pulumi:providers:aws::p","type":"pulumi:providers:aws","id":"id","parent":"urn:pulumi:s::p::Group::g"},"#,
                r#"{"urn":"urn:pulumi:s::p::Group::g","type":"Group","custom":false}"#,
            )
        )
    } else {
        fixtures!(
            "urn:pulumi:s::p::pulumi:providers:aws::p",
            r#"{"urn":"urn:pulumi:s::p::pulumi:providers:aws::p","type":"pulumi:providers:aws","id":"id"}"#
        )
    }
}

#[kani::proof]
#[kani::unwind(128)]
fn production_parser_rejects_wrong_live_provider_id_and_recovers() {
    const CONSUMER: &str = "urn:pulumi:s::p::aws::Topic::r";
    let nested: bool = kani::any();
    let provider_first: bool = kani::any();
    let (valid, wrong, provider_urn, reference) = live_provider_id_fixtures(nested, provider_first);

    let accepted = parse_pulumi_export(valid);
    assert!(accepted.is_ok());
    let Ok(accepted) = accepted else {
        return;
    };
    assert_eq!(accepted.stack().map(|stack| stack.as_str()), Some("s::p"));
    assert_eq!(accepted.declarations().count(), if nested { 3 } else { 2 });
    assert_eq!(
        accepted
            .by_urn(provider_urn)
            .map(|row| (row.resource_type(), row.id())),
        Some(("pulumi:providers:aws", Some("id")))
    );
    let binding = accepted.by_urn(CONSUMER).map(|row| {
        (
            row.resource_type(),
            row.provider().map(PulumiProviderReference::as_str),
        )
    });
    assert_eq!(binding, Some(("aws::Topic", Some(reference))));

    let rejected = parse_pulumi_export(wrong);
    assert_eq!(rejected, Err(PulumiError::InvalidProvider));
    assert!(
        rejected
            .iter()
            .flat_map(|export| export.declarations())
            .next()
            .is_none()
    );

    let recovered = parse_pulumi_export(valid);
    assert_eq!(recovered.as_ref(), Ok(&accepted));
    let completed = binding == Some(("aws::Topic", Some(reference)))
        && rejected == Err(PulumiError::InvalidProvider)
        && recovered.as_ref() == Ok(&accepted);
    kani::cover!(
        completed && !nested && provider_first,
        "root provider first"
    );
    kani::cover!(
        completed && !nested && !provider_first,
        "root consumer first"
    );
    kani::cover!(
        completed && nested && provider_first,
        "nested provider first"
    );
    kani::cover!(
        completed && nested && !provider_first,
        "nested consumer first"
    );
}

#[kani::proof]
#[kani::unwind(24)]
fn production_parser_rejects_missing_resources() {
    let parsed = parse_pulumi_export(br#"{"version":3,"deployment":{}}"#);
    let absent_deployment = parse_pulumi_export(br#"{"version":3}"#);
    assert!(absent_deployment.is_err());
    kani::cover!(absent_deployment.is_err(), "absent deployment rejected");
    assert!(parsed == Err(PulumiError::MissingResources));
    kani::cover!(
        parsed == Err(PulumiError::MissingResources),
        "missing resources rejected"
    );
}

#[kani::proof]
#[kani::unwind(24)]
fn production_parser_rejects_non_object_metadata() {
    let parsed =
        parse_pulumi_export(br#"{"version":3,"deployment":{"resources":[],"metadata":[]}}"#);
    assert!(parsed == Err(PulumiError::MalformedExport));
    kani::cover!(
        parsed == Err(PulumiError::MalformedExport),
        "non-object metadata rejected"
    );
    assert!(
        parse_pulumi_export(br#"{"version":3,"deployment":{"resources":[],"metadata":null}}"#,)
            .is_ok()
    );
    assert!(
        parse_pulumi_export(br#"{"version":3,"deployment":{"resources":[],"metadata":{}}}"#,)
            .is_ok()
    );
}

#[kani::proof]
#[kani::unwind(24)]
fn production_parser_rejects_bounded_malformed_manifest() {
    assert_eq!(
        parse_pulumi_export(br#"{"version":3,"deployment":{"manifest":{},"resources":[]}}"#),
        Err(PulumiError::MalformedExport)
    );
    let parsed = parse_pulumi_export(
        br#"{"version":3,"deployment":{"manifest":{"time":"not-a-date","magic":"","version":"v3.0.0"}}}"#,
    );
    assert!(parsed == Err(PulumiError::MalformedExport));
    kani::cover!(
        parsed == Err(PulumiError::MalformedExport),
        "malformed manifest rejected"
    );
}

#[kani::proof]
#[kani::unwind(32)]
fn production_parser_rejects_bounded_pending_replacement() {
    let parsed = parse_pulumi_export(
        br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::aws:s3/bucket:Bucket::b","type":"aws:s3/bucket:Bucket","pendingReplacement":true,"id":"old"}]}}"#,
    );
    assert!(parsed == Err(PulumiError::IncompleteExport));
    kani::cover!(
        parsed == Err(PulumiError::IncompleteExport),
        "pending replacement rejected"
    );
}

#[kani::proof]
#[kani::unwind(64)]
fn typed_urn_admits_valid_and_preserves_key() {
    let raw_urn = "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::access logs::daily";
    let parsed = PulumiUrn::parse(raw_urn);
    assert!(parsed.is_ok());
    if let Ok(urn) = &parsed {
        assert!(urn.as_str() == raw_urn);
        assert!(urn.key() == raw_urn);
    }
    kani::cover!(parsed.is_ok(), "well-formed typed URN admitted");
}

#[kani::proof]
#[kani::unwind(64)]
fn typed_urn_rejects_missing_name() {
    let raw_urn = "urn:pulumi:dev::proj::aws:s3/bucket:Bucket";
    let parsed = PulumiUrn::parse(raw_urn);
    assert!(parsed == Err(PulumiError::InvalidUrn));
    kani::cover!(
        parsed == Err(PulumiError::InvalidUrn),
        "typed URN without a name rejected"
    );
}

#[kani::proof]
#[kani::unwind(64)]
fn provider_reference_rejects_bare_urn() {
    let raw = "urn:pulumi:dev::proj::pulumi:providers:aws::default";
    let rejected = PulumiProviderReference::parse(raw);
    assert_eq!(rejected, Err(PulumiError::InvalidProvider));
    kani::cover!(
        rejected.is_err(),
        "provider reference without final ID rejected"
    );
}

#[kani::proof]
#[kani::unwind(96)]
fn provider_reference_admits_uuid_suffix() {
    let raw =
        "urn:pulumi:dev::proj::pulumi:providers:aws::default::9c230ca8-6029-4ab1-b1c9-bc18cd8fa214";
    let admitted = provider_reference_stack(raw);
    assert!(admitted == Some(("dev", "proj")));
    let parsed = PulumiProviderReference::parse(raw);
    assert_eq!(
        parsed.as_ref().map(PulumiProviderReference::as_str),
        Ok(raw)
    );
    kani::cover!(parsed.is_ok(), "UUID-suffixed provider reference admitted");
}

#[kani::proof]
#[kani::unwind(4864)]
fn provider_reference_enforces_base_and_suffix_limits_independently() {
    const PREFIX: &[u8] = b"urn:pulumi:dev::proj::pulumi:providers:";
    const SHORT_BASE_AND_SEPARATOR: &[u8] =
        b"urn:pulumi:dev::proj::pulumi:providers:aws::default::";
    static AT_LIMIT_BYTES: [u8; 512 + 2 + 4096] = {
        let mut bytes = [b'x'; 512 + 2 + 4096];
        let (base, separator_and_id) = bytes.split_at_mut(512);
        base.copy_from_slice(&padded_fixture::<512>(PREFIX, b"::default"));
        separator_and_id.split_at_mut(3).0.copy_from_slice(b":: ");
        bytes
    };
    static OVER_BASE_BYTES: [u8; 513 + 2 + 1] = padded_fixture(PREFIX, b"::default::x");
    static OVER_SUFFIX_BYTES: [u8; SHORT_BASE_AND_SEPARATOR.len() + 4097] =
        padded_fixture(SHORT_BASE_AND_SEPARATOR, b"");
    static AT_LIMIT: &str = fixture_text(&AT_LIMIT_BYTES);
    static OVER_BASE: &str = fixture_text(&OVER_BASE_BYTES);
    static OVER_SUFFIX: &str = fixture_text(&OVER_SUFFIX_BYTES);

    let accepted = PulumiProviderReference::parse(AT_LIMIT);
    assert_eq!(
        accepted.as_ref().map(PulumiProviderReference::as_str),
        Ok(AT_LIMIT)
    );
    kani::cover!(
        accepted.is_ok(),
        "512-byte base and 4096-byte control-free suffix accepted"
    );

    let over_base = PulumiProviderReference::parse(OVER_BASE);
    assert_eq!(over_base, Err(PulumiError::InvalidProvider));
    kani::cover!(
        over_base.is_err(),
        "513-byte base with short suffix rejected"
    );

    let over_suffix = PulumiProviderReference::parse(OVER_SUFFIX);
    assert_eq!(over_suffix, Err(PulumiError::InvalidProvider));
    kani::cover!(
        over_suffix.is_err(),
        "4097-byte suffix with short base rejected"
    );
}

#[kani::proof]
#[kani::unwind(64)]
fn provider_reference_rejects_non_provider_resource() {
    let rejected = PulumiProviderReference::parse(
        "urn:pulumi:dev::proj::aws:s3/bucket:Bucket::b::provider-id",
    );
    assert_eq!(rejected, Err(PulumiError::InvalidProvider));
    kani::cover!(
        rejected.is_err(),
        "non-provider resource reference rejected"
    );
}

#[kani::proof]
#[kani::unwind(64)]
fn provider_reference_rejects_empty_suffix() {
    let rejected =
        PulumiProviderReference::parse("urn:pulumi:dev::proj::pulumi:providers:aws::default::");
    assert_eq!(rejected, Err(PulumiError::InvalidProvider));
    kani::cover!(rejected.is_err(), "empty provider suffix rejected");
}

#[kani::proof]
#[kani::unwind(64)]
fn provider_reference_preserves_other_stack_identity() {
    let admitted = provider_reference_stack(
        "urn:pulumi:prod::proj::pulumi:providers:aws::default::provider-id",
    );
    assert!(admitted == Some(("prod", "proj")));
    kani::cover!(
        admitted == Some(("prod", "proj")),
        "other stack provider reference retained for stack check"
    );
}

#[kani::proof]
fn version_and_schema_decisions() {
    let array: bool = kani::any();
    let manifest_present: bool = kani::any();
    let manifest_valid: bool = kani::any();
    let resources_omitted: bool = kani::any();
    let manifest = decision::manifest_admitted(manifest_present, manifest_valid);
    let resources = decision::resources_admitted(array, manifest, resources_omitted);
    assert_eq!(
        resources,
        array || (manifest_present && manifest_valid && resources_omitted)
    );
    kani::cover!(
        resources && !array,
        "validated manifest allows omitted resources"
    );
    kani::cover!(
        manifest_present && !manifest_valid && !resources,
        "invalid manifest rejects omission"
    );
    kani::cover!(
        !manifest_present && resources_omitted && !resources,
        "missing manifest rejects omission"
    );
    let version: i64 = kani::any();
    let supported = decision::version_supported(version);
    assert_eq!(supported, version == 3 || version == 4);
    kani::cover!(supported);
    kani::cover!(version == 2);
    kani::cover!(version == 4, "v4 schema supported");
    kani::cover!(version == i64::MIN);

    let deployment_is_object: bool = kani::any();
    let resources_is_array: bool = kani::any();
    let resources_are_omitted: bool = kani::any();
    let deployment_is_null: bool = kani::any();
    let present: bool = kani::any();
    let manifest_ok: bool = kani::any();
    let admitted = decision::export_schema_admitted(
        supported,
        decision::deployment_admitted(present, deployment_is_object, deployment_is_null),
        deployment_is_null,
        decision::resources_admitted(resources_is_array, manifest_ok, resources_are_omitted),
    );
    assert_eq!(
        admitted,
        matches!(version, 3 | 4)
            && present
            && (deployment_is_null
                || (deployment_is_object
                    && (resources_is_array || (resources_are_omitted && manifest_ok))))
    );
    kani::cover!(
        admitted && deployment_is_null && !deployment_is_object,
        "new stack admitted"
    );
    kani::cover!(
        admitted && !deployment_is_null && !resources_is_array && resources_are_omitted,
        "omitted resources admitted"
    );
    kani::cover!(admitted && resources_is_array, "resources array admitted");
    kani::cover!(
        supported && !present && !admitted,
        "missing deployment rejected"
    );
    kani::cover!(
        !supported && deployment_is_object && resources_is_array,
        "unsupported version rejected"
    );
}

#[kani::proof]
fn deployment_and_metadata_decisions() {
    let deployment_present: bool = kani::any();
    let deployment_is_object: bool = kani::any();
    let deployment_is_null: bool = kani::any();
    let deployment_admitted =
        decision::deployment_admitted(deployment_present, deployment_is_object, deployment_is_null);
    assert_eq!(
        deployment_admitted,
        deployment_present && (deployment_is_object || deployment_is_null)
    );
    kani::cover!(
        deployment_admitted && deployment_is_null,
        "null deployment admitted"
    );
    kani::cover!(
        !deployment_present && !deployment_admitted,
        "absent deployment rejected"
    );
    let metadata_present: bool = kani::any();
    let metadata_is_object: bool = kani::any();
    let metadata_is_null: bool = kani::any();
    let metadata_admitted =
        decision::metadata_admitted(metadata_present, metadata_is_object, metadata_is_null);
    assert_eq!(
        metadata_admitted,
        !metadata_present || metadata_is_object || metadata_is_null
    );
    kani::cover!(
        metadata_present && !metadata_is_object && !metadata_is_null && !metadata_admitted,
        "invalid metadata rejected"
    );
}

#[kani::proof]
#[kani::unwind(16)]
fn custom_type_requires_a_package_and_member_but_allows_empty_module() {
    let case: u8 = kani::any();
    let token = match case {
        0 => "a:m:T",
        1 => "a::T",
        2 => "a:m",
        3 => "a:2:T",
        4 => ":m:T",
        5 => "a:m:",
        6 => "a:m:T:x",
        _ => "a: :T",
    };
    let accepted = super::valid_custom_type(token);
    assert_eq!(accepted, case <= 1);
    kani::cover!(accepted && case == 0, "qualified resource type");
    kani::cover!(accepted && case == 1, "empty module");
    kani::cover!(!accepted && case == 2, "missing separator");
    kani::cover!(!accepted && case == 3, "digit-leading module");
    kani::cover!(!accepted && case == 6, "extra field");
}

#[kani::proof]
#[kani::unwind(16)]
fn typed_publication_decision_exhausts_bounded_cases() {
    use decision::UrnPublication;

    let first_seen: bool = kani::any();
    let second_seen: bool = kani::any();
    let first_source: usize = kani::any();
    let second_source: usize = kani::any();
    let keys = [
        (if first_seen { "wanted" } else { "other-a" }, first_source),
        (
            if second_seen { "wanted" } else { "other-b" },
            second_source,
        ),
    ];
    let publication = decision::urn_publication_index(&keys, "wanted");
    let expected = match (first_seen, second_seen) {
        (false, false) => UrnPublication::Missing,
        (true, false) => UrnPublication::Unique(first_source),
        (false, true) => UrnPublication::Unique(second_source),
        (true, true) => UrnPublication::Duplicate,
    };
    assert_eq!(publication, expected);
    kani::cover!(
        publication == UrnPublication::Missing,
        "missing key rejected"
    );
    kani::cover!(
        first_seen && !second_seen && publication == UrnPublication::Unique(0),
        "zero source index preserved"
    );
    kani::cover!(
        !first_seen && second_seen && publication == UrnPublication::Unique(usize::MAX),
        "non-positional source index preserved"
    );
    kani::cover!(
        publication == UrnPublication::Duplicate,
        "duplicate key rejected"
    );
}

#[kani::proof]
#[kani::unwind(16)]
fn key_run_validates_the_indexed_source_row() {
    let target_deleting: bool = kani::any();
    let rows = [
        super::ParsedResource {
            urn: "other",
            resource_type: "Group",
            id: None,
            provider: None,
            deleting: !target_deleting,
        },
        super::ParsedResource {
            urn: "wanted",
            resource_type: "Group",
            id: None,
            provider: None,
            deleting: target_deleting,
        },
    ];
    let indexed = super::index_resource_rows(&rows);
    assert!(indexed.is_ok());
    let Ok(keys) = indexed else {
        return;
    };
    let result = super::validate_key_run(&rows, &keys[1..], "wanted");
    let expected = if target_deleting {
        Err(PulumiError::IncompleteExport)
    } else {
        Ok(())
    };
    assert_eq!(result, expected);
    kani::cover!(result.is_ok(), "indexed live source admitted");
    kani::cover!(
        result == Err(PulumiError::IncompleteExport),
        "indexed deleted source rejected"
    );
}

fn urn_and_component_decisions() {
    let nonempty: bool = kani::any();
    let bounded: bool = kani::any();
    let clean: bool = kani::any();
    let segment = decision::segment_admitted(nonempty, bounded, clean);
    assert_eq!(segment, nonempty && bounded && clean);
    kani::cover!(segment, "valid segment admitted");
    kani::cover!(!nonempty, "empty segment rejected");
    kani::cover!(!bounded, "overlong segment rejected");
    kani::cover!(!clean, "dirty segment rejected");

    let has_prefix: bool = kani::any();
    let segment_count_ok: bool = kani::any();
    let components_admitted: bool = kani::any();
    let urn = decision::urn_admitted(
        bounded,
        clean,
        has_prefix,
        segment_count_ok,
        components_admitted,
    );
    assert_eq!(
        urn,
        bounded && clean && has_prefix && segment_count_ok && components_admitted
    );
    kani::cover!(urn, "valid URN admitted");
    kani::cover!(!has_prefix, "missing URN prefix rejected");
    kani::cover!(!components_admitted, "invalid URN component rejected");
}

#[kani::proof]
fn provider_reference_and_optional_identity_decisions() {
    let base_urn_admitted: bool = kani::any();
    let provider_type_admitted: bool = kani::any();
    let suffix_admitted: bool = kani::any();
    let provider = decision::provider_reference_admitted(
        base_urn_admitted,
        provider_type_admitted,
        suffix_admitted,
    );
    assert_eq!(
        provider,
        base_urn_admitted && provider_type_admitted && suffix_admitted
    );
    kani::cover!(provider, "all provider admission predicates true");
    kani::cover!(!base_urn_admitted, "provider base URN rejected");
    kani::cover!(!provider_type_admitted, "non-provider type rejected");
    kani::cover!(!suffix_admitted, "malformed provider suffix rejected");

    let present: bool = kani::any();
    let is_string: bool = kani::any();
    let nonempty: bool = kani::any();
    let bounded: bool = kani::any();
    let clean: bool = kani::any();
    let optional_id = decision::optional_id_admitted(present, is_string, nonempty, bounded, clean);
    assert_eq!(
        optional_id,
        !present || (is_string && nonempty && bounded && clean)
    );
    kani::cover!(!present, "absent optional id admitted");
    kani::cover!(optional_id && present, "present optional id admitted");
    kani::cover!(present && !is_string, "non-string optional id rejected");
    kani::cover!(
        present && is_string && !nonempty,
        "empty optional id rejected"
    );

    let has_identity: bool = kani::any();
    let same_identity: bool = kani::any();
    let stack = decision::stack_identity_admitted(has_identity, same_identity);
    assert_eq!(stack, !has_identity || same_identity);
    kani::cover!(!has_identity, "first stack identity admitted");
    kani::cover!(has_identity && same_identity, "matching stack admitted");
    kani::cover!(has_identity && !same_identity, "different stack rejected");
}
