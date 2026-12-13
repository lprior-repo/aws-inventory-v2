use super::*;
#[path = "../../../../tests/support/base_catalog.rs"]
mod base_catalog;
mod fixture;
type TestResult = Result<(), Box<dyn std::error::Error>>;

fn mask(len: usize, roots: &[usize]) -> Vec<bool> {
    let mut selected = vec![false; len];
    for root in roots {
        selected[*root] = true;
    }
    selected
}

fn indices(selected: &[bool]) -> Vec<usize> {
    selected
        .iter()
        .enumerate()
        .filter_map(|(index, selected)| selected.then_some(index))
        .collect()
}

#[test]
fn selectors_use_service_and_operation_indexes() -> TestResult {
    let names = [
        ("ec2", "DescribeVpcs"),
        ("ec2", "DescribeSubnets"),
        ("s3", "ListBuckets"),
    ];
    assert_eq!(indices(&roots(&names, &["ec2".into()])?), [0, 1]);
    assert_eq!(
        indices(&roots(
            &names,
            &["ec2:DescribeSubnets".into(), "s3".into()]
        )?),
        [1, 2]
    );
    Ok(())
}

#[test]
fn unknown_or_empty_selectors_do_not_fall_back_to_all_plans() {
    let names = [("ec2", "DescribeVpcs")];
    for selector in [
        "",
        "unknown",
        "ec2:",
        ":DescribeVpcs",
        "ec2:Missing",
        "ec2:DescribeVpcs:extra",
    ] {
        assert!(matches!(
            roots(&names, &[selector.into()]),
            Err(RuntimeCatalogError::Selection(_))
        ));
    }
}

#[test]
fn closure_keeps_transitive_ancestors_and_excludes_siblings() -> TestResult {
    let links = PlanLinks::from_rows(&[vec![4], vec![0], vec![1], vec![0], vec![], vec![4]])?;
    assert_eq!(indices(&closure(&links, mask(6, &[1]))?), [0, 1, 4]);
    assert_eq!(indices(&closure(&links, mask(6, &[4]))?), [4]);
    assert_eq!(
        indices(&closure(&links, mask(6, &[2, 3]))?),
        [0, 1, 2, 3, 4]
    );
    Ok(())
}

#[test]
fn closure_visits_cyclic_and_duplicate_links_once() -> TestResult {
    let cyclic = PlanLinks::from_rows(&[vec![1, 1], vec![2], vec![0], vec![]])?;
    assert_eq!(indices(&closure(&cyclic, mask(4, &[0]))?), [0, 1, 2]);
    Ok(())
}

#[test]
fn closure_rejects_an_unknown_plan_ordinal() -> TestResult {
    let links = PlanLinks::from_rows(&[vec![2]])?;
    assert!(matches!(
        closure(&links, mask(1, &[0])),
        Err(RuntimeCatalogError::Capability)
    ));
    Ok(())
}

#[test]
fn qualified_root_selection_retains_bootstrap_plans() -> TestResult {
    let bytes = base_catalog::base()?;
    let catalog = RuntimeCatalog::from_bytes(bytes)?;
    let required: std::collections::BTreeSet<_> = catalog
        .plans()
        .iter()
        .filter(|plan| {
            matches!(
                plan.purpose(),
                PlanPurpose::AccountIdentity { .. }
                    | PlanPurpose::RegionDiscovery { .. }
                    | PlanPurpose::EndpointDiscovery
            )
        })
        .map(name)
        .collect();
    assert!(required.contains(&("sts", "GetCallerIdentity")));
    assert!(required.contains(&("ec2", "DescribeRegions")));
    let selected = catalog.selected_services(&["ec2:DescribeVpcs".into()])?;
    let actual: std::collections::BTreeSet<_> = selected.plans().iter().map(name).collect();
    assert!(required.is_subset(&actual));
    assert!(actual.contains(&("ec2", "DescribeVpcs")));
    Ok(())
}

#[test]
fn selected_view_removes_siblings_and_keeps_original_catalog() -> TestResult {
    let catalog = RuntimeCatalog::from_bytes(base_catalog::base()?)?;
    assert!(catalog.lookup("ec2", "DescribeSubnets").is_some());
    assert!(catalog.lookup("s3", "ListBuckets").is_some());
    let selected = catalog.selected_services(&["ec2:DescribeVpcs".into()])?;
    assert!(catalog.lookup("ec2", "DescribeSubnets").is_some());
    assert!(selected.lookup("ec2", "DescribeVpcs").is_some());
    assert!(selected.lookup("ec2", "DescribeSubnets").is_none());
    assert!(selected.lookup("s3", "ListBuckets").is_none());
    assert!(selected.catalog().service("s3")?.is_some());
    assert_eq!(selected.source_digest(), catalog.source_digest());
    assert_eq!(selected.raw_bytes(), catalog.raw_bytes());
    assert_eq!(selected.schemas().len(), catalog.schemas().len());
    assert_eq!(selected.decisions(), catalog.decisions());
    Ok(())
}

#[test]
fn empty_selector_list_preserves_order_and_all_metadata() -> TestResult {
    let bytes = base_catalog::base()?;
    let catalog = RuntimeCatalog::from_bytes(bytes)?;
    let expected: Vec<_> = catalog.plans().iter().map(name).collect();
    let selected = catalog.selected_services(&[])?;
    assert_eq!(
        selected.plans().iter().map(name).collect::<Vec<_>>(),
        expected
    );
    assert_eq!(selected.raw_bytes(), bytes);
    assert_eq!(selected.schemas().len(), catalog.schemas().len());
    assert_eq!(selected.decisions(), catalog.decisions());
    Ok(())
}

#[test]
fn duplicate_plan_names_are_rejected_before_selection() -> TestResult {
    let bytes = base_catalog::base()?;
    RuntimeCatalog::from_bytes(bytes)?;
    let duplicated = fixture::duplicate_plan(bytes)?;
    assert!(matches!(
        RuntimeCatalog::from_bytes(&duplicated),
        Err(RuntimeCatalogError::Capability)
    ));
    Ok(())
}
