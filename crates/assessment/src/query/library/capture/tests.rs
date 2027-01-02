#![allow(
    clippy::panic_in_result_fn,
    reason = "test assertions in fallible tests, as in the other command tests"
)]

use super::*;
use inventory_assessment::query::library::subject_fields::subject_registration;
use inventory_core::{
    inventory::ResourceId,
    record::{FieldId, KeyRef, RecordBuilder, ValueRef},
};
use proptest::prelude::*;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

const A: &str = "111111111111";
const B: &str = "222222222222";

fn catalog() -> TestResult<RuntimeCatalog<'static>> {
    Ok(RuntimeCatalog::from_bytes(
        include_bytes!("../../../../../../catalog/aws-api.catalog"),
    )?)
}

fn kind() -> TestResult<Kind> {
    Ok(Kind::parse(Subject::Instances.catalog_kind())?)
}

fn root(service: &str, operation: &str, branch: Option<&str>) -> TestResult<PlannedRoot> {
    Ok(PlannedRoot {
        service: ServiceId::parse(service)?,
        operation: OperationId::parse(operation)?,
        branch: branch.map(str::to_owned),
    })
}

fn row(
    account: &str,
    region: &str,
    root: &PlannedRoot,
    outcome: ScopeOutcome,
) -> TestResult<StoredScopeOutcome> {
    let parsed_account = AccountId::parse(account)?;
    let parsed_region = Region::parse(region)?;
    let key = planned_key(&parsed_account, &parsed_region, root).ok_or("key")?;
    Ok(StoredScopeOutcome {
        scope_key: key.into_boxed_slice(),
        account: parsed_account,
        region: parsed_region,
        service: root.service.clone(),
        operation: root.operation.clone(),
        has_parent: false,
        outcome,
    })
}

fn coverages(scopes: &[CapturedScope]) -> Vec<(String, String, CapturedCoverage)> {
    scopes
        .iter()
        .map(|scope| {
            (
                scope.account().as_str().to_owned(),
                scope.region().as_str().to_owned(),
                scope.coverage(),
            )
        })
        .collect()
}

const MISSING: CapturedCoverage = CapturedCoverage::Unknown(CoverageFailure::MissingScope);

#[test]
fn planned_roots_are_the_subject_enumeration_roots_of_the_catalog() -> TestResult {
    let catalog = catalog()?;
    let names = |subject| -> TestResult<Vec<String>> {
        Ok(planned_roots(&catalog, subject)
            .map_err(Reason::as_str)?
            .into_iter()
            .map(|root| {
                format!(
                    "{}:{}:{:?}",
                    root.service.as_str(),
                    root.operation.as_str(),
                    root.branch
                )
            })
            .collect())
    };
    assert_eq!(
        names(Subject::Instances)?,
        [
            "ec2:DescribeInstanceImageMetadata:None",
            "ec2:DescribeInstances:None"
        ]
    );
    assert_eq!(
        names(Subject::Buckets)?,
        ["amplifybackend:ListS3Buckets:None", "s3:ListBuckets:None"]
    );
    assert_eq!(names(Subject::Certificates)?, Vec::<String>::new());
    for subject in Subject::ALL {
        let roots = planned_roots(&catalog, subject).map_err(Reason::as_str)?;
        assert_eq!(
            root_operations(&roots).map_err(Reason::as_str)?.is_none(),
            roots.is_empty(),
            "{subject:?}"
        );
    }
    Ok(())
}

#[test]
fn root_operations_dedups_and_never_means_all_when_there_are_none() -> TestResult {
    assert_eq!(root_operations(&[]), Ok(None));
    let branched = [
        root("ec2", "DescribeVpcs", Some("a"))?,
        root("ec2", "DescribeVpcs", Some("b"))?,
        root("ec2", "DescribeVpcs", None)?,
    ];
    assert_eq!(
        root_operations(&branched),
        Ok(Some(vec![(
            ServiceId::parse("ec2")?,
            OperationId::parse("DescribeVpcs")?
        )]))
    );
    let many = (0..=MAX_SCOPE_OPERATIONS)
        .map(|index| root("ec2", &format!("Describe{index}"), None))
        .collect::<TestResult<Vec<_>>>()?;
    assert_eq!(root_operations(&many), Err(Reason::UnsupportedSchema));
    assert!(root_operations(many.get(1..).ok_or("most")?).is_ok_and(|ops| ops.is_some()));
    Ok(())
}

