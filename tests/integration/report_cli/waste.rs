use super::*;
use inventory_core::{
    catalog::{
        Target,
        runtime::{IdentityPlan, ItemPlan, TagPlan},
    },
    record::{Key, Time, Value as RecordValue},
};

fn snapshot_record(
    runtime: &RuntimeCatalog<'_>,
    id: &str,
    snapshot_type: Option<&str>,
    protection: Option<&str>,
    created: Option<i64>,
) -> TestResult<Record> {
    let missing = || anyhow::anyhow!("fixture needs the native snapshot schema");
    let (service, operation, timestamp) = if snapshot_type.is_some() {
        ("rds", "DescribeDBSnapshots", "SnapshotCreateTime")
    } else {
        ("ec2", "DescribeSnapshots", "StartTime")
    };
    let plan = runtime.lookup(service, operation).ok_or_else(missing)?;
    let emission = plan.resource_emissions().primary();
    let (ItemPlan::Select { path, .. } | ItemPlan::Path(path)) = emission.items() else {
        return Err(missing());
    };
    let identity = match emission.identity() {
        IdentityPlan::Arn(arn_path) => arn_path,
        IdentityPlan::Key(paths) => paths.first().ok_or_else(missing)?,
        _ => return Err(missing()),
    };
    let (
        [items],
        [id_field],
        Some(TagPlan::List {
            path: tags,
            key,
            value,
        }),
    ) = (path.as_ref(), identity.as_ref(), emission.tags())
    else {
        return Err(missing());
    };
    let [tags_field] = tags.as_ref() else {
        return Err(missing());
    };
    let Target::Shape(output) = plan.operation().output()? else {
        return Err(missing());
    };
    let next_service = plan.service();
    let list = next_service
        .shape(output)?
        .ok_or_else(missing)?
        .members()?
        .find_map(|member| member.ok().filter(|item_member| item_member.id == *items))
        .ok_or_else(missing)?;
    let Target::Shape(shape_list) = list.target else {
        return Err(missing());
    };
    let Some(Target::Shape(item)) = next_service
        .shape(shape_list)?
        .ok_or_else(missing)?
        .element()?
    else {
        return Err(missing());
    };
    let shape = next_service.shape(item)?.ok_or_else(missing)?;
    let member = |name| {
        shape
            .members()?
            .find_map(|member| {
                member
                    .ok()
                    .filter(|item_member| item_member.name().ok() == Some(name))
            })
            .map(|member| Key::Field(member.id))
            .ok_or_else(missing)
    };
    let mut members = std::collections::BTreeMap::from([(
        Key::Field(*id_field),
        RecordValue::Text(id.to_owned()),
    )]);
    if let Some(seconds) = created {
        members.insert(
            member(timestamp)?,
            RecordValue::Time(Time::new(seconds, 0)?),
        );
    }
    if let Some(present_snapshot_type) = snapshot_type {
        members.insert(
            member("SnapshotType")?,
            RecordValue::Text(present_snapshot_type.to_owned()),
        );
    }
    if let Some(present_protection) = protection {
        members.insert(
            Key::Field(*tags_field),
            RecordValue::List(vec![RecordValue::Map(
                [
                    (
                        Key::Field(*key),
                        RecordValue::Text("inventory:waste-protection".to_owned()),
                    ),
                    (
                        Key::Field(*value),
                        RecordValue::Text(present_protection.to_owned()),
                    ),
                ]
                .into(),
            )]),
        );
    }
    Ok(Record::encode(&RecordValue::Map(members))?)
}

