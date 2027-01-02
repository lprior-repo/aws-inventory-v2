use super::*;
use serde_json::Value as Json;
#[test]
fn given_healthimaging_summary_when_arn_is_omitted_then_canonical_fallback_matches_detail_not_raw_id()
-> TestResult {
    let id = "0123456789abcdef0123456789abcdef";
    let arn = format!("arn:aws:medical-imaging:us-east-1:123456789012:datastore/{id}");
    let bytes = compiled(
        "medical-imaging",
        "2023-07-19",
        &["ListDatastores", "GetDatastore"],
        "AWS::HealthImaging::Datastore",
    )?;
    let runtime = RuntimeCatalog::from_bytes(&bytes)?;
    let list = runtime
        .lookup("medical-imaging", "ListDatastores")
        .ok_or("list absent")?;
    let detail = runtime
        .lookup("medical-imaging", "GetDatastore")
        .ok_or("detail absent")?;
    let listed = rows(
        &runtime,
        list,
        json!({"datastoreSummaries":[{"datastoreId":id,"datastoreName":"images","datastoreStatus":"ACTIVE"}]}),
    )?;
    let described = rows_with_request(
        &runtime,
        detail,
        json!({"datastoreId":id}),
        json!({"datastoreProperties":{"datastoreId":id,"datastoreName":"images","datastoreStatus":"ACTIVE","datastoreArn":arn}}),
    )?;
    let list_key = key(list, listed.first().ok_or("summary absent")?, "us-east-1")?;
    let detail_key = key(
        detail,
        described.first().ok_or("detail absent")?,
        "us-east-1",
    )?;
    assert_eq!(list_key, detail_key);
    assert_eq!(list_key.id.as_str(), arn);
    assert_eq!(list_key.kind, Kind::parse("AWS::HealthImaging::Datastore")?);
    for properties in [
        json!({"datastoreId":id}),
        json!({"datastoreId":id,"datastoreArn":null}),
    ] {
        let next_described = rows_with_request(
            &runtime,
            detail,
            json!({"datastoreId":id}),
            json!({"datastoreProperties":properties}),
        )?;
        assert_eq!(
            key(
                detail,
                next_described.first().ok_or("fallback detail absent")?,
                "us-east-1"
            )?,
            list_key
        );
    }
    Ok(())
}

#[test]
fn given_healthimaging_explicit_arn_when_decoded_then_actual_partition_is_preserved_byte_for_byte()
-> TestResult {
    let id = "0123456789abcdef0123456789abcdef";
    let arn = format!("arn:aws-cn:medical-imaging:cn-north-1:123456789012:datastore/{id}");
    let bytes = compiled(
        "medical-imaging",
        "2023-07-19",
        &["ListDatastores", "GetDatastore"],
        "AWS::HealthImaging::Datastore",
    )?;
    let runtime = RuntimeCatalog::from_bytes(&bytes)?;
    for (name, response) in [
        (
            "ListDatastores",
            json!({"datastoreSummaries":[{"datastoreId":id,"datastoreName":"images","datastoreStatus":"ACTIVE","datastoreArn":arn}]}),
        ),
        (
            "GetDatastore",
            json!({"datastoreProperties":{"datastoreId":id,"datastoreName":"images","datastoreStatus":"ACTIVE","datastoreArn":arn}}),
        ),
    ] {
        let plan = runtime
            .lookup("medical-imaging", name)
            .ok_or("plan absent")?;
        let selected = if name == "GetDatastore" {
            rows_with_request(&runtime, plan, json!({"datastoreId":id}), response)?
        } else {
            rows(&runtime, plan, response)?
        };
        assert_eq!(selected.len(), 1);
        assert_eq!(
            key(plan, selected.first().ok_or("row absent")?, "cn-north-1")?
                .id
                .as_str(),
            arn
        );
    }
    Ok(())
}

