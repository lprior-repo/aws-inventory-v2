use super::*;
type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn observed_sweep_parity_rejects_missing_keys_and_accepts_exact_observation() -> TestResult {
    let expected = BTreeMap::from([(
        "AWS::S3::Bucket".to_owned(),
        BTreeSet::from([("a".to_owned(), "r".to_owned(), "bucket-1".to_owned())]),
    )]);
    assert_eq!(missing_observed_keys(&expected, &Keys::new())?, 1);
    assert_eq!(missing_observed_keys(&expected, &expected)?, 0);
    Ok(())
}

pub(super) fn compare_keys(expected: &Keys, actual: &Keys) -> Result<(), HarnessError> {
    compare(expected, actual, &counts_for(actual))
}

fn counts_for(actual: &Keys) -> Counts {
    actual
        .iter()
        .map(|(kind, identities)| (kind.clone(), identities.len()))
        .collect()
}

fn compare_against_baseline(
    required: Keys,
    mut actual: Keys,
    baseline: &Baseline,
    output: &mut Vec<u8>,
) -> Result<(), HarnessError> {
    let mut counts = counts_for(&actual);
    let expected = Expected {
        required,
        deferred: Keys::new(),
    };
    snapshot::relevant(&mut actual, &mut counts, baseline, &expected, output)?;
    compare(&expected.required, &actual, &counts)
}

#[test]
fn given_misleading_log_fields_when_verified_then_only_terminal_summary_counts() -> TestResult {
    assert!(
        zero(
            "debug failed=0\nresource_writes_scope=invocation failed=2",
            "failed"
        )
        .is_err()
    );
    assert!(
        zero(
            "resource_writes_scope=invocation resource_writes=1 failed=0",
            "resource_writes"
        )
        .is_err()
    );
    assert!(
        zero(
            "resource_writes_scope=invocation resource_writes=00junk",
            "resource_writes"
        )
        .is_err()
    );
    assert!(zero("failed=0", "failed").is_err());
    zero(
        "resource_writes_scope=invocation failed=2\nresource_writes_scope=invocation failed=0",
        "failed",
    )?;
    Ok(())
}

#[test]
fn given_equal_counts_but_wrong_identity_when_compared_then_verification_fails() -> TestResult {
    let expected = oracle_keys("resource\tkind\taccount\tregion\tseeded\n")?;
    let wrong = oracle_keys("resource\tkind\taccount\tregion\tother\n")?;
    assert!(compare_keys(&expected, &wrong).is_err());
    assert!(compare_keys(&expected, &Keys::new()).is_err());
    compare_keys(&expected, &expected)?;
    Ok(())
}

#[test]
fn given_count_mismatch_when_verified_then_error_names_kind_count_and_first_five_ids() -> TestResult
{
    let expected = oracle_keys(concat!(
        "resource\tAWS::EC2::VPC\ta\tr\tvpc-1\n",
        "resource\tAWS::EC2::VPC\ta\tr\tvpc-2\n",
        "resource\tAWS::EC2::VPC\ta\tr\tvpc-3\n",
        "resource\tAWS::EC2::VPC\ta\tr\tvpc-4\n",
        "resource\tAWS::EC2::VPC\ta\tr\tvpc-5\n",
        "resource\tAWS::EC2::VPC\ta\tr\tvpc-6\n",
    ))?;
    let error = compare_keys(&expected, &Keys::new())
        .err()
        .ok_or("a count mismatch passed")?;
    assert_eq!(
        error.to_string(),
        concat!(
            "seeded identities/counts differ for 1 of 1 kinds: AWS::EC2::VPC ",
            "expected=6 actual=0 missing=[a/r/vpc-1, a/r/vpc-2, a/r/vpc-3, a/r/vpc-4, ",
            "a/r/vpc-5, +1 more] unexpected=[]",
        )
    );
    Ok(())
}

#[test]
fn given_malformed_empty_or_duplicate_oracle_when_parsed_then_verification_refuses_vacuous_success()
{
    [
        "",
        "resource\tkind\taccount\tregion\t",
        "resource\tkind\taccount\tregion\tid\nresource\tkind\taccount\tregion\tid",
        "unexpected\tx",
    ]
    .iter()
    .for_each(|text| assert!(oracle_keys(text).is_err()));
}

#[test]
fn given_edge_with_empty_endpoint_when_parsed_then_oracle_is_malformed() -> TestResult {
    let base = "resource\tkind\taccount\tregion\tid\n";
    let good = format!("{base}edge\tkind\tid\tcontains\tkind\tchild\n");
    assert_eq!(oracle_keys(&good)?, oracle_keys(base)?);
    let invalid = format!("{base}edge\tkind\tid\tcontains\tkind\t\n");
    let error = oracle_keys(&invalid)
        .err()
        .ok_or("accepted an empty edge endpoint")?;
    assert_eq!(error.to_string(), "malformed seed oracle row");
    Ok(())
}