fn image_record(runtime: &RuntimeCatalog<'_>, id: &str, snapshot: &str) -> TestResult<Record> {
    let missing = || anyhow::anyhow!("fixture needs the native AMI schema");
    let plan = runtime
        .lookup("ec2", "DescribeImages")
        .ok_or_else(missing)?;
    let service = plan.service();
    let member = |target, name| {
        let Target::Shape(shape) = target else {
            return Err(missing());
        };
        service
            .shape(shape)?
            .ok_or_else(missing)?
            .members()?
            .find_map(|member| {
                member
                    .ok()
                    .filter(|item_member| item_member.name().ok() == Some(name))
            })
            .ok_or_else(missing)
    };
    let element = |target| {
        let Target::Shape(shape) = target else {
            return Err(missing());
        };
        service
            .shape(shape)?
            .ok_or_else(missing)?
            .element()?
            .ok_or_else(missing)
    };
    let image = element(member(plan.operation().output()?, "Images")?.target)?;
    let mappings = member(image, "BlockDeviceMappings")?;
    let ebs = member(element(mappings.target)?, "Ebs")?;
    let snapshot_id = member(ebs.target, "SnapshotId")?.id;
    Ok(Record::encode(&RecordValue::Map(
        [
            (
                Key::Field(member(image, "ImageId")?.id),
                RecordValue::Text(id.to_owned()),
            ),
            (
                Key::Field(mappings.id),
                RecordValue::List(vec![RecordValue::Map(
                    [(
                        Key::Field(ebs.id),
                        RecordValue::Map(
                            [(
                                Key::Field(snapshot_id),
                                RecordValue::Text(snapshot.to_owned()),
                            )]
                            .into(),
                        ),
                    )]
                    .into(),
                )]),
            ),
        ]
        .into(),
    ))?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL (PostgreSQL 18)"]
async fn report_waste_binds_findings_and_explains_missing_evidence() -> TestResult {
    let database = TestDatabase::create(&admin_url().map_err(|error| anyhow::anyhow!("{error}"))?)
        .await
        .map_err(|error| anyhow::anyhow!("{error}"))?;
    let pool = PgPool::connect(database.url()).await?;
    let result = waste_scenario(database.url(), &pool).await;
    pool.close().await;
    database
        .finish()
        .await
        .map_err(|error| anyhow::anyhow!("{error}"))?;
    result
}

async fn waste_scenario(url: &str, pool: &PgPool) -> TestResult {
    const KIND: &str = "AWS::RDS::DBSnapshot";
    const CHECK: &str = "backup.old_manual_db_snapshot";
    let fixture = setup(url, pool).await?;
    let bytes = aws_inventory::catalog::embedded();
    let runtime = RuntimeCatalog::from_bytes(bytes)?;
    let manual = format!("arn:aws:rds:{EAST}:{A}:snapshot:old-manual");
    let automated = format!("arn:aws:rds:{EAST}:{A}:snapshot:old-automated");
    let unknown = format!("arn:aws:rds:{EAST}:{A}:snapshot:old-protection-unknown");
    let day_90 = format!("arn:aws:rds:{EAST}:{A}:snapshot:day-90");
    let undated = format!("arn:aws:rds:{EAST}:{A}:snapshot:undated");
    let now = i64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_secs(),
    )?;
    let date_91 = now
        .div_euclid(86_400)
        .checked_sub(91)
        .and_then(|day| day.checked_mul(86_400))
        .ok_or_else(|| anyhow::anyhow!("clock before fixture epoch"))?;
    let date_90 = date_91
        .checked_add(86_400)
        .ok_or_else(|| anyhow::anyhow!("fixture date overflow"))?;
    for (arn, snapshot_type, protection, created) in [
        (&manual, "manual", Some("unprotected"), Some(date_91)),
        (&day_90, "manual", Some("unprotected"), Some(date_90)),
        (&automated, "automated", None, Some(date_91)),
        (&unknown, "manual", None, Some(date_91)),
        (&undated, "manual", Some("unprotected"), None),
    ] {
        store(
            pool,
            KIND,
            A,
            arn,
            &snapshot_record(&runtime, arn, Some(snapshot_type), protection, created)?,
        )
        .await?;
    }
    const EBS_ID: &str = "snap-0123456789abcdef0";
    const REFERENCED: &str = "snap-0123456789abcdef1";
    const IMAGE: &str = "ami-0123456789abcdef0";
    for id in [EBS_ID, REFERENCED] {
        store(
            pool,
            "AWS::EC2::Snapshot",
            A,
            id,
            &snapshot_record(&runtime, id, None, Some("unprotected"), Some(date_91))?,
        )
        .await?;
    }
    store(
        pool,
        "AWS::ApiOnly::Ec2Image",
        A,
        IMAGE,
        &image_record(&runtime, IMAGE, REFERENCED)?,
    )
    .await?;
    observe(
        pool,
        A,
        &[
            ("rds", "DescribeDBSnapshots"),
            ("ec2", "DescribeSnapshots"),
            ("ec2", "DescribeLockedSnapshots"),
        ],
        "complete",
    )
    .await?;
    observe(pool, A, &[("ec2", "DescribeImages")], "partial").await?;

    let path = fixture.out("waste.json");
    published(&fixture.database("json", &path, &["--account", A])?)?;
    let client = json_report(&path)?;
    let rows = client["waste"]
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("missing waste outcomes"))?;
    let results = rows
        .iter()
        .filter(|row| row["check_id"] == CHECK)
        .collect::<Vec<_>>();
    check_eq!(results.len(), 5);
    for (id, expected) in [
        (&manual, "Finding"),
        (&automated, "NoFinding"),
        (&unknown, "NotAssessed"),
        (&day_90, "NoFinding"),
        (&undated, "NotAssessed"),
    ] {
        check!(
            results
                .iter()
                .any(|row| row["resource"]["id"] == *id && row["disposition"] == expected),
            "expected {expected} for {id}: {results:?}"
        );
    }
    let missing_date = results
        .iter()
        .find(|row| row["resource"]["id"] == undated)
        .ok_or_else(|| anyhow::anyhow!("missing undated result"))?;
    check!(
        missing_date["reason"]
            .as_str()
            .is_some_and(|text| text.contains("SnapshotCreateTime")),
        "missing creation-time reason: {missing_date}"
    );
    let ebs = rows
        .iter()
        .find(|row| row["check_id"] == "backup.unreferenced_ebs_snapshot")
        .ok_or_else(|| anyhow::anyhow!("missing EBS backup check"))?;
    check_eq!(ebs["disposition"], json!("NotAssessed"));
    check!(
        ebs["reason"]
            .as_str()
            .is_some_and(|text| text.contains("DescribeImages")),
        "missing AMI coverage reason: {ebs}"
    );
    let unavailable = rows
        .iter()
        .find(|row| row["check_id"] == "ec2.oversized_memory")
        .ok_or_else(|| anyhow::anyhow!("missing EC2 check"))?;
    check_eq!(unavailable["disposition"], json!("NotAssessed"));
    check!(
        unavailable["reason"]
            .as_str()
            .is_some_and(|text| text.contains("guest memory")),
        "missing guest-memory reason: {unavailable}"
    );

    let text = fs::read_to_string(path)?;
    let decoded = decode(&text).map_err(|error| anyhow::anyhow!("{error}"))?;
    let section = decoded
        .sections()
        .iter()
        .find(|section| section["id"] == "waste")
        .ok_or_else(|| anyhow::anyhow!("missing waste section"))?;
    check_eq!(section["findings"].as_array().map(Vec::len), Some(1));
    check_eq!(
        section["findings"][0]["resource"],
        json!({"account": A, "region": EAST, "kind": KIND, "id": manual})
    );
    check_eq!(section["status"], json!("partial"));
    let envelope = &section["findings"][0]["envelope"];
    check_eq!(envelope["coverage"], json!("fresh"));
    check_eq!(envelope["reason"], json!("none"));
    check_eq!(
        envelope["amount_basis"],
        json!({"state": "uncertain", "usd_micros": 0})
    );

    let csv = fixture.out("waste-csv");
    published(&fixture.database("csv", &csv, &["--account", A])?)?;
    let resolved_csv = fs::read_to_string(csv.join("waste.csv"))?;
    check!(
        resolved_csv.contains(&format!("{CHECK},{A},{EAST},{KIND},{manual},Finding,")),
        "CSV missing exact finding"
    );
    check!(
        resolved_csv.contains(&format!("{CHECK},{A},{EAST},{KIND},{automated},NoFinding,")),
        "CSV missing assessed negative"
    );
    check!(
        resolved_csv.contains("ec2.oversized_memory,,,,,NotAssessed,"),
        "CSV missing unavailable check"
    );

    let pdf = fixture.out("waste.pdf");
    published(&fixture.database("pdf", &pdf, &["--account", A])?)?;
    let resolved_pdf = pdf_text(&pdf)?;
    check!(
        resolved_pdf.contains("old-manual")
            && resolved_pdf.contains("guest memory")
            && resolved_pdf.contains("NotAssessed"),
        "PDF missing finding or unavailable reason: {resolved_pdf}"
    );

    observe(pool, A, &[("ec2", "DescribeImages")], "complete").await?;
    let complete = fixture.out("complete.json");
    published(&fixture.database("json", &complete, &["--account", A])?)?;
    let resolved_client = json_report(&complete)?;
    let next_rows = resolved_client["waste"]
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("missing waste outcomes"))?;
    check!(
        next_rows
            .iter()
            .any(|row| row["check_id"] == "backup.unreferenced_ebs_snapshot"
                && row["resource"]["id"] == EBS_ID
                && row["disposition"] == "Finding"),
        "complete same-region EBS scope should allow an unpriced finding"
    );
    check!(
        next_rows
            .iter()
            .any(|row| row["check_id"] == "backup.unreferenced_ebs_snapshot"
                && row["resource"]["id"] == REFERENCED
                && row["disposition"] == "NoFinding"),
        "the AMI reference should rule out the finding"
    );

    observe(pool, A, &[("rds", "DescribeDBSnapshots")], "partial").await?;
    let stale = fixture.out("stale.json");
    published(&fixture.database("json", &stale, &["--account", A])?)?;
    let resolved_client = json_report(&stale)?;
    let next_rows = resolved_client["waste"]
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("missing waste outcomes"))?;
    check!(
        next_rows.iter().any(|row| row["check_id"] == CHECK
            && row["resource"]["id"] == manual
            && row["disposition"] == "NotAssessed"),
        "a retained row with a failed latest scope must be unassessed: {next_rows:?}"
    );
    check!(
        !fs::read_to_string(&stale)?.contains("\"coverage\":\"fresh\",\"reason\":\"none\""),
        "a stale snapshot was published as a fresh finding"
    );
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL (PostgreSQL 18)"]
async fn report_waste_publishes_1024_findings_and_refuses_the_1025th() -> TestResult {
    let database = TestDatabase::create(&admin_url().map_err(|error| anyhow::anyhow!("{error}"))?)
        .await
        .map_err(|error| anyhow::anyhow!("{error}"))?;
    let pool = PgPool::connect(database.url()).await?;
    let result = capacity_scenario(database.url(), &pool).await;
    pool.close().await;
    database
        .finish()
        .await
        .map_err(|error| anyhow::anyhow!("{error}"))?;
    result
}