#[test]
fn given_healthimaging_canonical_owner_when_tag_endpoint_decodes_then_snapshot_targets_same_resource()
-> TestResult {
    let id = "0123456789abcdef0123456789abcdef";
    let bytes = compiled(
        "medical-imaging",
        "2023-07-19",
        &["ListDatastores", "GetDatastore", "ListTagsForResource"],
        "AWS::HealthImaging::Datastore",
    )?;
    let runtime = RuntimeCatalog::from_bytes(&bytes)?;
    let list = runtime
        .lookup("medical-imaging", "ListDatastores")
        .ok_or("list absent")?;
    let tags = runtime
        .lookup("medical-imaging", "ListTagsForResource")
        .ok_or("tag endpoint absent")?;
    let PlanPurpose::TagEndpoint(endpoint) = tags.purpose() else {
        return Err("tag endpoint is not a tag facet".into());
    };
    let parent = endpoint.parents.first().ok_or("tag parent absent")?;
    assert_eq!(parent.operation.as_ref(), "ListDatastores");
    let request = parent.request.as_ref().ok_or("tag request absent")?;
    assert_eq!(request.source, TagEndpointSource::OwnerIdentity);
    assert!(request.parent.is_empty());
    assert_eq!(request.input.len(), 1);
    assert_eq!(
        tags.service()
            .field_name(*request.input.first().ok_or("tag input absent")?)?,
        "resourceArn"
    );
    let summaries = rows(
        &runtime,
        list,
        json!({"datastoreSummaries":[{"datastoreId":id}]}),
    )?;
    let owner = key(
        list,
        summaries.first().ok_or("summary absent")?,
        "us-east-1",
    )?;
    assert_eq!(
        owner.id.as_str(),
        format!("arn:aws:medical-imaging:us-east-1:123456789012:datastore/{id}")
    );
    for (response, expected) in [
        (
            json!({"tags":{"owner":"radiology"}}),
            vec![Tag::new("owner", "radiology")?],
        ),
        (json!({"tags":{}}), vec![]),
    ] {
        assert_tag_snapshot(&runtime, tags, &owner, &endpoint.tags, response, expected)?;
    }
    Ok(())
}

fn assert_tag_snapshot(
    runtime: &RuntimeCatalog<'_>,
    tags: &inventory_core::catalog::runtime::CallablePlan<'_>,
    owner: &inventory_core::inventory::ResourceKey,
    facets: &inventory_core::catalog::runtime::TagPlan,
    response: Json,
    expected: Vec<Tag>,
) -> TestResult {
    let response_rows = rows_with_request(
        runtime,
        tags,
        json!({"resourceArn":owner.id.as_str()}),
        response,
    )?;
    let row = response_rows.first().ok_or("tag response absent")?;
    let snapshot = tag_observation(row, owner, facets)?;
    assert_eq!(snapshot.resource(), owner);
    assert_eq!(snapshot.coverage(), TagCoverage::Complete);
    assert_eq!(snapshot.tags(), expected);
    Ok(())
}

#[test]
fn given_healthimaging_present_bad_arn_when_decoded_then_canonical_fallback_is_not_used()
-> TestResult {
    let id = "0123456789abcdef0123456789abcdef";
    let bytes = compiled(
        "medical-imaging",
        "2023-07-19",
        &["ListDatastores", "GetDatastore"],
        "AWS::HealthImaging::Datastore",
    )?;
    let runtime = RuntimeCatalog::from_bytes(&bytes)?;
    for arn in ["", "not-an-arn"] {
        assert_bad_arn(
            &runtime,
            "ListDatastores",
            json!({"datastoreSummaries":[{"datastoreId":id,"datastoreArn":arn}]}),
            id,
        )?;
        assert_bad_arn(
            &runtime,
            "GetDatastore",
            json!({"datastoreProperties":{"datastoreId":id,"datastoreArn":arn}}),
            id,
        )?;
    }
    Ok(())
}

fn assert_bad_arn(
    runtime: &RuntimeCatalog<'_>,
    operation: &str,
    response: Json,
    id: &str,
) -> TestResult {
    let plan = runtime
        .lookup("medical-imaging", operation)
        .ok_or("operation absent")?;
    let selected = if operation == "GetDatastore" {
        rows_with_request(runtime, plan, json!({"datastoreId":id}), response)?
    } else {
        rows(runtime, plan, response)?
    };
    assert!(key(plan, selected.first().ok_or("row absent")?, "us-east-1").is_err());
    Ok(())
}