#[test]
fn key_outcomes_classify_every_scope_outcome() {
    assert_eq!(key_outcome(ScopeOutcome::Complete), KeyOutcome::Complete);
    assert_eq!(key_outcome(ScopeOutcome::Partial), KeyOutcome::Partial);
    for other in [
        ScopeOutcome::Failed,
        ScopeOutcome::Inaccessible,
        ScopeOutcome::Unsupported,
        ScopeOutcome::Unobserved,
    ] {
        assert_eq!(key_outcome(other), KeyOutcome::Other);
    }
}

#[test]
fn coverage_folds_each_pair_over_every_planned_key() -> TestResult {
    let kind = kind()?;
    let first = root("ec2", "DescribeInstances", None)?;
    let second = root("ec2", "DescribeInstanceImageMetadata", None)?;
    let branched = root("ec2", "DescribeInstances", Some("b1"))?;
    let planned = [first.clone(), second.clone()];
    let complete = ScopeOutcome::Complete;
    let rows = [
        row(A, "us-east-1", &first, complete)?,
        row(A, "us-east-1", &second, complete)?,
        row(A, "us-west-2", &first, complete)?,
        row(B, "us-east-1", &first, ScopeOutcome::Partial)?,
        row(B, "us-east-1", &second, ScopeOutcome::Failed)?,
        row(B, "eu-west-1", &first, ScopeOutcome::Unobserved)?,
        row(B, "eu-west-1", &second, complete)?,
    ];
    assert_eq!(
        coverages(&captured_coverage(&rows, &planned, &kind)),
        [
            (
                A.to_owned(),
                "us-east-1".to_owned(),
                CapturedCoverage::Complete
            ),
            (A.to_owned(), "us-west-2".to_owned(), MISSING),
            (
                B.to_owned(),
                "eu-west-1".to_owned(),
                CapturedCoverage::Unknown(CoverageFailure::Failed)
            ),
            (
                B.to_owned(),
                "us-east-1".to_owned(),
                CapturedCoverage::Unknown(CoverageFailure::Partial)
            ),
        ]
    );
    let planned_copy = [branched.clone()];
    let unbranched = [row(A, "us-east-1", &first, complete)?];
    assert_eq!(
        coverages(&captured_coverage(&unbranched, &planned_copy, &kind)),
        [(A.to_owned(), "us-east-1".to_owned(), MISSING)]
    );
    let with_branch = [row(A, "us-east-1", &branched, complete)?];
    assert_eq!(
        coverages(&captured_coverage(&with_branch, &planned_copy, &kind)),
        [(
            A.to_owned(),
            "us-east-1".to_owned(),
            CapturedCoverage::Complete
        )]
    );
    assert!(captured_coverage(&[], &planned_copy, &kind).is_empty());
    Ok(())
}

#[test]
fn early_gate_refuses_nothing_observed_then_anything_incomplete() -> TestResult {
    let kind = kind()?;
    let scope = |coverage| -> TestResult<CapturedScope> {
        Ok(CapturedScope::new(
            AccountId::parse(A)?,
            Region::parse("us-east-1")?,
            kind.clone(),
            coverage,
        ))
    };
    assert_eq!(early_gate(&[]), Some(Reason::NotSwept));
    assert_eq!(early_gate(&[scope(CapturedCoverage::Complete)?]), None);
    assert_eq!(
        early_gate(&[scope(CapturedCoverage::Complete)?, scope(MISSING)?]),
        Some(Reason::CoverageIncomplete)
    );
    Ok(())
}

fn key(account: &str, region: &str, id: &str) -> TestResult<ResourceKey> {
    Ok(ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        kind: kind()?,
        id: ResourceId::parse(id)?,
    })
}