#[test]
fn given_seeded_edge_when_observed_then_only_exact_endpoint_edges_match() -> TestResult {
    let oracle = concat!(
        "resource\tAWS::EC2::Subnet\ta\tr-east\tsubnet-1\n",
        "resource\tAWS::EC2::VPC\ta\tr-east\tvpc-1\n",
        "edge\tAWS::EC2::Subnet\tsubnet-1\tIN_VPC\tAWS::EC2::VPC\tvpc-1\n",
    );
    let observed = oracle_keys(oracle)?;
    let expected = oracle_edges(oracle, &observed)?;
    assert_seed_edge_exactness(&expected, &observed)?;
    let edge = expected.iter().next().ok_or("seed edge oracle was empty")?;
    let stale_source = without_seed_endpoint(&observed, &edge.from)?;
    assert_stale_edge_endpoint_fails(&expected, &stale_source, "stale source endpoint")?;
    let stale_target = without_seed_endpoint(&observed, &edge.to)?;
    assert_stale_edge_endpoint_fails(&expected, &stale_target, "stale target endpoint")?;
    Ok(())
}

fn assert_seed_edge_exactness(expected: &SeedEdges, observed: &Keys) -> TestResult {
    let edge = expected
        .iter()
        .next()
        .cloned()
        .ok_or("seed edge oracle was empty")?;
    compare_observed_seed_edges_with_origin(expected, expected, observed, false)?;
    assert!(observed_endpoint(&edge.from, observed));
    assert!(observed_endpoint(&edge.to, observed));
    assert_seed_edge_decoys(expected, observed, &edge)?;
    assert_seed_edge_contradictions(expected, observed, &edge)?;
    Ok(())
}

fn assert_seed_edge_decoys(expected: &SeedEdges, observed: &Keys, edge: &SeedEdge) -> TestResult {
    let decoys = BTreeSet::from([
        SeedEdge {
            from: EdgeEndpoint {
                account: "b".into(),
                ..edge.from.clone()
            },
            ..edge.clone()
        },
        SeedEdge {
            from: EdgeEndpoint {
                region: "r-west".into(),
                ..edge.from.clone()
            },
            ..edge.clone()
        },
        SeedEdge {
            to: EdgeEndpoint {
                account: "b".into(),
                ..edge.to.clone()
            },
            ..edge.clone()
        },
        SeedEdge {
            to: EdgeEndpoint {
                region: "r-west".into(),
                ..edge.to.clone()
            },
            ..edge.clone()
        },
    ]);
    let missing = compare_observed_seed_edges_with_origin(expected, &decoys, observed, false)
        .err()
        .ok_or("account/region decoys satisfied the seeded edge")?;
    assert!(
        missing
            .to_string()
            .contains("sweep did not persist 1 seeded edges")
    );
    let with_decoys = expected.union(&decoys).cloned().collect();
    compare_observed_seed_edges_with_origin(expected, &with_decoys, observed, false)?;
    Ok(())
}

fn assert_seed_edge_contradictions(
    expected: &SeedEdges,
    observed: &Keys,
    edge: &SeedEdge,
) -> TestResult {
    let contradictory = SeedEdge {
        relation: "PEER".into(),
        ..edge.clone()
    };
    let error = compare_observed_seed_edges_with_origin(
        expected,
        &BTreeSet::from([edge.clone(), contradictory]),
        observed,
        false,
    )
    .err()
    .ok_or("contradictory relation on an explicit endpoint pair passed")?;
    assert!(error.to_string().contains("contradictory edges"));
    let missing =
        compare_observed_seed_edges_with_origin(expected, &BTreeSet::new(), observed, false)
            .err()
            .ok_or("missing explicitly seeded edge passed")?;
    assert!(
        missing
            .to_string()
            .contains("current-sweep absence is unverified")
    );
    compare_observed_seed_edges_with_origin(expected, expected, observed, false)?;
    Ok(())
}

fn without_seed_endpoint(
    observed: &Keys,
    endpoint: &EdgeEndpoint,
) -> Result<Keys, Box<dyn std::error::Error>> {
    let mut remaining = observed.clone();
    let identities = remaining
        .get_mut(&endpoint.kind)
        .ok_or("seed endpoint kind was not observed")?;
    if !identities.remove(&(
        endpoint.account.clone(),
        endpoint.region.clone(),
        endpoint.id.clone(),
    )) {
        return Err("seed endpoint identity was not observed".into());
    }
    Ok(remaining)
}

fn assert_stale_edge_endpoint_fails(
    expected: &SeedEdges,
    observed: &Keys,
    context: &str,
) -> TestResult {
    let error = compare_observed_seed_edges_with_origin(expected, expected, observed, false)
        .err()
        .ok_or_else(|| format!("{context} passed"))?;
    assert!(error.to_string().contains("endpoint was not observed"));
    Ok(())
}

#[test]
fn given_elbv2_target_group_vpc_edge_when_compared_then_exact_seeded_pair_passes() -> TestResult {
    let oracle = concat!(
        "resource\tAWS::ElasticLoadBalancingV2::TargetGroup\ta\teast\ttg-1\n",
        "resource\tAWS::EC2::VPC\ta\teast\tvpc-1\n",
        "edge\tAWS::ElasticLoadBalancingV2::TargetGroup\ttg-1\tIN_VPC\tAWS::EC2::VPC\tvpc-1\n",
    );
    let resources = oracle_keys(oracle)?;
    let expected = oracle_edges(oracle, &resources)?;
    compare_observed_seed_edges_with_origin(&expected, &expected, &resources, false)?;
    Ok(())
}

