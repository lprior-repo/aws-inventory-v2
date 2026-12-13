use crate::overlay::{self, OverlayClass};
use crate::overlay::{OperationName, ServiceOverlay};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn operation<'a>(
    policies: &'a [ServiceOverlay],
    service: &str,
    name: &str,
) -> Result<&'a crate::overlay::OperationOverlay, Box<dyn std::error::Error>> {
    policies
        .iter()
        .find(|policy| policy.service() == service)
        .and_then(|policy| policy.operations().get(&OperationName::new(name).ok()?))
        .ok_or_else(|| format!("missing policy {service}/{name}").into())
}

#[test]
fn public_registry_dispositions_cover_every_pinned_d_f_service_and_operation() -> TestResult {
    let policies = overlay::embedded()?;
    const FLEET_ADVISOR_RETIRED: &str = "Not a reviewed resource-enumeration policy; the operation remains noncallable rather than implying complete collection. Pinned operation: End of support notice: On May 20, 2026, Amazon Web Services will end support for Amazon Web Services DMS Fleet Advisor;.";
    for name in [
        "DescribeFleetAdvisorCollectors",
        "DescribeFleetAdvisorDatabases",
    ] {
        let plan = operation(&policies, "database-migration-service", name)?;
        assert_eq!(plan.class, Some(OverlayClass::Defer), "{name}");
        assert_eq!(
            plan.defer_reason.as_deref(),
            Some(FLEET_ADVISOR_RETIRED),
            "{name}"
        );
        assert_eq!(plan.items, None, "{name}");
        assert_eq!(plan.identity, None, "{name}");
    }
    let mut total = 0;
    let mut callable = 0;
    for (service, expected_count) in [
        ("data-pipeline", 19),
        ("database-migration-service", 119),
        ("databrew", 44),
        ("dataexchange", 37),
        ("datasync", 53),
        ("datazone", 195),
        ("dax", 21),
        ("deadline", 127),
        ("detective", 29),
        ("device-farm", 77),
        ("devops-agent", 64),
        ("devops-guru", 31),
        ("direct-connect", 73),
        ("directory-service-data", 17),
        ("directory-service", 80),
        ("dlm", 8),
        ("docdb-elastic", 19),
        ("docdb", 56),
        ("drs", 70),
        ("dsql", 16),
        ("dynamodb-streams", 4),
        ("ebs", 6),
        ("ec2-instance-connect", 2),
        ("ecr-public", 23),
        ("ecr", 62),
        ("efs", 31),
        ("eks-auth", 1),
        ("elastic-beanstalk", 47),
        ("elastic-load-balancing", 29),
        ("elasticache", 77),
        ("elasticsearch-service", 52),
        ("elementalinference", 28),
        ("emr-containers", 25),
        ("emr-serverless", 22),
        ("emr", 66),
        ("endusermessaging", 27),
        ("entityresolution", 38),
        ("eventbridge", 57),
        ("eventbridgev2", 25),
        ("evs", 24),
        ("firehose", 12),
        ("fis", 26),
        ("fms", 42),
        ("forecast", 63),
        ("forecastquery", 2),
        ("frauddetector", 73),
        ("freetier", 5),
        ("fsx", 53),
    ] {
        let policy = policies
            .iter()
            .find(|p| p.service() == service)
            .ok_or(service)?;
        assert_eq!(policy.operations().len(), expected_count, "{service}");
        total += policy.operations().len();
        for (operation, plan) in policy.operations().iter() {
            match plan.class {
                Some(OverlayClass::Enumerate | OverlayClass::Expand) => {
                    callable += 1;
                    if plan.items.is_none() {
                        eprintln!("DMS missing items: {operation}");
                    }
                    assert_ne!(plan.items, None);
                    if plan.identity.is_none() {
                        eprintln!("DMS missing identity: {operation}");
                    }
                    assert_ne!(plan.identity, None);
                    if plan.paginator.is_none() {
                        eprintln!("DMS missing paginator: {operation}");
                    }
                    assert_ne!(plan.paginator, None);
                    assert_ne!(plan.scope, None);
                }
                Some(OverlayClass::Deny(_)) => assert_eq!(plan.items, None),
                Some(OverlayClass::Defer) => {
                    assert_ne!(plan.defer_reason.as_deref().unwrap_or_default(), "");
                    assert_eq!(plan.items, None);
                    assert_eq!(plan.identity, None);
                }
                other => return Err(format!("unexpected {service} disposition: {other:?}").into()),
            }
        }
    }
    assert_eq!(total, 2077);
    assert_eq!(callable, 244);
    Ok(())
}
