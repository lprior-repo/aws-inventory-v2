use super::*;
#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_all_source_access_points_on_two_pages_when_wire_decoded_then_every_canonical_arn_persists()
-> TestResult {
    let catalog = RuntimeCatalog::from_bytes(bytes()?)?;
    let plan = catalog
        .lookup("s3-control", "ListAccessPoints")
        .ok_or("access-point plan absent")?;
    let endpoint =
        super::super::super::execution::routing::resolve(plan, &RegionId::parse("us-east-1")?)?;
    assert_eq!(
        endpoint.url.parse::<http::Uri>()?.host(),
        Some("s3-control.us-east-1.amazonaws.com")
    );
    let first_request = request_async(plan, &[]).await?;
    assert!(
        first_request
            .uri
            .query()
            .ok_or("query absent")?
            .split('&')
            .any(|pair| pair == "dataSourceType=ALL")
    );
    assert_eq!(first_request.method, http::Method::GET);
    let authorization = first_request
        .headers
        .get(http::header::AUTHORIZATION)
        .ok_or("S3 Control request was not SigV4 signed")?
        .to_str()?;
    assert!(authorization.contains("/us-east-1/s3/aws4_request,"));
    assert_eq!(
        first_request
            .headers
            .get("x-amz-account-id")
            .ok_or("account header absent")?,
        "123456789012"
    );
    let first = decode_async(
        plan,
        br#"<ListAccessPointsResult><AccessPointList><AccessPoint><Name>ordinary</Name><NetworkOrigin>Internet</NetworkOrigin><Bucket>bucket</Bucket><AccessPointArn>arn:aws:s3:us-east-1:123456789012:accesspoint/ordinary</AccessPointArn><DataSourceType>S3</DataSourceType></AccessPoint></AccessPointList><NextToken>second-page</NextToken></ListAccessPointsResult>"#,
    )
    .await?;
    let token = plan
        .pagination()
        .tokens
        .first()
        .ok_or("compiled cursor absent")?;
    let cursor = path_value(first.root(), &token.response_path)?
        .ok_or("continuation absent")?
        .to_value()?;
    let next_request = request_async(
        plan,
        &[crate::input::InputField {
            path: token.request_path.clone(),
            value: cursor,
        }],
    )
    .await?;
    assert!(
        next_request
            .uri
            .query()
            .ok_or("next query absent")?
            .split('&')
            .any(|pair| pair == "nextToken=second-page")
    );
    let second = decode_async(
        plan,
        br#"<ListAccessPointsResult><AccessPointList><AccessPoint><Name>filesystem</Name><NetworkOrigin>VPC</NetworkOrigin><Bucket>filesystem</Bucket><AccessPointArn>arn:aws:s3:us-east-1:123456789012:accesspoint/filesystem</AccessPointArn><DataSourceType>FSX_OPENZFS</DataSourceType></AccessPoint></ListAccessPointsResult>"#,
    )
    .await?;
    let mut rows = item_records(&first, plan.items())?;
    rows.extend(item_records(&second, plan.items())?);
    let bindings = request_bindings(plan, &[])?;
    let observations = observations_with_request(plan, rows, &bindings)?;
    let (persisted, _) = persist(plan, vec![(plan, None, bindings, observations)]).await?;
    assert_eq!(
        persisted
            .iter()
            .map(|(kind, id, _)| (kind.as_str(), id.as_str()))
            .collect::<Vec<_>>(),
        [
            (
                "AWS::S3::AccessPoint",
                "arn:aws:s3:us-east-1:123456789012:accesspoint/filesystem"
            ),
            (
                "AWS::S3::AccessPoint",
                "arn:aws:s3:us-east-1:123456789012:accesspoint/ordinary"
            ),
        ]
    );
    Ok(())
}