#[test]
fn given_seed_edge_endpoint_missing_or_ambiguous_when_resolved_then_oracle_fails_closed()
-> TestResult {
    let absent = concat!(
        "resource\tsubnet\ta	r\tsubnet-1\n",
        "edge\tsubnet\tsubnet-1\tIN_VPC\tvpc\tvpc-1\n",
    );
    let resources = oracle_keys(absent)?;
    assert!(oracle_edges(absent, &resources).is_err());

    let ambiguous = concat!(
        "resource\tsubnet\ta	r-east\tsubnet-1\n",
        "resource\tsubnet\ta\tr-west\tsubnet-1\n",
        "resource\tvpc\ta\tr-east\tvpc-1\n",
        "edge\tsubnet\tsubnet-1\tIN_VPC\tvpc\tvpc-1\n",
    );
    let resolved_resources = oracle_keys(ambiguous)?;
    let error = oracle_edges(ambiguous, &resolved_resources)
        .err()
        .ok_or("ambiguous endpoint identity was accepted")?;
    assert!(error.to_string().contains("ambiguous"));
    Ok(())
}

#[test]
fn given_unlisted_kind_in_delta_when_compared_then_first_five_unexpected_ids_are_named()
-> TestResult {
    let expected = oracle_keys("resource\tlisted\ta\tr\tid\n")?;
    let actual = oracle_keys(concat!(
        "resource\tlisted\ta\tr\tid\n",
        "resource\tunlisted\ta\tr\tone\nresource\tunlisted\ta\tr\ttwo\n",
        "resource\tunlisted\ta\tr\tthree\nresource\tunlisted\ta\tr\tfour\n",
        "resource\tunlisted\ta\tr\tfive\nresource\tunlisted\ta\tr\tsix\n",
    ))?;
    let error = compare_keys(&expected, &actual)
        .err()
        .ok_or("unlisted kind passed")?;
    assert_eq!(
        error.to_string(),
        concat!(
            "seeded identities/counts differ for 1 of 2 kinds: unlisted expected=0 actual=6 ",
            "missing=[] unexpected=[a/r/five, a/r/four, a/r/one, a/r/six, a/r/three, +1 more]"
        )
    );
    Ok(())
}

#[test]
fn given_secret_in_child_log_when_reporting_then_only_numeric_metrics_escape() {
    let log = "password=hunter2\nresource_writes_scope=invocation failed=3 unsupported=9 database=postgres://secret";
    assert_eq!(outcome(log), "unsupported=9 failed=3");
}

#[test]
fn given_preseed_defaults_when_comparing_full_identity_delta_then_only_new_seeded_resources_match()
-> TestResult {
    let baseline = Baseline(oracle_keys("resource\tkind\ta\tr\timplicit\n")?);
    let actual = oracle_keys("resource\tkind\ta\tr\timplicit\nresource\tkind\ta\tr\tseeded\n")?;
    let expected = oracle_keys("resource\tkind\ta\tr\tseeded\n")?;
    compare_against_baseline(expected.clone(), actual, &baseline, &mut Vec::new())?;
    let unexpected = oracle_keys(
        "resource\tkind\ta\tr\timplicit\nresource\tkind\ta\tr\tseeded\nresource\tkind\ta\tr\tunexpected\n",
    )?;
    let error = compare_against_baseline(expected, unexpected, &baseline, &mut Vec::new())
        .err()
        .ok_or("unexpected post-seed identity passed")?;
    assert!(error.to_string().contains("a/r/unexpected"));
    Ok(())
}

#[test]
fn given_same_id_in_distinct_scopes_when_subtracting_then_account_region_and_kind_are_preserved()
-> TestResult {
    let baseline = Baseline(oracle_keys("resource\tkind\ta\tr\tid\n")?);
    let actual = oracle_keys(
        "resource\tkind\ta\tr\tid\nresource\tkind\tb\tr\tid\nresource\tkind\ta\ts\tid\nresource\tother\ta\tr\tid\n",
    )?;
    let expected = oracle_keys(
        "resource\tkind\tb\tr\tid\nresource\tkind\ta\ts\tid\nresource\tother\ta\tr\tid\n",
    )?;
    compare_against_baseline(expected, actual, &baseline, &mut Vec::new())?;
    Ok(())
}

#[test]
fn given_oracle_identity_already_present_before_seed_when_delta_is_verified_then_it_counts()
-> TestResult {
    let expected = oracle_keys("resource\tkind\ta\tr\tseeded\n")?;
    let baseline = Baseline(oracle_keys("resource\tkind\ta\tr\tseeded\n")?);
    let actual = oracle_keys("resource\tkind\ta\tr\tseeded\n")?;
    let mut output = Vec::new();
    compare_against_baseline(expected.clone(), actual, &baseline, &mut output)?;
    assert_eq!(String::from_utf8(output)?, "preexisting kind a/r/seeded\n");
    let mut next_output = Vec::new();
    let error = compare_against_baseline(expected, Keys::new(), &baseline, &mut next_output)
        .err()
        .ok_or("deleted baseline identity passed")?;
    assert!(error.to_string().contains("missing=[a/r/seeded]"));
    assert!(next_output.is_empty());
    Ok(())
}

