use super::*;
use crate::record::{Key, Record, Value};
use std::collections::BTreeMap;
use std::sync::Arc;
type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn record(text: &str, secret: &str) -> Result<Record, RecordError> {
    Record::encode(&Value::Map(BTreeMap::from([
        (Key::Field(FieldId::new(1)?), Value::Text(text.to_owned())),
        (Key::Field(FieldId::new(2)?), Value::Text(secret.to_owned())),
    ])))
}
fn projection() -> Result<ContextProjectionPlan, RecordError> {
    let path = vec![FieldId::new(1)?].into_boxed_slice();
    Ok(ContextProjectionPlan {
        selected: vec![path.clone()].into_boxed_slice(),
        response: vec![path.clone()].into_boxed_slice(),
        request: vec![path].into_boxed_slice(),
    })
}

fn legacy_tree_encode(context: &DiscoveryContext) -> TestResult<Vec<u8>> {
    let mut frames = [None; MAX_DISCOVERY_FRAMES];
    context.fill_ordered_frames(&mut frames);
    let inner_frames = frames
        .iter()
        .take(context.depth)
        .flatten()
        .map(|frame| {
            let mut fields = BTreeMap::from([
                (
                    Key::Field(FieldId::new(1)?),
                    Value::Text(frame.service.as_str().to_owned()),
                ),
                (
                    Key::Field(FieldId::new(2)?),
                    Value::Text(frame.operation.as_str().to_owned()),
                ),
                (
                    Key::Field(FieldId::new(3)?),
                    Value::Int(i64::from(frame.ordinal)),
                ),
                (
                    Key::Field(FieldId::new(4)?),
                    Value::Bytes(frame.selected.as_bytes().to_vec()),
                ),
                (
                    Key::Field(FieldId::new(5)?),
                    Value::Bytes(frame.response.as_bytes().to_vec()),
                ),
                (
                    Key::Field(FieldId::new(6)?),
                    Value::Bytes(frame.request.as_bytes().to_vec()),
                ),
            ]);
            if let Some(branch) = &frame.branch {
                fields.insert(
                    Key::Field(FieldId::new(7)?),
                    Value::Text(branch.to_string()),
                );
            }
            Ok::<_, Box<dyn std::error::Error>>(Value::Map(fields))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let root = Value::Map(BTreeMap::from([
        (Key::Field(FieldId::new(1)?), Value::Int(1)),
        (Key::Field(FieldId::new(2)?), Value::List(inner_frames)),
    ]));
    Ok(Record::encode(&root)?.into_bytes())
}

#[test]
fn direct_context_encoder_matches_the_previous_canonical_value_tree() -> TestResult {
    let row = record("row", "secret")?;
    let first = DiscoveryFrame::project(
        &DiscoveryFrameIdentity {
            service: ServiceId::parse("transfer")?,
            operation: OperationId::parse("ListServers")?,
            ordinal: 23,
            branch: None,
        },
        &projection()?,
        &row,
        &record("response", "secret")?,
        &record("request", "secret")?,
    )?;
    let second = first.clone().with_branch(Some("branch_2"))?;
    let context = DiscoveryContext::empty().push(first)?.push(second)?;
    assert_eq!(context.encode()?, legacy_tree_encode(&context)?);
    Ok(())
}

#[test]
fn cached_page_projection_matches_individual_frames() -> TestResult {
    let plan = projection()?;
    let first_row = record("one", "secret")?;
    let second_row = record("two", "secret")?;
    let rows = [(0, &first_row), (1, &second_row)];
    let response = record("response", "secret")?;
    let request = record("request", "secret")?;
    let service = ServiceId::parse("transfer")?;
    let operation = OperationId::parse("ListAccesses")?;
    let expected = rows
        .iter()
        .map(|(ordinal, row)| {
            DiscoveryFrame::project(
                &DiscoveryFrameIdentity {
                    service: service.clone(),
                    operation: operation.clone(),
                    ordinal: *ordinal,
                    branch: None,
                },
                &plan,
                *row,
                &response,
                &request,
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    let (first, cache) = DiscoveryFrame::project_first(
        &DiscoveryFrameIdentity {
            service: service.clone(),
            operation: operation.clone(),
            ordinal: 0,
            branch: None,
        },
        &plan,
        &first_row,
        &response,
        &request,
    )?;
    let second = DiscoveryFrame::project_with(
        &DiscoveryFrameIdentity {
            service,
            operation,
            ordinal: 1,
            branch: None,
        },
        &plan,
        &second_row,
        &cache,
    )?;
    assert!(Arc::ptr_eq(&first.response, &cache.response));
    assert!(Arc::ptr_eq(&first.request, &cache.request));
    assert!(Arc::ptr_eq(&second.response, &cache.response));
    assert!(Arc::ptr_eq(&second.request, &cache.request));
    let actual = vec![first, second];
    assert_eq!(actual, expected);
    Ok(())
}

#[test]
fn durable_restart_preserves_correlated_namespaces_and_all_ancestors() -> TestResult {
    let first = DiscoveryFrame::project(
        &DiscoveryFrameIdentity {
            service: ServiceId::parse("transfer")?,
            operation: OperationId::parse("ListServers")?,
            ordinal: 0,
            branch: None,
        },
        &projection()?,
        &record("server", "SECRET_SELECTED")?,
        &record("response-server", "SECRET_RESPONSE")?,
        &record("request-server", "SECRET_REQUEST")?,
    )?;
    let context = DiscoveryContext::empty().push(first)?;
    let second = DiscoveryFrame::project(
        &DiscoveryFrameIdentity {
            service: ServiceId::parse("transfer")?,
            operation: OperationId::parse("ListUsers")?,
            ordinal: 3,
            branch: None,
        },
        &projection()?,
        &record("user", "SECRET_USER")?,
        &record("response-user", "SECRET_USER_RESPONSE")?,
        &record("request-user", "SECRET_USER_REQUEST")?,
    )?;
    let resolved_context = context.push(second)?;
    let bytes = resolved_context.encode()?;
    let reopened = DiscoveryContext::decode(&bytes)?;
    assert_eq!(resolved_context, reopened);
    assert!(!bytes.windows(6).any(|window| window == b"SECRET"));
    let path = [FieldId::new(1)?];
    assert!(matches!(
        reopened.value(&DiscoveryValueQuery {
            service: "transfer",
            operation: "ListServers",
            branch: None,
            source: ContextSource::SelectedItem,
            path: &path,
        })?,
        Some(ValueRef::Text("server"))
    ));
    assert!(matches!(
        reopened.value(&DiscoveryValueQuery {
            service: "transfer",
            operation: "ListUsers",
            branch: None,
            source: ContextSource::Response,
            path: &path,
        })?,
        Some(ValueRef::Text("response-user"))
    ));
    assert!(matches!(
        reopened.value(&DiscoveryValueQuery {
            service: "transfer",
            operation: "ListUsers",
            branch: None,
            source: ContextSource::Request,
            path: &path,
        })?,
        Some(ValueRef::Text("request-user"))
    ));
    assert!(
        reopened
            .value(&DiscoveryValueQuery {
                service: "transfer",
                operation: "ListUsers",
                branch: None,
                source: ContextSource::SelectedItem,
                path: &[FieldId::new(2)?],
            })?
            .is_none()
    );
    Ok(())
}

#[test]
fn sibling_contexts_share_their_immutable_ancestor_prefix() -> TestResult {
    let plan = projection()?;
    let request = record("request", "")?;
    let response = record("response", "")?;
    let ancestor = DiscoveryContext::empty().push(DiscoveryFrame::project(
        &DiscoveryFrameIdentity {
            service: ServiceId::parse("transfer")?,
            operation: OperationId::parse("ListServers")?,
            ordinal: 0,
            branch: None,
        },
        &plan,
        &record("server", "")?,
        &response,
        &request,
    )?)?;
    let make_sibling = |ordinal, name| -> Result<DiscoveryContext, ContextError> {
        let frame = DiscoveryFrame::project(
            &DiscoveryFrameIdentity {
                service: ServiceId::parse("transfer")?,
                operation: OperationId::parse("ListUsers")?,
                ordinal,
                branch: None,
            },
            &plan,
            &record(name, "")?,
            &response,
            &request,
        )?;
        ancestor.push(frame)
    };
    let first = make_sibling(1, "first")?;
    let second = make_sibling(2, "second")?;
    let first_prefix = first.tail.as_ref().and_then(|tail| tail.previous.as_ref());
    let second_prefix = second.tail.as_ref().and_then(|tail| tail.previous.as_ref());
    assert!(
        matches!((first_prefix, second_prefix), (Some(left), Some(right)) if Arc::ptr_eq(left, right))
    );
    assert_eq!(first.encode()?.len(), first.encoded_len()?);
    assert_eq!(second.encode()?.len(), second.encoded_len()?);
    assert_eq!(DiscoveryContext::decode(&first.encode()?)?, first);
    assert_eq!(DiscoveryContext::decode(&second.encode()?)?, second);
    Ok(())
}

#[test]
fn branch_discriminator_distinguishes_equal_selected_rows_by_parent_and_ordinal() -> TestResult {
    let make = |ordinal, parent| -> Result<DiscoveryContext, ContextError> {
        DiscoveryContext::empty().push(DiscoveryFrame::project(
            &DiscoveryFrameIdentity {
                service: ServiceId::parse("transfer")?,
                operation: OperationId::parse("ListUsers")?,
                ordinal,
                branch: None,
            },
            &projection()?,
            &record("same-user", "")?,
            &record(parent, "")?,
            &record("request", "")?,
        )?)
    };
    assert_ne!(
        make(0, "server-a")?.discriminator()?,
        make(0, "server-b")?.discriminator()?
    );
    assert_ne!(
        make(0, "server-a")?.discriminator()?,
        make(1, "server-a")?.discriminator()?
    );
    let context = make(7, "server-c")?;
    let (encoded, digest) = context.encode_with_discriminator()?;
    assert_eq!(encoded, context.encode()?);
    assert_eq!(digest, context.discriminator()?);
    assert_eq!(DiscoveryContext::decode(&encoded)?, context);
    Ok(())
}

#[test]
fn context_rejects_depth_and_encoded_byte_overflow() -> TestResult {
    let row = record("a", "")?;
    let frame = DiscoveryFrame::project(
        &DiscoveryFrameIdentity {
            service: ServiceId::parse("transfer")?,
            operation: OperationId::parse("ListUsers")?,
            ordinal: 0,
            branch: None,
        },
        &projection()?,
        &row,
        &row,
        &row,
    )?;
    let context = (0..MAX_DISCOVERY_FRAMES).try_fold(DiscoveryContext::empty(), |context, _| {
        context.push(frame.clone())
    })?;
    assert!(matches!(context.push(frame), Err(ContextError::Bounds)));
    assert!(matches!(
        DiscoveryContext::decode(&vec![0; MAX_DISCOVERY_CONTEXT_BYTES.saturating_add(1)]),
        Err(ContextError::Bounds)
    ));
    Ok(())
}

#[test]
fn nonallocating_wire_size_matches_canonical_encoding_across_header_boundaries() -> TestResult {
    assert_eq!(
        DiscoveryContext::empty().encoded_len()?,
        DiscoveryContext::empty().encode()?.len()
    );
    for length in [0, 23, 24, 255, 256, 65_535, 65_536] {
        let row = record(&"x".repeat(length), "")?;
        for ordinal in [0, 23, 24, 255, 256, 65_535, 65_536, u32::MAX] {
            let frame = DiscoveryFrame::project(
                &DiscoveryFrameIdentity {
                    service: ServiceId::parse("transfer")?,
                    operation: OperationId::parse("ListUsers")?,
                    ordinal,
                    branch: None,
                },
                &projection()?,
                &row,
                &row,
                &row,
            )?;
            let context = DiscoveryContext::empty();
            let predicted = context.pushed_encoded_len(&frame)?;
            let resolved_context = context.push(frame)?;
            assert_eq!(predicted, resolved_context.encode()?.len());
            assert_eq!(predicted, resolved_context.encoded_len()?);
        }
    }
    let row = record("small", "")?;
    let frame = DiscoveryFrame::project(
        &DiscoveryFrameIdentity {
            service: ServiceId::parse("transfer")?,
            operation: OperationId::parse("ListUsers")?,
            ordinal: 0,
            branch: None,
        },
        &projection()?,
        &row,
        &row,
        &row,
    )?;
    let mut context = DiscoveryContext::empty();
    for _ in 0..MAX_DISCOVERY_FRAMES {
        let predicted = context.pushed_encoded_len(&frame)?;
        context = context.push(frame.clone())?;
        assert_eq!(predicted, context.encode()?.len());
    }
    Ok(())
}

#[test]
fn given_same_operation_stages_when_context_reopens_then_stage_lookup_never_uses_another_stage()
-> TestResult {
    let frame = |branch, selected, response, request| -> Result<DiscoveryFrame, ContextError> {
        DiscoveryFrame::project(
            &DiscoveryFrameIdentity {
                service: ServiceId::parse("proton")?,
                operation: OperationId::parse("ListTemplateVersions")?,
                ordinal: 0,
                branch: Some(branch),
            },
            &projection()?,
            &record(selected, "SECRET")?,
            &record(response, "SECRET")?,
            &record(request, "SECRET")?,
        )
    };
    let major = frame("majors", "major", "major-response", "major-request")?;
    let minor = frame("minors", "minor", "minor-response", "minor-request")?;
    let context = DiscoveryContext::empty().push(major)?.push(minor)?;
    let encoded = context.encode()?;
    assert_eq!(context.encoded_len()?, encoded.len());
    let reopened = DiscoveryContext::decode(&encoded)?;
    assert_eq!(reopened, context);
    let path = [FieldId::new(1)?];
    for (source, expected) in [
        (ContextSource::SelectedItem, "major"),
        (ContextSource::Response, "major-response"),
        (ContextSource::Request, "major-request"),
    ] {
        assert!(matches!(reopened.value(&DiscoveryValueQuery {
                service: "proton",
                operation: "ListTemplateVersions",
                branch: Some("majors"),
                source,
                path: &path,
            })?, Some(ValueRef::Text(value)) if value == expected));
        assert!(
            reopened
                .value(&DiscoveryValueQuery {
                    service: "proton",
                    operation: "ListTemplateVersions",
                    branch: Some("unknown"),
                    source,
                    path: &path,
                })?
                .is_none()
        );
        assert!(
            reopened
                .value(&DiscoveryValueQuery {
                    service: "foreign",
                    operation: "ListTemplateVersions",
                    branch: Some("majors"),
                    source,
                    path: &path,
                })?
                .is_none()
        );
    }
    assert!(
        reopened
            .value(&DiscoveryValueQuery {
                service: "proton",
                operation: "ListTemplateVersions",
                branch: None,
                source: ContextSource::SelectedItem,
                path: &path,
            })?
            .is_none()
    );
    assert_ne!(
        DiscoveryContext::empty()
            .push(frame("majors", "same", "same", "same")?)?
            .discriminator()?,
        DiscoveryContext::empty()
            .push(frame("minors", "same", "same", "same")?)?
            .discriminator()?
    );
    Ok(())
}

#[test]
fn given_bounded_stage_names_when_frames_encode_then_exact_sizes_hold_and_invalid_names_are_rejected()
-> TestResult {
    let row = record("value", "")?;
    let frame = DiscoveryFrame::project(
        &DiscoveryFrameIdentity {
            service: ServiceId::parse("proton")?,
            operation: OperationId::parse("ListTemplateVersions")?,
            ordinal: u32::MAX,
            branch: None,
        },
        &projection()?,
        &row,
        &row,
        &row,
    )?;
    for name in [
        "a".to_owned(),
        "a".repeat(23),
        "a".repeat(24),
        "a".repeat(64),
        "major_1-stage".to_owned(),
    ] {
        let frame_copy = frame.clone().with_branch(Some(&name))?;
        let empty = DiscoveryContext::empty();
        let predicted = empty.pushed_encoded_len(&frame_copy)?;
        let context = empty.push(frame_copy)?;
        assert_eq!(context.encode()?.len(), predicted);
        assert_eq!(context.encoded_len()?, predicted);
    }
    for name in [
        "".to_owned(),
        "a".repeat(65),
        "major.stage".to_owned(),
        "major/stage".to_owned(),
        "é".to_owned(),
    ] {
        assert!(matches!(
            frame.clone().with_branch(Some(&name)),
            Err(ContextError::Invalid)
        ));
    }
    Ok(())
}

#[test]
fn branch_none_query_matches_only_unbranched_frames() -> TestResult {
    let frame = DiscoveryFrame::project(
        &DiscoveryFrameIdentity {
            service: ServiceId::parse("proton")?,
            operation: OperationId::parse("ListTemplateVersions")?,
            ordinal: 0,
            branch: Some("majors"),
        },
        &projection()?,
        &record("major", "SECRET")?,
        &record("major-response", "SECRET")?,
        &record("major-request", "SECRET")?,
    )?;
    let context = DiscoveryContext::empty().push(frame)?;
    let path = [FieldId::new(1)?];
    assert!(
        context
            .value(&DiscoveryValueQuery {
                service: "proton",
                operation: "ListTemplateVersions",
                branch: None,
                source: ContextSource::SelectedItem,
                path: &path,
            })?
            .is_none()
    );
    assert!(matches!(
        context.value(&DiscoveryValueQuery {
            service: "proton",
            operation: "ListTemplateVersions",
            branch: Some("majors"),
            source: ContextSource::SelectedItem,
            path: &path,
        })?,
        Some(ValueRef::Text("major"))
    ));
    Ok(())
}