async fn agreement_list_rows(list: &CallablePlan<'_>) -> TestResult<Vec<Record>> {
    let server_field = crate::sdk_test_support::production_fields()?
        .id("ServerId")
        .ok_or("transfer server field absent")?;
    let first_fields = [crate::input::InputField {
        path: vec![server_field].into_boxed_slice(),
        value: Value::Text("s-one".to_owned()),
    }];
    let first_bindings = request_bindings(list, &first_fields)?;
    let first = decode_with_async(
        list,
        &first_bindings,
        br#"{"Agreements":[{"Arn":"arn:aws:transfer:us-east-1:123456789012:agreement/s-one/a-one","AgreementId":"a-one","ServerId":"s-one"}],"NextToken":"next"}"#,
    )
    .await?;
    let second_fields = [crate::input::InputField {
        path: vec![server_field].into_boxed_slice(),
        value: Value::Text("s-two".to_owned()),
    }];
    let second_bindings = request_bindings(list, &second_fields)?;
    let second = decode_with_async(
        list,
        &second_bindings,
        br#"{"Agreements":[{"Arn":"arn:aws:transfer:us-east-1:123456789012:agreement/s-two/a-two","AgreementId":"a-two","ServerId":"s-two"}]}"#,
    )
    .await?;
    assert!(
        path_value(
            first.root(),
            &list
                .pagination()
                .tokens
                .first()
                .ok_or("list token absent")?
                .response_path
        )?
        .is_some()
    );
    let mut rows = item_records(&first, list.items())?;
    rows.extend(item_records(&second, list.items())?);
    Ok(rows)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_agreements_on_two_servers_when_details_bind_then_exact_pairs_safe_fields_and_tags_persist()
-> TestResult {
    let catalog = RuntimeCatalog::from_bytes(bytes()?)?;
    let list = catalog
        .lookup("transfer", "ListAgreements")
        .ok_or("agreement list absent")?;
    let detail = catalog
        .lookup("transfer", "DescribeAgreement")
        .ok_or("agreement detail absent")?;
    let agreement_rows = agreement_list_rows(list).await?;
    let mut pairs = Vec::new();
    let mut first_bindings = None;
    for row in agreement_rows {
        let fields = child_fields(&catalog, list, detail, &row)?;
        let encoded = request_async(detail, &fields).await?;
        if first_bindings.is_none() {
            first_bindings = Some(request_bindings(detail, &fields)?);
        }
        let body: serde_json::Value = serde_json::from_slice(encoded.body.as_ref())?;
        pairs.push((
            body.get("ServerId")
                .and_then(serde_json::Value::as_str)
                .ok_or("server absent")?
                .to_owned(),
            body.get("AgreementId")
                .and_then(serde_json::Value::as_str)
                .ok_or("agreement absent")?
                .to_owned(),
        ));
    }
    assert_eq!(
        pairs,
        [
            ("s-one".to_owned(), "a-one".to_owned()),
            ("s-two".to_owned(), "a-two".to_owned())
        ]
    );
    let bindings = first_bindings.ok_or("detail request absent")?;
    let response = decode_with_async(
        detail,
        &bindings,
        br#"{"Agreement":{"Arn":"arn:aws:transfer:us-east-1:123456789012:agreement/s-one/a-one","AgreementId":"a-one","ServerId":"s-one","BaseDirectory":"/bucket/inbound","AccessRole":"arn:aws:iam::123456789012:role/transfer","Tags":[{"Key":"team","Value":"inventory"}]}}"#,
    )
    .await?;
    let rows = item_records(&response, detail.items())?;
    let expected = rows.first().ok_or("detail row absent")?.as_bytes().to_vec();
    let observations = observations_with_request(detail, rows, &bindings)?;
    let (persisted, tags) = persist(detail, vec![(detail, None, bindings, observations)]).await?;
    let (kind, id, record) = persisted.first().ok_or("detail not persisted")?;
    assert_eq!(persisted.len(), 1);
    assert_eq!(kind, "AWS::Transfer::Agreement");
    assert_eq!(
        id,
        "arn:aws:transfer:us-east-1:123456789012:agreement/s-one/a-one"
    );
    assert_eq!(record, &expected);
    assert_eq!(tags, [("team".to_owned(), "inventory".to_owned())]);
    Ok(())
}
