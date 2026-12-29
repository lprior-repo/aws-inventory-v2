use super::*;
use inventory_core::record::{Key, Record, Value};

type TestResult = Result<(), Box<dyn std::error::Error>>;
const ARN: &str = "arn:aws:ecs:us-east-1:111111111111:task-definition/worker:7";

fn row<'a>(kind: &'a str, id: &'a str, record: &'a Record) -> Stored<'a> {
    Stored {
        account: "111111111111",
        region: "us-east-1",
        kind,
        id,
        record: record.as_bytes(),
    }
}

fn encode(fields: &[(&str, &str)]) -> Result<Record, inventory_core::record::RecordError> {
    Record::encode(&Value::Map(
        fields
            .iter()
            .map(|(k, v)| (Key::Name((*k).to_owned()), Value::Text((*v).to_owned())))
            .collect(),
    ))
}

#[test]
fn inactive_requires_matching_projection_scope_and_unambiguous_typed_request() -> TestResult {
    let catalog = Catalog::borrow(include_bytes!("../../../../catalog/aws-api.catalog"))?;
    let facet = encode(&[("$", ARN)])?;
    let other = encode(&[("$", &ARN.replace(":7", ":8"))])?;
    let input = row(TASK_DEFINITION, ARN, &facet);
    let mut fields = [
        (
            Key::Field(catalog.field_id("status")?.ok_or("no status field")?),
            Value::Text("INACTIVE".to_owned()),
        ),
        (
            Key::Field(catalog.field_id("sort")?.ok_or("no sort field")?),
            Value::Text("ASC".to_owned()),
        ),
    ]
    .into_iter()
    .collect::<std::collections::BTreeMap<_, _>>();
    let request = Record::encode(&Value::Map(fields.clone()))?;
    let inactive = |r| inactive_definition(r, catalog, request.as_bytes(), facet.as_bytes());
    assert!(inactive(input));
    for mismatched in [
        Stored {
            account: "222222222222",
            ..input
        },
        Stored {
            region: "us-west-2",
            ..input
        },
        Stored {
            kind: "AWS::ECS::Service",
            ..input
        },
        Stored {
            record: other.as_bytes(),
            ..input
        },
        Stored {
            id: "arn:aws:ecs:us-east-1:111111111111:task-definition/worker:8",
            ..input
        },
        Stored {
            id: "worker:7",
            ..input
        },
    ] {
        assert!(!inactive(mismatched));
    }
    fields.insert(Key::Name("status".into()), Value::Text("ACTIVE".into()));
    let conflict = Record::encode(&Value::Map(fields))?;
    for invalid in [
        conflict,
        encode(&[("status", "ACTIVE"), ("sort", "ASC")])?,
        encode(&[("status", "DELETE_IN_PROGRESS"), ("sort", "ASC")])?,
        encode(&[("status", "INACTIVE")])?,
    ] {
        assert!(!inactive_definition(
            input,
            catalog,
            invalid.as_bytes(),
            facet.as_bytes()
        ));
    }
    assert!(!inactive_definition(
        input,
        catalog,
        &[255],
        facet.as_bytes()
    ));
    assert_eq!(
        crate::classify(input, catalog, &crate::Evidence::default())?,
        crate::Deployment::Deployed
    );
    Ok(())
}

#[test]
fn live_service_or_task_retains_only_its_exact_same_scope_revision() -> TestResult {
    let catalog = Catalog::borrow(include_bytes!("../../../../catalog/aws-api.catalog"))?;
    for (kind, id, id_field, status_field, active, ref_field) in [
        (
            "AWS::ECS::Service",
            "arn:aws:ecs:us-east-1:111111111111:service/cluster/web",
            "serviceArn",
            "status",
            "ACTIVE",
            "taskDefinition",
        ),
        (
            "AWS::ECS::Task",
            "arn:aws:ecs:us-east-1:111111111111:task/cluster/1234567890abcdef1234567890abcdef",
            "taskArn",
            "lastStatus",
            "RUNNING",
            "taskDefinitionArn",
        ),
    ] {
        let service = |status: &str, target: &str| {
            encode(&[(id_field, id), (status_field, status), (ref_field, target)])
        };
        let record = service(active, ARN)?;
        let deployed = row(kind, id, &record);
        assert_eq!(live_definition(deployed, catalog), Some(ARN));
        assert_eq!(
            live_definition(
                Stored {
                    account: "222222222222",
                    ..deployed
                },
                catalog
            ),
            None
        );
        assert_eq!(
            live_definition(
                Stored {
                    region: "eu-west-1",
                    ..deployed
                },
                catalog
            ),
            None
        );
        let other = ARN.replace(":7", ":8");
        let other_record = service(active, &other)?;
        assert_eq!(
            live_definition(row(kind, id, &other_record), catalog),
            Some(other.as_str())
        );
        for invalid in [
            service("STOPPED", ARN)?,
            service(active, "worker:7")?,
            service(active, &ARN.replace(":7", ""))?,
            service(active, &ARN.replace("us-east-1", "us-west-2"))?,
            service(active, &ARN.replace("111111111111", "222222222222"))?,
            service(active, &ARN.replace("arn:aws:", "arn:aws-cn:"))?,
            service(active, &ARN.replace("task-definition/", "task/"))?,
        ] {
            assert_eq!(live_definition(row(kind, id, &invalid), catalog), None);
        }
    }
    Ok(())
}