#[test]
fn given_sql_count_disagrees_with_distinct_ids_when_verified_then_equal_identity_sets_do_not_pass()
-> TestResult {
    let expected = Expected {
        required: oracle_keys("resource\tkind\ta\tr\tseeded\n")?,
        deferred: Keys::new(),
    };
    let mut actual = oracle_keys("resource\tkind\ta\tr\tseeded\nresource\tkind\ta\tr\tdefault\n")?;
    let baseline = Baseline(oracle_keys(
        "resource\tkind\ta\tr\tdefault\nresource\tkind\ta\tr\tgone\n",
    )?);
    let mut counts = Counts::from([("kind".into(), 3)]);
    snapshot::relevant(
        &mut actual,
        &mut counts,
        &baseline,
        &expected,
        &mut Vec::new(),
    )?;
    let error = compare(&expected.required, &actual, &counts)
        .err()
        .ok_or("count comparison discarded the SQL count")?;
    assert_eq!(
        error.to_string(),
        "seeded identities/counts differ for 1 of 1 kinds: kind expected=1 actual=2 missing=[] unexpected=[]"
    );
    Ok(())
}

#[test]
fn given_service_created_oracle_row_when_compared_then_its_identity_is_still_required() -> TestResult
{
    let expected =
        oracle_keys("resource\tAWS::Connect::ContactFlow\ta\tr\tflow\tservice-created\n")?;
    let missing = compare_keys(&expected, &Keys::new())
        .err()
        .ok_or("service-created resource was excluded from verification")?;
    assert!(missing.to_string().contains("missing=[a/r/flow]"));
    compare_keys(
        &expected,
        &oracle_keys("resource\tAWS::Connect::ContactFlow\ta\tr\tflow\n")?,
    )?;
    Ok(())
}

struct ReportSession<'a> {
    output: &'a Path,
    stages: &'a mut Vec<&'static str>,
}

impl crate::e2e::workflow::Session for ReportSession<'_> {
    async fn stage(&mut self, stage: crate::e2e::workflow::Stage) -> Result<(), HarnessError> {
        self.stages.push(stage.name());
        if stage != crate::e2e::workflow::Stage::Counts {
            return Ok(());
        }
        let expected = oracle_keys("resource\tkind\ta\tr\tseeded\n");
        let plans = coverage_status::Plans::from([(
            "kind".into(),
            BTreeSet::from(["test:ListResources".into()]),
        )]);
        let mut evidence = coverage_status::Evidence::default();
        evidence.probe(
            "test:ListResources".into(),
            coverage_status::Probe::Complete,
        );
        report_then_verify(
            expected,
            async |_| {
                coverage_status::publish(self.output, &plans, &evidence, Selection::default())
            },
            async |item_expected| {
                if !self.output.is_file() {
                    return Err(HarnessError::invalid("counts started without report"));
                }
                compare_keys(&item_expected, &Keys::new())
            },
        )
        .await
    }

    async fn finish(self, interrupted: bool) -> Result<(), HarnessError> {
        self.stages
            .push(if interrupted { "interrupted" } else { "stop" });
        Ok(())
    }
}