#[test]
fn orphan_pairs_become_missing_scope_and_observed_pairs_stay() -> TestResult {
    let kind = kind()?;
    let observed = vec![CapturedScope::new(
        AccountId::parse(A)?,
        Region::parse("us-east-1")?,
        kind.clone(),
        CapturedCoverage::Complete,
    )];
    let resources = [
        key(A, "us-east-1", "i-1")?,
        key(A, "global", "i-2")?,
        key(B, "us-east-1", "i-3")?,
        key(B, "us-east-1", "i-4")?,
    ];
    assert_eq!(
        coverages(&captured_scopes(observed, &resources, &kind)),
        [
            (
                A.to_owned(),
                "us-east-1".to_owned(),
                CapturedCoverage::Complete
            ),
            (A.to_owned(), "global".to_owned(), MISSING),
            (B.to_owned(), "us-east-1".to_owned(), MISSING),
        ]
    );
    assert_eq!(
        captured_detail(),
        CapturedDetail::Missing(DetailMissingReason::NotCaptured)
    );
    Ok(())
}

fn contract(catalog: &RuntimeCatalog<'_>) -> NativeReadContract {
    NativeReadContract {
        endpoint_host: "fixture".to_owned(),
        endpoint_port: 5432,
        catalog_digest: *catalog.source_digest(),
        database_name: "inventory".to_owned(),
        database_oid: 1,
        collation: "C".to_owned(),
        collation_version: None,
        collation_provider: "libc".to_owned(),
        locale: Some("C".to_owned()),
        actual_collation_version: None,
    }
}

fn record(text: &str) -> TestResult<Record> {
    let mut builder = RecordBuilder::new(
        text.len()
            .saturating_add(1_024)
            .min(inventory_core::record::MAX_RECORD_BYTES),
        8,
        4,
    )?;
    builder.begin_map(None)?;
    builder.scalar(
        Some(KeyRef::Field(FieldId::new(13_214)?)),
        ValueRef::Text(text),
    )?;
    builder.end()?;
    Ok(builder.finish()?)
}

#[test]
fn complete_capture_empty_is_coverage_incomplete() -> TestResult {
    let catalog = catalog()?;
    let registration =
        subject_registration(&catalog, Subject::Instances).map_err(|error| error.to_string())?;
    let kind = kind()?;
    assert_eq!(
        complete_capture(contract(&catalog), &registration, &kind, Vec::new(), Vec::new())
            .err(),
        Some(Reason::CoverageIncomplete)
    );
    Ok(())
}

#[test]
fn complete_capture_incomplete_scope_is_coverage_incomplete() -> TestResult {
    let catalog = catalog()?;
    let registration =
        subject_registration(&catalog, Subject::Instances).map_err(|error| error.to_string())?;
    let kind = kind()?;
    let observed = vec![CapturedScope::new(
        AccountId::parse(A)?,
        Region::parse("us-east-1")?,
        kind.clone(),
        CapturedCoverage::Unknown(CoverageFailure::Partial),
    )];
    assert_eq!(
        complete_capture(contract(&catalog), &registration, &kind, observed, Vec::new()).err(),
        Some(Reason::CoverageIncomplete)
    );
    Ok(())
}

#[test]
fn catalog_digest_must_be_the_embedded_catalog_s() -> TestResult {
    let catalog = catalog()?;
    let mut stored = contract(&catalog);
    assert!(catalog_matches(&stored, &catalog));
    stored.catalog_digest = [9; 32];
    assert!(!catalog_matches(&stored, &catalog));
    Ok(())
}

