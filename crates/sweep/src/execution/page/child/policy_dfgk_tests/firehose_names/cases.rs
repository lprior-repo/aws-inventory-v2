use super::*;
#[tokio::test]
async fn given_native_firehose_names_when_last_name_continues_and_nonempty_final_page_stops_then_literal_scoped_arns_survive_reopen()
-> TestResult {
    let catalog = catalog()?;
    assert!(
        catalog
            .lookup("firehose", "DescribeDeliveryStream")
            .is_none()
    );
    assert_eq!(MAX_NAME.len(), 64);
    let plan = fixture::plan(&catalog, "firehose", "ListDeliveryStreams")?;
    let scenario = Scenario::new(&catalog, "native-firehose-last-name").await?;
    scenario.seed(plan).await?;
    first_page(&scenario, &catalog, plan).await?;
    let lease = claim(&scenario, 1001).await?;
    let request = native_request(
        &scenario,
        plan,
        &lease,
        json!({"ExclusiveStartDeliveryStreamName":"stream.Middle-09_"}),
    )
    .await?;
    scenario
        .apply(
            &catalog,
            plan,
            lease,
            &request,
            json!({"DeliveryStreamNames":[MAX_NAME],"HasMoreDeliveryStreams":false}),
        )
        .await?;
    assert_persisted(scenario, &[FIRST_ARN, LAST_ARN, MAX_ARN], "complete").await
}

#[tokio::test]
async fn given_a_durable_firehose_marker_when_true_page_has_empty_or_missing_names_then_whole_page_rejects_and_resume_keeps_prior_data()
-> TestResult {
    for invalid in [
        json!({"DeliveryStreamNames":[],"HasMoreDeliveryStreams":true}),
        json!({"HasMoreDeliveryStreams":true}),
    ] {
        let catalog = catalog()?;
        let plan = fixture::plan(&catalog, "firehose", "ListDeliveryStreams")?;
        let scenario = Scenario::new(&catalog, "native-firehose-invalid-next").await?;
        scenario.seed(plan).await?;
        first_page(&scenario, &catalog, plan).await?;
        let lease = claim(&scenario, 1001).await?;
        let saved_cursor = lease.token().ok_or("prior native cursor absent")?.to_vec();
        let request = native_request(
            &scenario,
            plan,
            &lease,
            json!({"ExclusiveStartDeliveryStreamName":"stream.Middle-09_"}),
        )
        .await?;
        let reader = scenario.reader().await?;
        let before = state(&reader).await?;
        let error = match scenario
            .apply(&catalog, plan, lease, &request, invalid)
            .await
        {
            Ok(()) => return Err("malformed Firehose continuation was accepted".into()),
            Err(error) => error,
        };
        let Some(SweepError::Operation(message)) = error.downcast_ref::<SweepError>() else {
            return Err(format!("wrong native continuation error: {error}").into());
        };
        assert_eq!(
            *message,
            "pagination response omitted required continuation"
        );
        assert_eq!(state(&reader).await?, before);
        reader.close().await;
        let resumed = reopen(scenario).await?;
        let resolved_reader = resumed.reader().await?;
        assert_eq!(state(&resolved_reader).await?, before);
        let expired = sqlx::query(
            "UPDATE inventory.work_queue SET lease_until=0 WHERE sweep_id=$1 AND token=$2 AND state=1",
        )
        .bind(resumed.sweep.as_str())
        .bind(&saved_cursor)
        .execute(&resolved_reader)
        .await?
        .rows_affected();
        assert_eq!(expired, 1, "expected to expire the resumed Firehose lease");
        let resolved_lease = claim(&resumed, 12_000).await?;
        assert_eq!(resolved_lease.token(), Some(saved_cursor.as_slice()));
        assert_eq!(
            native_request(
                &resumed,
                plan,
                &resolved_lease,
                json!({"ExclusiveStartDeliveryStreamName":"stream.Middle-09_"})
            )
            .await?
            .as_bytes(),
            request.as_bytes()
        );
        let actual: Vec<ScopedKey> = sqlx::query_as(
            "SELECT account,region,kind,id FROM resources ORDER BY account,region,kind,id",
        )
        .fetch_all(&resolved_reader)
        .await?;
        assert_eq!(
            actual,
            vec![
                (
                    "123456789012".to_owned(),
                    "us-east-1".to_owned(),
                    KIND.to_owned(),
                    FIRST_ARN.to_owned()
                ),
                (
                    "123456789012".to_owned(),
                    "us-east-1".to_owned(),
                    KIND.to_owned(),
                    LAST_ARN.to_owned()
                )
            ]
        );
        resolved_reader.close().await;
    }
    Ok(())
}

#[tokio::test]
async fn given_a_reopened_native_firehose_cursor_when_last_marker_repeats_then_new_page_data_persists_as_partial_without_more_work()
-> TestResult {
    let catalog = catalog()?;
    let plan = fixture::plan(&catalog, "firehose", "ListDeliveryStreams")?;
    let scenario = Scenario::new(&catalog, "native-firehose-repeated-marker").await?;
    scenario.seed(plan).await?;
    first_page(&scenario, &catalog, plan).await?;
    let resolved_scenario = reopen(scenario).await?;
    let lease = claim(&resolved_scenario, 1001).await?;
    let request = native_request(
        &resolved_scenario,
        plan,
        &lease,
        json!({"ExclusiveStartDeliveryStreamName":"stream.Middle-09_"}),
    )
    .await?;
    resolved_scenario
        .apply(
            &catalog,
            plan,
            lease,
            &request,
            json!({"DeliveryStreamNames":["b",LAST_NAME],"HasMoreDeliveryStreams":true}),
        )
        .await?;
    assert_persisted(
        resolved_scenario,
        &[FIRST_ARN, NEW_ARN, LAST_ARN],
        "partial",
    )
    .await
}
