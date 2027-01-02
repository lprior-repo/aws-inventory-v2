use crate::overlay::{self, OperationOverlay, OverlayClass};
use crate::overlay::{OperationName, ServiceOverlay};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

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
    let mut diagnostics = Vec::new();
    const FLEET_ADVISOR_RETIRED: &str = "Not a reviewed resource-enumeration policy; the operation remains noncallable rather than implying complete collection. Pinned operation: End of support notice: On May 20, 2026, Amazon Web Services will end support for Amazon Web Services DMS Fleet Advisor;.";
    for name in [
        "DescribeFleetAdvisorCollectors",
        "DescribeFleetAdvisorDatabases",
    ] {
        assert_fleet_advisor_retired(&policies, name, FLEET_ADVISOR_RETIRED)?;
    }
    let (total, callable) = check_pinned_services(&policies, &mut diagnostics)?;
    assert_eq!(total, 2077);
    assert_eq!(callable, 244, "{diagnostics:?}");
    Ok(())
}

fn assert_fleet_advisor_retired(
    policies: &[ServiceOverlay],
    name: &str,
    retired: &str,
) -> TestResult {
    let plan = operation(policies, "database-migration-service", name)?;
    assert_eq!(plan.class, Some(OverlayClass::Defer), "{name}");
    assert_eq!(plan.defer_reason.as_deref(), Some(retired), "{name}");
    assert_eq!(plan.items, None, "{name}");
    assert_eq!(plan.identity, None, "{name}");
    Ok(())
}

fn check_pinned_services(
    policies: &[ServiceOverlay],
    diagnostics: &mut Vec<String>,
) -> TestResult<(usize, usize)> {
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
        callable += check_dispositions(policy, service, diagnostics)?;
    }
    Ok((total, callable))
}

fn check_dispositions(
    policy: &ServiceOverlay,
    service: &str,
    diagnostics: &mut Vec<String>,
) -> TestResult<usize> {
    let mut callable = 0;
    for (operation, plan) in policy.operations().iter() {
        callable += check_disposition(service, operation, plan, diagnostics)?;
    }
    Ok(callable)
}

fn check_disposition(
    service: &str,
    operation: &OperationName,
    plan: &OperationOverlay,
    diagnostics: &mut Vec<String>,
) -> TestResult<usize> {
    match plan.class {
        Some(OverlayClass::Enumerate | OverlayClass::Expand) => {
            if plan.items.is_none() {
                diagnostics.push(format!("DMS missing items: {operation}"));
            }
            assert_ne!(plan.items, None);
            if plan.identity.is_none() {
                diagnostics.push(format!("DMS missing identity: {operation}"));
            }
            assert_ne!(plan.identity, None);
            if plan.paginator.is_none() {
                diagnostics.push(format!("DMS missing paginator: {operation}"));
            }
            assert_ne!(plan.paginator, None);
            assert_ne!(plan.scope, None);
            Ok(1)
        }
        Some(OverlayClass::Deny(_)) => {
            assert_eq!(plan.items, None);
            Ok(0)
        }
        Some(OverlayClass::Defer) => {
            assert!(
                plan.defer_reason
                    .as_deref()
                    .is_some_and(|reason| !reason.is_empty())
            );
            assert_eq!(plan.items, None);
            assert_eq!(plan.identity, None);
            Ok(0)
        }
        other => Err(format!("unexpected {service} disposition: {other:?}").into()),
    }
}