#[test]
fn capture_limits_name_scopes_first_then_bytes() -> TestResult {
    let catalog = catalog()?;
    let kind = kind()?;
    let registration =
        subject_registration(&catalog, Subject::Instances).map_err(|error| error.to_string())?;
    let observed = (0..MAX_CAPTURED_SCOPES)
        .map(|index| -> TestResult<CapturedScope> {
            Ok(CapturedScope::new(
                AccountId::parse(&format!("{index:012}"))?,
                Region::parse("us-east-1")?,
                kind.clone(),
                CapturedCoverage::Complete,
            ))
        })
        .collect::<TestResult<Vec<_>>>()?;
    let orphan = vec![(key(B, "eu-west-1", "i-orphan")?, record("x")?)];
    assert_eq!(
        build_capture(
            contract(&catalog),
            &registration,
            &kind,
            observed.clone(),
            orphan
        )
        .err(),
        Some(Reason::TooManyScopes)
    );
    let held = vec![(key("000000000001", "us-east-1", "i-held")?, record("x")?)];
    assert!(build_capture(contract(&catalog), &registration, &kind, observed, held).is_ok());

    let big = "x".repeat(16_000_000);
    let resources = (0..5)
        .map(|index| Ok((key(A, "us-east-1", &format!("i-{index}"))?, record(&big)?)))
        .collect::<TestResult<Vec<_>>>()?;
    let scan = resources
        .iter()
        .try_fold((0, 0), |(rows, bytes), (key, record)| {
            capture_decision::scan_step(
                rows,
                bytes,
                resource_charge(key, record),
                MAX_CAPTURED_RESOURCES,
                MAX_CAPTURED_BYTES,
            )
        });
    assert_eq!(scan, Err(Reason::TooLarge));
    let one = vec![CapturedScope::new(
        AccountId::parse(A)?,
        Region::parse("us-east-1")?,
        kind.clone(),
        CapturedCoverage::Complete,
    )];
    assert_eq!(
        build_capture(
            contract(&catalog),
            &registration,
            &kind,
            one.clone(),
            resources
        )
        .err(),
        Some(Reason::TooLarge)
    );
    let mut broken = contract(&catalog);
    broken.endpoint_host.clear();
    assert_eq!(
        build_capture(broken, &registration, &kind, one, Vec::new()).err(),
        Some(Reason::DbUnavailable)
    );
    Ok(())
}

#[test]
fn resource_charge_is_the_key_and_record_bytes() -> TestResult {
    let key = key(A, "us-east-1", "i-1")?;
    let record = record("abc")?;
    assert_eq!(
        resource_charge(&key, &record),
        12 + 9 + Subject::Instances.catalog_kind().len() + 3 + record.as_bytes().len()
    );
    Ok(())
}

#[test]
fn read_refusals_are_only_expiry_and_the_resource_budget() {
    assert_eq!(
        read_refusal(&NativeReadError::SnapshotExpired),
        Some(Reason::SnapshotExpired)
    );
    assert_eq!(
        read_refusal(&NativeReadError::ResourceBudget),
        Some(Reason::TooLarge)
    );
    assert_eq!(read_refusal(&NativeReadError::Contract), None);
    assert_eq!(read_refusal(&NativeReadError::PageBudget), None);
}

fn arbitrary_rows() -> impl Strategy<Value = Vec<(u8, u8, u8, u8)>> {
    proptest::collection::vec((0_u8..3, 0_u8..2, 0_u8..3, 0_u8..6), 0..24)
}

const OUTCOMES: [ScopeOutcome; 6] = [
    ScopeOutcome::Complete,
    ScopeOutcome::Partial,
    ScopeOutcome::Failed,
    ScopeOutcome::Inaccessible,
    ScopeOutcome::Unsupported,
    ScopeOutcome::Unobserved,
];