#[tokio::test]
async fn given_missing_resource_when_stages_run_then_report_precedes_failed_counts_and_resweep_stops()
-> TestResult {
    let root = tempfile::tempdir()?;
    let output = root.path().join("coverage-status.report");
    let mut stages = Vec::new();
    let error = crate::e2e::workflow::drive(ReportSession {
        output: &output,
        stages: &mut stages,
    })
    .await
    .err()
    .ok_or("missing seeded identity passed")?;
    assert_eq!(
        error.to_string(),
        "seeded identities/counts differ for 1 of 1 kinds: kind expected=1 actual=0 missing=[a/r/seeded] unexpected=[]"
    );
    assert_eq!(
        stages,
        ["baseline", "seed", "sweep", "verify-counts", "stop"]
    );
    assert_eq!(
        std::fs::read_to_string(output)?,
        concat!(
            "totals\tcallable=1\temulator_verified=0\timplemented=1\n",
            "kind\timplemented\tempty: nothing seeded\n",
        )
    );
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn latest_sweep_never_inherits_an_older_completed_run() -> TestResult {
    use crate::postgres::{TestDatabase, admin_url};
    let database = TestDatabase::create(&admin_url()?).await?;
    let check = async {
        let mut connection = sqlx::postgres::PgConnection::connect(database.url()).await?;
        sqlx::raw_sql(
            "CREATE SCHEMA inventory;
             CREATE TABLE inventory.sweeps(sweep_id text, started_at bigint, ended_at bigint, completed bigint);",
        ).execute(&mut connection).await?;
        assert!(latest_sweep_id(database.url()).await.is_err());
        sqlx::query("INSERT INTO inventory.sweeps VALUES ('older',1,2,1)")
            .execute(&mut connection).await?;
        assert_eq!(latest_sweep_id(database.url()).await?, "older");
        sqlx::query("INSERT INTO inventory.sweeps VALUES ('newer',3,0,0)")
            .execute(&mut connection).await?;
        let error = latest_sweep_id(database.url()).await.err().ok_or("accepted an older completed sweep")?;
        assert!(error.to_string().contains("latest collector sweep is incomplete"));
        sqlx::query("UPDATE inventory.sweeps SET completed=1,ended_at=4 WHERE sweep_id='newer'")
            .execute(&mut connection).await?;
        assert_eq!(latest_sweep_id(database.url()).await?, "newer");
        connection.close().await?;
        Ok::<_,Box<dyn std::error::Error>>(())
    }.await;
    database.finish().await?;
    check
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_empty_disposable_database_when_cold_sweep_finishes_then_only_its_completed_sweep_is_admitted()
-> TestResult {
    use crate::postgres::{TestDatabase, admin_url};
    let database = TestDatabase::create(&admin_url()?).await?;
    let check = async {
        let pristine = pristine_database(&database).await?;
        assert_eq!(pristine.0, database.name());
        let mut connection = sqlx::postgres::PgConnection::connect(database.url()).await?;
        sqlx::raw_sql(
            "CREATE SCHEMA inventory;
             CREATE TABLE inventory.sweeps(sweep_id text,started_at bigint,ended_at bigint,completed bigint);",
        )
        .execute(&mut connection)
        .await?;
        let no_sweep = require_single_completed_sweep(database.url(), "cold")
            .await
            .err()
            .ok_or("empty sweep table was accepted")?;
        assert!(no_sweep.to_string().contains("exactly one matching completed sweep"));
        sqlx::query("INSERT INTO inventory.sweeps VALUES ('cold',1,2,1)")
            .execute(&mut connection)
            .await?;
        require_single_completed_sweep(database.url(), "cold").await?;
        sqlx::query("INSERT INTO inventory.sweeps VALUES ('extra',3,0,0)")
            .execute(&mut connection)
            .await?;
        assert!(require_single_completed_sweep(database.url(), "cold").await.is_err());
        assert!(pristine_database(&database).await.is_err());
        connection.close().await?;
        Ok::<_, Box<dyn std::error::Error>>(())
    }
    .await;
    database.finish().await?;
    check
}
#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn observed_first_sweep_checks_current_endpoints_and_exact_relations_on_the_real_pg_path()
-> TestResult {
    use crate::postgres::{TestDatabase, admin_url};
    let database = TestDatabase::create(&admin_url()?).await?;
    let other = TestDatabase::create(&admin_url()?).await?;
    let result = async {
        let pristine = pristine_database(&database).await?;
        let extra_pristine = pristine_database(&database).await?;
        let other_pristine = pristine_database(&other).await?;
        let coverage = edge_coverage()?;
        let root = tempfile::tempdir()?;
        let oracle = root.path().join("oracle.tsv");
        std::fs::write(&oracle, exact_edge_oracle())?;
        assert_rejects_foreign_pristine_token(&database, &oracle, &coverage, other_pristine)
            .await?;
        assert_dirty_database_rejected(&other).await?;
        create_first_sweep_fixture(&database).await?;
        assert_cold_edge_comparison(&database, &oracle, &coverage, pristine, extra_pristine)
            .await?;
        assert_warm_edge_comparison_is_unverified(&database, &oracle, &coverage).await
    }
    .await;
    let database_cleanup = database.finish().await;
    let other_cleanup = other.finish().await;
    result?;
    database_cleanup?;
    other_cleanup?;
    Ok(())
}

fn exact_edge_oracle() -> &'static str {
    concat!(
        "resource\tAWS::EC2::Subnet\ta\teast\ts1\n",
        "resource\tAWS::EC2::VPC\ta\teast\tv1\n",
        "resource\tAWS::ElasticLoadBalancingV2::TargetGroup\ta\teast\ttg1\n",
        "edge\tAWS::EC2::Subnet\ts1\tIN_VPC\tAWS::EC2::VPC\tv1\n",
        "edge\tAWS::ElasticLoadBalancingV2::TargetGroup\ttg1\tIN_VPC\tAWS::EC2::VPC\tv1\n",
    )
}

fn edge_coverage() -> Result<Coverage, HarnessError> {
    Coverage::load(
        &crate::e2e::workspace_root().join("catalog/aws-api.catalog"),
        &crate::e2e::workspace_root().join("crates/harness/seeds"),
        &["ec2".into(), "elastic-load-balancing-v2".into()],
    )
}

async fn assert_rejects_foreign_pristine_token(
    database: &crate::postgres::TestDatabase,
    oracle: &std::path::Path,
    coverage: &Coverage,
    other_pristine: PristineDatabase<'_>,
) -> TestResult {
    let error = observed_first_sweep(database, oracle, coverage, "cold", other_pristine)
        .await
        .err()
        .ok_or("foreign database pristine token was accepted")?;
    assert!(error.to_string().contains("different database"));
    Ok(())
}

async fn assert_dirty_database_rejected(database: &crate::postgres::TestDatabase) -> TestResult {
    let mut connection = sqlx::postgres::PgConnection::connect(database.url()).await?;
    sqlx::query("CREATE TABLE public.dirty_marker(id integer)")
        .execute(&mut connection)
        .await?;
    connection.close().await?;
    let error = pristine_database(database)
        .await
        .err()
        .ok_or("dirty disposable database produced a pristine token")?;
    assert!(error.to_string().contains("pristine owned database"));
    Ok(())
}

async fn create_first_sweep_fixture(database: &crate::postgres::TestDatabase) -> TestResult {
    let mut connection = sqlx::postgres::PgConnection::connect(database.url()).await?;
    sqlx::raw_sql(
        "CREATE SCHEMA inventory;
         CREATE TABLE inventory.sweeps(sweep_id text,started_at bigint,ended_at bigint,completed bigint);
         CREATE TABLE inventory.resource_scopes(kind text,account text,region text,id text,observed_sweep text);
         CREATE TABLE inventory.edges(from_account text,from_region text,from_kind text,from_id text,to_account text,to_region text,to_kind text,to_id text,relation text,source text);
         INSERT INTO inventory.sweeps VALUES('cold',1,2,1);
         INSERT INTO inventory.resource_scopes VALUES
           ('AWS::EC2::Subnet','a','east','s1','cold'),
           ('AWS::EC2::VPC','a','east','v1','cold'),
           ('AWS::ElasticLoadBalancingV2::TargetGroup','a','east','tg1','cold');
         INSERT INTO inventory.edges VALUES
           ('a','east','AWS::EC2::Subnet','s1','a','east','AWS::EC2::VPC','v1','IN_VPC','seed'),
           ('a','east','AWS::ElasticLoadBalancingV2::TargetGroup','tg1','a','east','AWS::EC2::VPC','v1','IN_VPC','seed');
         INSERT INTO inventory.edges
           SELECT 'other','other','unrelated','s1','other','other','unrelated','v1','UNRELATED','fixture'
           FROM generate_series(1,100001);",
    )
    .execute(&mut connection)
    .await?;
    connection.close().await?;
    Ok(())
}

async fn assert_cold_edge_comparison(
    database: &crate::postgres::TestDatabase,
    oracle: &std::path::Path,
    coverage: &Coverage,
    pristine: PristineDatabase<'_>,
    extra_pristine: PristineDatabase<'_>,
) -> TestResult {
    assert_extra_sweep_rejected(database, oracle, coverage, extra_pristine).await?;
    observed_first_sweep(database, oracle, coverage, "cold", pristine).await?;
    delete_seed_edge(database, "AWS::EC2::Subnet", "IN_VPC").await?;
    let missing = observed_first_sweep(database, oracle, coverage, "cold", pristine)
        .await
        .err()
        .ok_or("missing cold seeded relation passed")?;
    assert!(
        missing
            .to_string()
            .contains("sweep did not persist 1 seeded edges")
    );
    restore_seed_edge(database).await?;
    add_conflicting_edge(database).await?;
    let conflict = observed_first_sweep(database, oracle, coverage, "cold", pristine)
        .await
        .err()
        .ok_or("conflicting cold relation passed")?;
    assert!(conflict.to_string().contains("contradictory edges"));
    delete_seed_edge(database, "AWS::EC2::Subnet", "PEER").await?;
    observed_first_sweep(database, oracle, coverage, "cold", pristine).await?;
    Ok(())
}

async fn assert_extra_sweep_rejected(
    database: &crate::postgres::TestDatabase,
    oracle: &std::path::Path,
    coverage: &Coverage,
    pristine: PristineDatabase<'_>,
) -> TestResult {
    let mut connection = sqlx::postgres::PgConnection::connect(database.url()).await?;
    sqlx::query("INSERT INTO inventory.sweeps VALUES('extra',3,0,0)")
        .execute(&mut connection)
        .await?;
    connection.close().await?;
    let error = observed_first_sweep(database, oracle, coverage, "cold", pristine)
        .await
        .err()
        .ok_or("extra sweep in disposable database was accepted")?;
    assert!(
        error
            .to_string()
            .contains("exactly one matching completed sweep")
    );
    let mut resolved_connection = sqlx::postgres::PgConnection::connect(database.url()).await?;
    sqlx::query("DELETE FROM inventory.sweeps WHERE sweep_id='extra'")
        .execute(&mut resolved_connection)
        .await?;
    resolved_connection.close().await?;
    Ok(())
}
async fn assert_warm_edge_comparison_is_unverified(
    database: &crate::postgres::TestDatabase,
    oracle: &std::path::Path,
    coverage: &Coverage,
) -> TestResult {
    let mut connection = sqlx::postgres::PgConnection::connect(database.url()).await?;
    sqlx::raw_sql(
        "INSERT INTO inventory.sweeps VALUES('warm',3,4,1);
         UPDATE inventory.resource_scopes SET observed_sweep='warm';",
    )
    .execute(&mut connection)
    .await?;
    connection.close().await?;
    let mut resolved_connection = sqlx::postgres::PgConnection::connect(database.url()).await?;
    sqlx::query("INSERT INTO inventory.resource_scopes VALUES('AWS::EC2::Subnet','a','east','unexpected','warm')")
        .execute(&mut resolved_connection)
        .await?;
    resolved_connection.close().await?;
    let identity_error = observed_sweep_parts(database.url(), oracle, coverage, "warm")
        .await
        .err()
        .ok_or("warm sweep accepted an unexpected resource identity")?;
    assert!(
        identity_error
            .to_string()
            .contains("identities/counts differ")
    );
    let mut resolved_connection = sqlx::postgres::PgConnection::connect(database.url()).await?;
    sqlx::query(
        "DELETE FROM inventory.resource_scopes WHERE kind='AWS::EC2::Subnet' AND id='unexpected'",
    )
    .execute(&mut resolved_connection)
    .await?;
    resolved_connection.close().await?;
    let evidence = observed_sweep_parts(database.url(), oracle, coverage, "warm").await?;
    assert!(
        matches!(evidence, EdgeEvidence::Unavailable(message) if message.contains("no sweep provenance"))
    );
    let error = observed_sweep(database.url(), oracle, coverage, "warm")
        .await
        .err()
        .ok_or("warm relationship parity passed without sweep provenance")?;
    assert!(error.to_string().contains("no sweep provenance"));
    Ok(())
}

async fn delete_seed_edge(
    database: &crate::postgres::TestDatabase,
    kind: &str,
    relation: &str,
) -> Result<(), sqlx::Error> {
    let mut connection = sqlx::postgres::PgConnection::connect(database.url()).await?;
    sqlx::query("DELETE FROM inventory.edges WHERE from_kind=$1 AND relation=$2")
        .bind(kind)
        .bind(relation)
        .execute(&mut connection)
        .await?;
    connection.close().await?;
    Ok(())
}

async fn restore_seed_edge(database: &crate::postgres::TestDatabase) -> Result<(), sqlx::Error> {
    let mut connection = sqlx::postgres::PgConnection::connect(database.url()).await?;
    sqlx::query("INSERT INTO inventory.edges VALUES('a','east','AWS::EC2::Subnet','s1','a','east','AWS::EC2::VPC','v1','IN_VPC','seed')")
        .execute(&mut connection)
        .await?;
    connection.close().await?;
    Ok(())
}

async fn add_conflicting_edge(database: &crate::postgres::TestDatabase) -> Result<(), sqlx::Error> {
    let mut connection = sqlx::postgres::PgConnection::connect(database.url()).await?;
    sqlx::query("INSERT INTO inventory.edges VALUES('a','east','AWS::EC2::Subnet','s1','a','east','AWS::EC2::VPC','v1','PEER','seed')")
        .execute(&mut connection)
        .await?;
    connection.close().await?;
    Ok(())
}
#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_seeded_edge_requires_current_endpoints_and_exact_relationship() -> TestResult {
    use crate::postgres::{TestDatabase, admin_url};
    let oracle = concat!(
        "resource\tsubnet\ta\teast\ts1\n",
        "resource\tvpc\ta\teast\tv1\n",
        "resource\tAWS::ElasticLoadBalancingV2::TargetGroup\ta\teast\ttg1\n",
        "edge\tsubnet\ts1\tIN_VPC\tvpc\tv1\n",
        "edge\tAWS::ElasticLoadBalancingV2::TargetGroup\ttg1\tIN_VPC\tvpc\tv1\n",
    );
    let observed = oracle_keys(oracle)?;
    let expected = oracle_edges(oracle, &observed)?;
    let database = TestDatabase::create(&admin_url()?).await?;
    let check = async {
        let mut db = sqlx::postgres::PgConnection::connect(database.url()).await?;
        create_seed_edge_table(&mut db).await?;
        insert_seed_edge(&mut db, "a", "east", "IN_VPC").await?;
        insert_seed_edge(&mut db, "b", "east", "IN_VPC").await?;
        insert_seed_edge(&mut db, "a", "west", "IN_VPC").await?;
        insert_target_group_edge(&mut db).await?;
        insert_stale_edges(&mut db).await?;
        let actual = observed_seed_edges(&mut db, &expected).await?;
        let comparable = comparable_seed_edges(&expected, &observed)?;
        assert_seed_edge_membership(&actual, &expected, &comparable)?;
        compare_observed_seed_edges_with_origin(&expected, &actual, &observed, false)?;

        sqlx::query("DELETE FROM inventory.edges WHERE from_kind='subnet' AND from_account='a' AND from_region='east' AND to_account='a' AND to_region='east' AND relation='IN_VPC'")
            .execute(&mut db).await?;
        let without_subnet = observed_seed_edges(&mut db, &expected).await?;
        let missing_subnet = compare_observed_seed_edges_with_origin(&expected, &without_subnet, &observed, false)
            .err().ok_or("target-group edge satisfied the subnet seed")?;
        assert!(missing_subnet.to_string().contains("sweep did not persist 1 seeded edges"));
        insert_seed_edge(&mut db, "a", "east", "IN_VPC").await?;
        sqlx::query("DELETE FROM inventory.edges WHERE from_kind='AWS::ElasticLoadBalancingV2::TargetGroup' AND relation='IN_VPC'")
            .execute(&mut db).await?;
        let without_target_group = observed_seed_edges(&mut db, &expected).await?;
        let missing_target_group = compare_observed_seed_edges_with_origin(&expected, &without_target_group, &observed, false)
            .err().ok_or("subnet edge satisfied the target-group seed")?;
        assert!(missing_target_group.to_string().contains("sweep did not persist 1 seeded edges"));
        insert_target_group_edge(&mut db).await?;
        insert_seed_edge(&mut db, "a", "east", "PEER").await?;
        let contradictory = observed_seed_edges(&mut db, &expected).await?;
        let error = compare_observed_seed_edges_with_origin(&expected, &contradictory, &observed, false)
            .err().ok_or("expected plus contradictory edge passed")?;
        assert!(error.to_string().contains("contradictory edges"));

        sqlx::query("DELETE FROM inventory.edges WHERE relation='PEER'")
            .execute(&mut db).await?;
        let recovered = observed_seed_edges(&mut db, &expected).await?;

        compare_observed_seed_edges_with_origin(&expected, &recovered, &observed, false)?;
        let unverified = verify_observed_edges(&mut db, &expected, &observed, false).await?;
        assert!(matches!(unverified, EdgeEvidence::Unavailable(message) if message.contains("no sweep provenance")));
        let subnet_edge = expected
            .iter()
            .find(|edge| edge.from.kind == "subnet")
            .ok_or("missing subnet seed edge")?;
        let stale_source = without_seed_endpoint(&observed, &subnet_edge.from)?;
        assert_stale_edge_endpoint_fails(&expected, &stale_source, "stale source endpoint")?;
        let stale_target = without_seed_endpoint(&observed, &subnet_edge.to)?;
        assert_stale_edge_endpoint_fails(&expected, &stale_target, "stale target endpoint")?;
        compare_observed_seed_edges_with_origin(&expected, &expected, &observed, true)?;
        let missing = BTreeSet::new();
        let missing_error = compare_observed_seed_edges_with_origin(
            &expected,
            &missing,
            &observed,
            true,
        )
        .err()
        .ok_or("missing cold-sweep edge passed")?;
        assert!(missing_error.to_string().contains("sweep did not persist"));
        db.close().await?;
        Ok::<_, Box<dyn std::error::Error>>(())
    }.await;
    database.finish().await?;
    check
}

