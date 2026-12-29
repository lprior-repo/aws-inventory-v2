use super::*;
use crate::model::resource_key;

#[test]
fn task_definition_branches_are_regional_and_account_bound() -> Result<(), StoreError> {
    let key = |account: &str, region: &str| {
        resource_key([account, region, "AWS::ECS::TaskDefinition", "revision"])
    };
    let local = key("111111111111", "us-east-1")?;
    let inactive = branch(&local, "INACTIVE")?;
    let head = crate::pg::decode_scope_head(&inactive)?;
    assert_eq!(head.account, local.account);
    assert_eq!(head.region, local.region);
    assert_eq!(head.service.as_str(), "ecs");
    assert_eq!(head.operation.as_str(), "ListTaskDefinitions");
    assert!(!head.has_parent);
    assert_ne!(inactive, branch(&local, "ACTIVE")?);
    assert_ne!(inactive, branch(&local, "DELETE_IN_PROGRESS")?);
    assert_ne!(
        inactive,
        branch(&key("222222222222", "us-east-1")?, "INACTIVE")?
    );
    assert_ne!(
        inactive,
        branch(&key("111111111111", "us-west-2")?, "INACTIVE")?
    );
    Ok(())
}

const FIXTURE: &str = "WITH mode AS (SELECT $7::text AS scenario),
fixture_sweeps AS (
    SELECT 'one' sweep_id, '111111111111' account, 100 started_at, 0 ended_at
    UNION ALL SELECT 'two', '111111111111', 200, 250
), fixture_scope_outcomes AS (
    SELECT CASE WHEN scenario='mixed' AND k='active' THEN 'two' ELSE 'one' END sweep_id,
        convert_to(k,'UTF8') scope_key,
        CASE WHEN scenario='failed' AND k='active' THEN 'failed' ELSE 'complete' END outcome,
        CASE WHEN scenario='old' THEN 50 ELSE 150 END observed_at
    FROM mode, unnest(ARRAY['inactive','active','deleting']) k
    WHERE NOT (scenario='missing' AND k='deleting')
    UNION ALL SELECT 'two',convert_to('active','UTF8'),'unobserved',150 FROM mode WHERE scenario='stale'
), fixture_sweep_plan_scopes AS (
    SELECT sweep_id,scope_key FROM fixture_scope_outcomes
    UNION ALL SELECT 'two',convert_to('inactive','UTF8') FROM mode WHERE scenario='pending'
), fixture_metadata AS (
    SELECT 'catalog_digest' key,convert_to('catalog','UTF8') value
), fixture_sweep_plans AS (
    SELECT 'one' sweep_id, 1 plan_version, scenario<>'incomplete' plan_complete,
        convert_to('authority','UTF8') authority_fingerprint,
        convert_to(CASE WHEN scenario='changed' THEN 'older' ELSE 'catalog' END,'UTF8') catalog_digest
    FROM mode
), fixture_resource_facets AS (
    SELECT '111111111111' account,'us-east-1' region,'AWS::ECS::TaskDefinition' kind,
        'revision' id,'ecs' service,'ListTaskDefinitions' operation,
        convert_to(k,'UTF8') source_key,convert_to(repeat('a',32),'UTF8') source_authority,
        convert_to('request','UTF8') bound_request,convert_to('record','UTF8') record
    FROM mode,unnest(ARRAY['inactive','active']) k WHERE k='inactive' OR scenario='conflict'
), fixture_resource_scopes AS (
    SELECT account,region,kind,id,source_key scope_key,source_key work_scope_key,
        source_key planned_root_scope_key, 'one' observed_sweep,
        CASE WHEN scenario='missing_complete' THEN 1 ELSE 0 END missing_complete,
        CASE WHEN scenario='late' THEN 151 ELSE 130 END last_seen,
        convert_to(CASE WHEN scenario='foreign' THEN 'foreign' ELSE 'authority' END,'UTF8') authority_fingerprint
    FROM fixture_resource_facets,mode
), ";

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn only_a_current_unambiguous_completed_branch_set_supplies_inactive_evidence()
-> Result<(), Box<dyn std::error::Error>> {
    let pool = sqlx::PgPool::connect(&inventory_harness::postgres::admin_url()?).await?;
    let sql = format!(
        "{}{}",
        FIXTURE,
        CANDIDATES
            .strip_prefix("WITH ")
            .ok_or("missing CTE")?
            .replace("inventory.", "fixture_")
    );
    for scenario in [
        "current",
        "old",
        "mixed",
        "missing",
        "missing_complete",
        "late",
        "failed",
        "stale",
        "pending",
        "conflict",
        "incomplete",
        "changed",
        "foreign",
    ] {
        let rows = sqlx::query(sqlx::AssertSqlSafe(sql.as_str()))
            .bind(vec!["111111111111", "222222222222", "111111111111"])
            .bind(vec!["us-east-1", "us-east-1", "us-west-2"])
            .bind(vec!["revision"; 3])
            .bind(vec![b"inactive".to_vec(); 3])
            .bind(vec![b"active".to_vec(); 3])
            .bind(vec![b"deleting".to_vec(); 3])
            .bind(scenario)
            .fetch_all(&pool)
            .await?;
        if scenario == "current" {
            assert_eq!(rows.len(), 1);
            assert_eq!(
                rows.first()
                    .ok_or("missing matched account")?
                    .try_get::<i64, _>("ordinal")?,
                1
            );
        } else {
            assert!(rows.is_empty(), "{scenario}");
        }
    }
    let absent = AVAILABLE.replace("inventory.", "inventory_absent.");
    assert!(
        !sqlx::query_scalar::<_, bool>(sqlx::AssertSqlSafe(absent.as_str()))
            .fetch_one(&pool)
            .await?
    );
    pool.close().await;
    Ok(())
}