async fn capacity_scenario(url: &str, pool: &PgPool) -> TestResult {
    const KIND: &str = "AWS::RDS::DBSnapshot";
    let fixture = setup(url, pool).await?;
    let runtime = RuntimeCatalog::from_bytes(aws_inventory::catalog::embedded())?;
    let now = i64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_secs(),
    )?;
    let old = now
        .checked_sub(100 * 86_400)
        .ok_or_else(|| anyhow::anyhow!("clock before fixture epoch"))?;
    let arn = |index: u32| format!("arn:aws:rds:{EAST}:{A}:snapshot:manual-{index:04}");
    for index in 0..1_025 {
        let inner_arn = arn(index);
        store(
            pool,
            KIND,
            A,
            &inner_arn,
            &snapshot_record(
                &runtime,
                &inner_arn,
                Some("manual"),
                Some("unprotected"),
                Some(old),
            )?,
        )
        .await?;
    }
    observe(pool, A, &[("rds", "DescribeDBSnapshots")], "complete").await?;

    let over = fixture.out("over.json");
    let refused = fixture.database("json", &over, &["--account", A])?;
    check_eq!(refusal(&refused)?, "section_too_large");

    sqlx::query("DELETE FROM inventory.resources WHERE id=$1")
        .bind(arn(1_024))
        .execute(pool)
        .await?;
    let full = fixture.out("full-csv");
    published(&fixture.database("csv", &full, &["--account", A])?)?;
    let csv = fs::read_to_string(full.join("waste.csv"))?;
    let found = csv
        .lines()
        .filter(|line| line.contains(",manual-") || line.contains(":snapshot:manual-"))
        .filter(|line| line.contains(",Finding,"))
        .count();
    check_eq!(found, 1_024);
    Ok(())
}
