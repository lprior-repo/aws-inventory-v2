use super::*;
use crate::test_bindings as fixture;
use catalog_tool::overlay::{self, Binding, ContextSource};
use fixture::TestResult;
use inventory_core::catalog::runtime::RuntimeCatalog;
use std::collections::BTreeMap;

#[test]
fn cached_stage_candidates_preserve_unbranched_staged_and_fallback_queries() -> TestResult {
    let branches = branches()?;
    let bytes = fixture::compiled(1, |child| child.branches = branches)?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let index = ConsumerIndex::build(&catalog)?;
    let account = AccountId::parse("123456789012")?;
    let home = RegionId::parse("us-east-1")?;
    let sweep = SweepId::new("cached-stage-candidates".into())?;
    for (operation, branch, indexed, count) in [
        ("ListParents0", None, true, 1),
        ("ListParents0", Some("unknown"), false, 1),
        ("ListChildren", Some("majors"), true, 1),
        ("ListChildren", Some("minors"), true, 0),
        ("ListChildren", None, false, 0),
        ("ListChildren", Some("unknown"), false, 0),
    ] {
        let parent = catalog
            .lookup("bindings", operation)
            .ok_or("fixture parent missing")?;
        let context = Context::new(parent, &sweep, &account, &home, &index);
        let producer = index.stage_id("bindings", operation, branch);
        assert_eq!(producer.is_some(), indexed, "{operation} {branch:?}");
        let expected = index
            .candidates_for_branch("bindings", operation, branch)
            .map(|plan| plan.operation_name().to_owned())
            .collect::<Vec<_>>();
        assert_eq!(
            expected.len(),
            count,
            "fixture lost the intended dependency"
        );
        for _ in 0..3 {
            let mut actual = Vec::new();
            for_each_candidate(&context, producer, branch, |child| {
                actual.push(child.operation_name().to_owned());
                Ok(())
            })?;
            assert_eq!(actual, expected, "{operation} {branch:?}");
        }
    }
    Ok(())
}

fn branches() -> TestResult<Vec<overlay::ExecutionBranch>> {
    let child = overlay::OperationName::new("ListChildren")?;
    Ok(vec![
        overlay::ExecutionBranch {
            discriminator: "majors".into(),
            fixed: BTreeMap::new(),
            bind: BTreeMap::new(),
            emission: Some(overlay::Emission::DiscoveryOnly),
            row_policy: None,
            scope: overlay::Scope::Region,
            request_region: None,
        },
        overlay::ExecutionBranch {
            discriminator: "minors".into(),
            fixed: BTreeMap::new(),
            bind: BTreeMap::from([
                (
                    overlay::MemberPath::new("EntityId")?,
                    Binding::FromBranch {
                        operation: child.clone(),
                        branch: "majors".into(),
                        path: overlay::MemberPath::selected("Id")?,
                    },
                ),
                (
                    overlay::MemberPath::new("OrganizationId")?,
                    Binding::ContextFromBranch {
                        operation: child,
                        branch: "majors".into(),
                        source: ContextSource::Request,
                        path: overlay::MemberPath::new("OrganizationId")?,
                    },
                ),
            ]),
            emission: Some(overlay::Emission::EmitMetadata),
            row_policy: None,
            scope: overlay::Scope::Region,
            request_region: None,
        },
    ])
}