fn rows_from(
    spec: &[(u8, u8, u8, u8)],
    roots: &[PlannedRoot],
) -> TestResult<Vec<StoredScopeOutcome>> {
    let accounts = [A, B, "333333333333"];
    let regions = ["us-east-1", "global"];
    spec.iter()
        .map(|(account, region, root, outcome)| {
            row(
                accounts.get(usize::from(*account)).ok_or("account")?,
                regions.get(usize::from(*region)).ok_or("region")?,
                roots.get(usize::from(*root)).ok_or("root")?,
                *OUTCOMES.get(usize::from(*outcome)).ok_or("outcome")?,
            )
        })
        .collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn coverage_matches_the_reference_fold_in_any_order(spec in arbitrary_rows(), planned_count in 0_usize..3, rotate in 0_usize..24) {
        let roots = vec![
            root("ec2", "DescribeInstances", None).map_err(|e| TestCaseError::fail(e.to_string()))?,
            root("ec2", "DescribeInstanceImageMetadata", None).map_err(|e| TestCaseError::fail(e.to_string()))?,
            root("ec2", "DescribeInstances", Some("b1")).map_err(|e| TestCaseError::fail(e.to_string()))?,
        ];
        let kind = kind().map_err(|e| TestCaseError::fail(e.to_string()))?;
        let rows = rows_from(&spec, &roots).map_err(|e| TestCaseError::fail(e.to_string()))?;
        let planned = roots.get(..planned_count).ok_or_else(|| TestCaseError::fail("planned"))?;
        let folded = captured_coverage(&rows, planned, &kind);
        let mut rotated = rows.clone();
        if !rotated.is_empty() {
            let by = rotate.checked_rem(rotated.len()).unwrap_or(0);
            rotated.rotate_left(by);
            rotated.reverse();
        }
        prop_assert_eq!(&captured_coverage(&rotated, planned, &kind), &folded);
        for scope in &folded {
            let pair = rows.iter().filter(|row| &row.account == scope.account() && &row.region == scope.region()).collect::<Vec<_>>();
            prop_assert!(!pair.is_empty());
            let missing = planned.iter().any(|root| !pair.iter().any(|row| {
                row.service == root.service && row.operation == root.operation
                    && planned_key(&row.account, &row.region, root).is_some_and(|key| *key == *row.scope_key)
            }));
            let expected = if missing {
                MISSING
            } else if pair.iter().any(|row| row.outcome == ScopeOutcome::Partial) {
                CapturedCoverage::Unknown(CoverageFailure::Partial)
            } else if pair.iter().any(|row| row.outcome != ScopeOutcome::Complete) {
                CapturedCoverage::Unknown(CoverageFailure::Failed)
            } else {
                CapturedCoverage::Complete
            };
            prop_assert_eq!(scope.coverage(), expected);
        }
        let pairs = rows.iter().map(|row| (row.account.clone(), row.region.clone())).collect::<BTreeSet<_>>();
        prop_assert_eq!(folded.len(), pairs.len());
    }

    #[test]
    fn orphans_are_never_complete(spec in arbitrary_rows(), extra in proptest::collection::vec((0_u8..3, 0_u8..2), 0..8)) {
        let kind = kind().map_err(|e| TestCaseError::fail(e.to_string()))?;
        let roots = vec![root("ec2", "DescribeInstances", None).map_err(|e| TestCaseError::fail(e.to_string()))?; 3];
        let rows = rows_from(&spec, &roots).map_err(|e| TestCaseError::fail(e.to_string()))?;
        let observed = captured_coverage(&rows, roots.get(..1).unwrap_or_default(), &kind);
        let observed_pairs = observed.iter().map(|scope| (scope.account().clone(), scope.region().clone())).collect::<BTreeSet<_>>();
        let accounts = [A, B, "333333333333"];
        let regions = ["us-east-1", "global"];
        let resources = extra.iter().enumerate().map(|(index, (account, region))| {
            key(accounts.get(usize::from(*account)).copied().unwrap_or(A), regions.get(usize::from(*region)).copied().unwrap_or("global"), &format!("i-{index}"))
        }).collect::<TestResult<Vec<_>>>().map_err(|e| TestCaseError::fail(e.to_string()))?;
        let all = captured_scopes(observed.clone(), &resources, &kind);
        for scope in &all {
            let pair = (scope.account().clone(), scope.region().clone());
            if !observed_pairs.contains(&pair) {
                prop_assert_eq!(scope.coverage(), MISSING);
            }
        }
        prop_assert!(observed.iter().all(|scope| all.contains(scope)));
        prop_assert!(resources.iter().all(|key| all.iter().any(|scope| scope.account() == &key.account && scope.region() == &key.region)));
    }
}