fn assert_seed_edge_membership(
    actual: &SeedEdges,
    expected: &SeedEdges,
    comparable: &ComparableSeedEdges,
) -> TestResult {
    let missing = expected.difference(actual).cloned().collect::<Vec<_>>();
    let contradictory = contradictory_seed_edges(comparable, actual);
    if missing.is_empty() && contradictory.is_empty() {
        return Ok(());
    }
    Err(format!(
        "stored seeded-edge identities differ: missing={}, contradictory={}",
        missing.len(),
        contradictory.len()
    )
    .into())
}

async fn create_seed_edge_table(db: &mut sqlx::PgConnection) -> Result<(), sqlx::Error> {
    sqlx::raw_sql(
        "CREATE SCHEMA inventory;
         CREATE TABLE inventory.edges(from_account text,from_region text,from_kind text,from_id text,
            to_account text,to_region text,to_kind text,to_id text,relation text,source text);",
    )
    .execute(&mut *db)
    .await?;
    Ok(())
}

async fn insert_seed_edge(
    db: &mut sqlx::PgConnection,
    to_account: &str,
    to_region: &str,
    relation: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO inventory.edges VALUES('a','east','subnet','s1',$1,$2,'vpc','v1',$3,'same-source')",
    )
    .bind(to_account)
    .bind(to_region)
    .bind(relation)
    .execute(&mut *db)
    .await?;
    Ok(())
}

async fn insert_target_group_edge(db: &mut sqlx::PgConnection) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO inventory.edges VALUES('a','east','AWS::ElasticLoadBalancingV2::TargetGroup','tg1','a','east','vpc','v1','IN_VPC','same-source')",
    )
    .execute(&mut *db)
    .await?;
    Ok(())
}

async fn insert_stale_edges(db: &mut sqlx::PgConnection) -> Result<(), sqlx::Error> {
    for (from_account, from_region, from_kind, from_id, to_account, to_region) in [
        ("b", "east", "subnet", "s1", "a", "east"),
        ("a", "west", "subnet", "s1", "a", "east"),
        ("a", "east", "subnet", "s1", "b", "east"),
        ("a", "east", "subnet", "s1", "a", "west"),
    ] {
        sqlx::query(
            "INSERT INTO inventory.edges VALUES($1,$2,$3,$4,$5,$6,'vpc','v1','IN_VPC','same-source')",
        )
        .bind(from_account)
        .bind(from_region)
        .bind(from_kind)
        .bind(from_id)
        .bind(to_account)
        .bind(to_region)
        .execute(&mut *db)
        .await?;
    }
    Ok(())
}
