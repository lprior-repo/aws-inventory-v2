use super::{
    PendingScopeCounts, PgRow, Row, ScopeCoverageReport, ScopeFreshness, ScopeFreshnessReport,
    ScopeOutcomeCounts, Snapshot, StoreError, queries, validate_page_limit,
};
use crate::model::{
    ScopeFailureReason, ScopeFreshnessQuery, ScopeIssue, ScopeIssueCounts, ScopeOutcomeSelection,
    ScopeProviderCode,
};
use inventory_core::inventory::ScopeOutcome;

const FRESHNESS: &str = r#"WITH provider_codes(code,class) AS (
    VALUES ('OptInRequired','disabled'),
           ('OptInRequiredException','disabled'),
           ('AWSServiceNotEnabledException','disabled'),
           ('ServiceNotEnabledException','disabled'),
           ('SubscriptionRequiredException','disabled'),
           ('AccessDenied','denied'),
           ('AccessDeniedException','denied'),
           ('Unauthorized','denied'),
           ('UnauthorizedException','denied'),
           ('UnauthorizedOperation','denied'),
           ('UnrecognizedClient','denied'),
           ('UnrecognizedClientException','denied'),
           ('InvalidClientTokenId','denied'),
           ('ValidationException','input_shape'),
           ('InvalidParameter','input_shape'),
           ('InvalidParameterException','input_shape'),
           ('InvalidParameterValue','input_shape'),
           ('MalformedQueryString','input_shape')
), unobserved_issues(detail,issue) AS (
    VALUES ('AWS service has no reviewed endpoint in this Region','endpoint'),
           ('The system resolver returned no address for the AWS service endpoint','dns'),
           ('scope-failure:v1:dns','dns'),
           ('Skipped after an earlier lookup returned no address for this AWS service endpoint','dns')
), observations AS (
    SELECT o.scope_key,o.sweep_id,o.outcome,o.observed_at AS raw_observed_at,
           CASE WHEN o.outcome IN ('unobserved','inaccessible','failed','partial')
                THEN o.detail END AS detail,
           CASE WHEN o.outcome='unobserved'
                THEN GREATEST(o.observed_at,COALESCE(s.started_at,o.observed_at))
                ELSE o.observed_at END AS observed_at,
           r.sequence AS retained_sequence,r.account AS retained_account,
           r.partition AS retained_partition,COALESCE(l.history_trusted,FALSE) AS lineage_trusted
    FROM inventory.scope_outcomes o
    LEFT JOIN inventory.sweeps s ON o.outcome='unobserved' AND s.sweep_id=o.sweep_id
    LEFT JOIN inventory.retained_sweeps r ON r.sweep_id=o.sweep_id
    LEFT JOIN inventory.retained_sweep_lineages l
      ON l.account=r.account AND l.partition=r.partition
), lineage_groups AS (
    SELECT scope_key,observed_at,
           count(*) FILTER (WHERE retained_sequence IS NULL OR NOT lineage_trusted
               OR retained_account IS NULL OR retained_partition IS NULL) AS unknown_count,
           count(DISTINCT retained_sequence) AS distinct_sequence_count,
           count(*) AS observation_count,
           min(retained_account) AS min_account,max(retained_account) AS max_account,
           min(retained_partition) AS min_partition,max(retained_partition) AS max_partition
    FROM observations GROUP BY scope_key,observed_at
), ordered AS (
    SELECT observations.*,
           lineage_groups.unknown_count=0
           AND lineage_groups.distinct_sequence_count=lineage_groups.observation_count
           AND lineage_groups.min_account=lineage_groups.max_account
           AND lineage_groups.min_partition=lineage_groups.max_partition
               AS retained_order_complete,
           lineage_groups.observation_count AS tied_count
    FROM observations JOIN lineage_groups USING (scope_key,observed_at)
), ranked AS (
    SELECT ordered.*,
           CASE WHEN NOT retained_order_complete AND tied_count>1
                     AND outcome='complete'
                THEN 'unobserved' ELSE outcome END AS selected_outcome,
           row_number() OVER (PARTITION BY scope_key ORDER BY observed_at DESC,
               CASE WHEN retained_order_complete THEN retained_sequence END DESC NULLS LAST,
               CASE WHEN NOT retained_order_complete AND outcome<>'complete' THEN 1 ELSE 0 END DESC,
               sweep_id COLLATE "C" DESC) AS rn
    FROM ordered
), latest_detail AS (
    SELECT d.scope_key,d.sweep_id,d.selected_outcome AS outcome,d.raw_observed_at AS observed_at,
           d.detail,
           CASE WHEN d.outcome IN ('failed','inaccessible','partial')
                     AND NOT starts_with(d.detail,'scope-failure:v1:')
                THEN (regexp_match(
                    d.detail,
                    '^(?:denied: (?:API executor error: access denied: )?|other: (?:API executor error: permanent API failure: )?|transport: API executor error: API execution budget exhausted: transient: )AWS service failure: [A-Za-z]+ [(]([A-Za-z0-9_-]+)[)](?::|$)'
                ))[1] END AS legacy_provider_code,
           CASE WHEN starts_with(d.detail,'scope-failure:v1:')
                THEN split_part(d.detail,':',3) END AS canonical_reason,
           CASE WHEN starts_with(d.detail,'scope-failure:v1:')
                THEN array_length(string_to_array(d.detail,':'),1) END AS canonical_components,
           CASE WHEN starts_with(d.detail,'scope-failure:v1:')
                THEN nullif(split_part(d.detail,':',4),'') END AS canonical_provider_code
    FROM ranked d WHERE d.rn=1 OFFSET 0
), latest AS MATERIALIZED (
    SELECT p.scope_key,p.sweep_id,p.outcome,p.observed_at,
       CASE
           WHEN p.outcome='failed' AND p.detail='scope-failure:v1:service_error' THEN 'service'
           WHEN p.outcome='failed' AND p.detail='scope-failure:v1:not_found' THEN 'missing'
           WHEN p.outcome='failed' AND starts_with(p.detail,'throttled: ') THEN 'throttled'
           WHEN p.outcome='failed' AND starts_with(p.detail,'transport: API executor error: API execution budget exhausted: transient: AWS service failure: Retryable (InternalFailure)') THEN 'service'
           WHEN p.outcome='failed' AND (
               p.detail IN ('transport: API executor error: API attempt timed out',
                            'transport: API executor error: API execution budget exhausted: attempt timeout')
               OR starts_with(p.detail,'transport: API executor error: API execution budget exhausted: timeout: ')
           ) THEN 'timeout'
           WHEN p.outcome='failed' AND (
               p.detail='other: API executor error: permanent API failure: HTTP 404 Not Found'
               OR starts_with(p.detail,'other: API executor error: permanent API failure: HTTP 404 Not Found: ')
           ) THEN 'missing'
           WHEN p.outcome='inaccessible' AND starts_with(p.detail,'denied: ') THEN 'denied'
           WHEN p.outcome='unobserved' THEN
               (SELECT u.issue FROM unobserved_issues u WHERE u.detail=p.detail)
       END AS issue,
       CASE WHEN p.outcome IN ('failed','inaccessible','partial') THEN CASE
           WHEN starts_with(p.detail,'scope-failure:v1:') THEN CASE
               WHEN p.canonical_components=4 AND canonical_codes.class IS NOT NULL
                   THEN CASE canonical_codes.class
                       WHEN 'disabled' THEN 'confirmed_disabled'
                       ELSE canonical_codes.class
                   END
               WHEN p.canonical_components=3 AND p.canonical_reason IN (
                   'denied','prerequisite','absent','throttled','timeout','transport','dns','decode','unknown'
               ) THEN CASE p.canonical_reason WHEN 'dns' THEN 'transport' ELSE p.canonical_reason END
               ELSE 'unknown'
           END
           WHEN legacy_codes.class='disabled' THEN 'confirmed_disabled'
           WHEN legacy_codes.class IS NOT NULL THEN legacy_codes.class
           WHEN starts_with(p.detail,'denied: ') THEN 'denied'
           WHEN starts_with(p.detail,'setup: ') THEN 'prerequisite'
           WHEN starts_with(p.detail,'throttled: ') THEN 'throttled'
           WHEN p.detail IN ('transport: API executor error: API attempt timed out',
                             'transport: API executor error: API execution budget exhausted: attempt timeout')
             OR starts_with(p.detail,'transport: API executor error: API execution budget exhausted: timeout: ') THEN 'timeout'
           WHEN starts_with(p.detail,'transport: ') THEN 'transport'
           WHEN starts_with(p.detail,'decode: ') THEN 'decode'
           WHEN p.detail='scope-failure:v1:unknown'
             OR (p.detail IS NOT NULL AND p.detail<>'') THEN 'unknown'
       END END AS failure_reason,
       CASE WHEN p.outcome IN ('failed','inaccessible','partial') THEN CASE
           WHEN p.canonical_components=4 AND canonical_codes.class IS NOT NULL
               THEN p.canonical_provider_code
           WHEN legacy_codes.class IS NOT NULL THEN p.legacy_provider_code
       END END AS provider_code
    FROM latest_detail p
    LEFT JOIN provider_codes legacy_codes ON legacy_codes.code=p.legacy_provider_code
    LEFT JOIN provider_codes canonical_codes
        ON canonical_codes.code=p.canonical_provider_code
       AND canonical_codes.class=p.canonical_reason
), counts AS (
    SELECT count(*) AS total_scopes,
           count(*) FILTER (WHERE outcome='complete') AS complete,
           count(*) FILTER (WHERE outcome='partial') AS partial,
           count(*) FILTER (WHERE outcome='inaccessible') AS inaccessible,
           count(*) FILTER (WHERE outcome='unsupported') AS unsupported,
           count(*) FILTER (WHERE outcome='failed') AS failed,
           count(*) FILTER (WHERE outcome='unobserved') AS unobserved,
           count(*) FILTER (WHERE outcome='unobserved' AND issue='endpoint') AS skipped_regions,
           count(*) FILTER (WHERE outcome='unobserved' AND issue='dns') AS dns_failures,
           count(*) FILTER (WHERE outcome='inaccessible' AND failure_reason='prerequisite') AS setup_required,
           count(*) FILTER (WHERE outcome='inaccessible' AND failure_reason='denied') AS access_denied
    FROM latest
), selected AS MATERIALIZED (
    SELECT * FROM latest
    WHERE ($2::text[] IS NULL OR outcome=ANY($2::text[]))
      AND ($4::bigint IS NULL OR observed_at < $4)
      AND ($5::text IS NULL OR issue=$5)
), candidates AS (
    SELECT * FROM selected
    WHERE $3::text IS NOT NULL OR observed_at <= (
        SELECT max(observed_at) FROM (
            SELECT observed_at FROM selected ORDER BY observed_at LIMIT $1
        ) earliest
    )
), field1 AS (
    SELECT c.*,1::bigint AS p1,
           CASE WHEN octet_length(c.scope_key)>=4
                THEN get_byte(c.scope_key,0)::bigint*16777216
                   + get_byte(c.scope_key,1)::bigint*65536
                   + get_byte(c.scope_key,2)::bigint*256
                   + get_byte(c.scope_key,3)::bigint END AS n1
    FROM candidates c OFFSET 0
), field2 AS (
    SELECT f.*,CASE WHEN n1 IS NOT NULL THEN p1+4+n1 END AS p2,
           CASE WHEN n1 IS NOT NULL AND p1+4+n1 BETWEEN 1 AND octet_length(scope_key)-3
                THEN get_byte(scope_key,(p1+4+n1-1)::integer)::bigint*16777216
                   + get_byte(scope_key,(p1+4+n1)::integer)::bigint*65536
                   + get_byte(scope_key,(p1+4+n1+1)::integer)::bigint*256
                   + get_byte(scope_key,(p1+4+n1+2)::integer)::bigint END AS n2
    FROM field1 f OFFSET 0
), field3 AS (
    SELECT f.*,CASE WHEN n2 IS NOT NULL THEN p2+4+n2 END AS p3,
           CASE WHEN n2 IS NOT NULL AND p2+4+n2 BETWEEN 1 AND octet_length(scope_key)-3
                THEN get_byte(scope_key,(p2+4+n2-1)::integer)::bigint*16777216
                   + get_byte(scope_key,(p2+4+n2)::integer)::bigint*65536
                   + get_byte(scope_key,(p2+4+n2+1)::integer)::bigint*256
                   + get_byte(scope_key,(p2+4+n2+2)::integer)::bigint END AS n3
    FROM field2 f OFFSET 0
), field4 AS (
    SELECT f.*,CASE WHEN n3 IS NOT NULL THEN p3+4+n3 END AS p4,
           CASE WHEN n3 IS NOT NULL AND p3+4+n3 BETWEEN 1 AND octet_length(scope_key)-3
                THEN get_byte(scope_key,(p3+4+n3-1)::integer)::bigint*16777216
                   + get_byte(scope_key,(p3+4+n3)::integer)::bigint*65536
                   + get_byte(scope_key,(p3+4+n3+1)::integer)::bigint*256
                   + get_byte(scope_key,(p3+4+n3+2)::integer)::bigint END AS n4
    FROM field3 f OFFSET 0
), decoded AS (
    SELECT scope_key,sweep_id,outcome,observed_at,issue,failure_reason,provider_code,
           CASE WHEN n1<=octet_length(scope_key)-p1-3
                     AND n2<=octet_length(scope_key)-p2-3
                     AND n3<=octet_length(scope_key)-p3-3
                     AND n4<=octet_length(scope_key)-p4-3
                THEN ARRAY[
                    encode(substring(scope_key FROM (p1+4)::integer FOR n1::integer),'hex'),
                    encode(substring(scope_key FROM (p2+4)::integer FOR n2::integer),'hex'),
                    encode(substring(scope_key FROM (p3+4)::integer FOR n3::integer),'hex'),
                    encode(substring(scope_key FROM (p4+4)::integer FOR n4::integer),'hex')
                ]::text[] COLLATE "C"
                ELSE ARRAY[NULL,NULL,NULL,NULL]::text[] COLLATE "C" END AS names
    FROM field4 OFFSET 0
), matched AS (
    SELECT d.*
    FROM decoded d
    WHERE ($3::text IS NULL OR array_position(d.names,NULL) IS NOT NULL OR strpos(lower(
        convert_from(decode(d.names[1],'hex'),'UTF8')||'/'||convert_from(decode(d.names[2],'hex'),'UTF8')||' '||
        convert_from(decode(d.names[3],'hex'),'UTF8')||':'||convert_from(decode(d.names[4],'hex'),'UTF8')||' '||
        d.sweep_id),$3::text)>0)
), matching AS (
    SELECT CASE WHEN $3::text IS NULL THEN (SELECT count(*) FROM selected)
                ELSE (SELECT count(*) FROM matched) END AS matching_scopes
), page AS (
    SELECT m.*,
           (SELECT max(observed_at) FROM inventory.scope_outcomes o WHERE o.scope_key=m.scope_key AND o.outcome='complete') AS last_complete_at
    FROM matched m
    ORDER BY observed_at,names COLLATE "C",scope_key
    LIMIT $1
)
SELECT p.scope_key,p.sweep_id,p.outcome,p.observed_at,p.last_complete_at,
       p.issue,p.failure_reason,p.provider_code,
       c.total_scopes,c.complete,c.partial,c.inaccessible,c.unsupported,c.failed,c.unobserved,
       c.skipped_regions,c.dns_failures,c.setup_required,c.access_denied,m.matching_scopes
FROM counts c CROSS JOIN matching m LEFT JOIN page p ON true
ORDER BY p.observed_at,p.names COLLATE "C",p.scope_key"#;

const PENDING: &str = "SELECT count(*) FILTER (WHERE state=0) AS queued, \
    count(*) FILTER (WHERE state=1) AS leased FROM inventory.work_queue WHERE state IN (0,1)";

impl Snapshot {
    pub async fn scope_coverage(
        &mut self,
        now_ms: i64,
        limit: usize,
        query: &ScopeFreshnessQuery,
    ) -> Result<ScopeCoverageReport, StoreError> {
        let observation_history = self.scope_freshness_matching(now_ms, limit, query).await?;
        let row = sqlx::query(PENDING).fetch_one(&mut *self.tx).await?;
        let pending_work = PendingScopeCounts {
            queued: queries::unsigned(&row, "queued")?,
            leased: queries::unsigned(&row, "leased")?,
        };
        Ok(ScopeCoverageReport {
            observation_history,
            pending_work,
        })
    }

    pub async fn scope_freshness(
        &mut self,
        now_ms: i64,
        limit: usize,
    ) -> Result<ScopeFreshnessReport, StoreError> {
        self.scope_freshness_matching(now_ms, limit, &ScopeFreshnessQuery::default())
            .await
    }

    pub async fn scope_freshness_matching(
        &mut self,
        now_ms: i64,
        limit: usize,
        query: &ScopeFreshnessQuery,
    ) -> Result<ScopeFreshnessReport, StoreError> {
        self.scope_freshness_matching_before(now_ms, limit, query, None)
            .await
    }

    pub async fn scope_freshness_matching_before(
        &mut self,
        now_ms: i64,
        limit: usize,
        query: &ScopeFreshnessQuery,
        before_ms: Option<i64>,
    ) -> Result<ScopeFreshnessReport, StoreError> {
        validate_page_limit(limit)?;
        let converted_limit = i64::try_from(limit).map_err(|_| StoreError::PageLimit)?;
        let (outcomes, issue) = match query.outcomes {
            ScopeOutcomeSelection::All => (None, None),
            ScopeOutcomeSelection::FailedOrPartial => (
                Some(vec![
                    ScopeOutcome::Failed.as_str(),
                    ScopeOutcome::Partial.as_str(),
                ]),
                None,
            ),
            ScopeOutcomeSelection::Excluded => (
                Some(vec![ScopeOutcome::Unobserved.as_str()]),
                Some("endpoint"),
            ),
            ScopeOutcomeSelection::DnsFailure => {
                (Some(vec![ScopeOutcome::Unobserved.as_str()]), Some("dns"))
            }
            ScopeOutcomeSelection::Only(outcome) => (Some(vec![outcome.as_str()]), None),
        };
        let search = query.search.trim();
        let inner_search = (!search.is_empty()).then(|| search.to_lowercase());
        let rows = sqlx::query(FRESHNESS)
            .bind(converted_limit)
            .bind(outcomes)
            .bind(inner_search)
            .bind(before_ms)
            .bind(issue)
            .fetch_all(&mut *self.tx)
            .await?;
        let mut scopes = Vec::with_capacity(rows.len());
        let mut counts = ScopeOutcomeCounts::default();
        let mut totals = None;
        for row in rows {
            if totals.is_none() {
                totals = Some((
                    queries::unsigned(&row, "total_scopes")?,
                    queries::unsigned(&row, "matching_scopes")?,
                    ScopeIssueCounts {
                        skipped_regions: queries::unsigned(&row, "skipped_regions")?,
                        dns_failures: queries::unsigned(&row, "dns_failures")?,
                        setup_required: queries::unsigned(&row, "setup_required")?,
                        access_denied: queries::unsigned(&row, "access_denied")?,
                    },
                ));
                counts = ScopeOutcomeCounts {
                    complete: queries::unsigned(&row, "complete")?,
                    partial: queries::unsigned(&row, "partial")?,
                    inaccessible: queries::unsigned(&row, "inaccessible")?,
                    unsupported: queries::unsigned(&row, "unsupported")?,
                    failed: queries::unsigned(&row, "failed")?,
                    unobserved: queries::unsigned(&row, "unobserved")?,
                };
            }
            if row.try_get::<Option<i64>, _>("observed_at")?.is_some() {
                scopes.push(decode(row, now_ms)?);
            }
        }
        let (total_scopes, matching_scopes, issue_counts) = totals.ok_or(StoreError::StoredRow)?;
        validate_report_counts(&counts, total_scopes, matching_scopes, scopes.len())?;
        Ok(ScopeFreshnessReport {
            now_ms,
            scopes,
            total_scopes,
            matching_scopes,
            counts,
            issue_counts,
        })
    }
}

fn validate_report_counts(
    counts: &ScopeOutcomeCounts,
    total_scopes: u64,
    matching_scopes: u64,
    listed_scopes: usize,
) -> Result<(), StoreError> {
    let known_outcomes = [
        counts.complete,
        counts.partial,
        counts.inaccessible,
        counts.unsupported,
        counts.failed,
        counts.unobserved,
    ]
    .into_iter()
    .try_fold(0_u64, |sum, count| {
        sum.checked_add(count).ok_or(StoreError::StoredRow)
    })?;
    let listed = u64::try_from(listed_scopes).map_err(|_| StoreError::StoredRow)?;
    if known_outcomes != total_scopes || matching_scopes > total_scopes || listed > matching_scopes
    {
        return Err(StoreError::StoredRow);
    }
    Ok(())
}

fn decode(row: PgRow, now_ms: i64) -> Result<ScopeFreshness, StoreError> {
    let scope: Vec<u8> = row.try_get("scope_key")?;
    let head = super::decode_scope_head(&scope)?;
    let observed_at_ms = row.try_get("observed_at")?;
    let last_complete_at_ms: Option<i64> = row.try_get("last_complete_at")?;
    Ok(ScopeFreshness {
        account: head.account.as_str().to_owned(),
        region: head.region.as_str().to_owned(),
        service: head.service.as_str().to_owned(),
        operation: head.operation.as_str().to_owned(),
        has_parent: head.has_parent,
        sweep_id: row.try_get("sweep_id")?,
        outcome: outcome(row.try_get("outcome")?)?,
        issue: match row.try_get::<Option<&str>, _>("issue")? {
            None => None,
            Some("service") => Some(ScopeIssue::ServiceError),
            Some("missing") => Some(ScopeIssue::NotFound),
            Some("throttled") => Some(ScopeIssue::Throttled),
            Some("timeout") => Some(ScopeIssue::Timeout),
            Some("denied") => Some(ScopeIssue::AccessDenied),
            Some("endpoint") => Some(ScopeIssue::NoEndpoint),
            Some("dns") => Some(ScopeIssue::Dns),
            Some(_) => return Err(StoreError::StoredRow),
        },
        failure_reason: failure_reason(row.try_get("failure_reason")?)?,
        provider_code: provider_code(row.try_get("provider_code")?)?,
        observed_at_ms,
        last_complete_at_ms,
        age_ms: age(now_ms, observed_at_ms),
        complete_age_ms: last_complete_at_ms.map(|at| age(now_ms, at)),
    })
}

fn failure_reason(value: Option<&str>) -> Result<Option<ScopeFailureReason>, StoreError> {
    match value {
        None => Ok(None),
        Some("confirmed_disabled") => Ok(Some(ScopeFailureReason::ConfirmedDisabled)),
        Some("denied") => Ok(Some(ScopeFailureReason::Denied)),
        Some("prerequisite") => Ok(Some(ScopeFailureReason::Prerequisite)),
        Some("absent") => Ok(Some(ScopeFailureReason::Absent)),
        Some("throttled") => Ok(Some(ScopeFailureReason::Throttled)),
        Some("timeout") => Ok(Some(ScopeFailureReason::Timeout)),
        Some("transport") => Ok(Some(ScopeFailureReason::Transport)),
        Some("decode") => Ok(Some(ScopeFailureReason::Decode)),
        Some("input_shape") => Ok(Some(ScopeFailureReason::InputShape)),
        Some("unknown") => Ok(Some(ScopeFailureReason::Unknown)),
        Some(_) => Err(StoreError::StoredRow),
    }
}

fn provider_code(value: Option<&str>) -> Result<Option<ScopeProviderCode>, StoreError> {
    match value {
        None => Ok(None),
        Some("OptInRequired") => Ok(Some(ScopeProviderCode::OptInRequired)),
        Some("OptInRequiredException") => Ok(Some(ScopeProviderCode::OptInRequiredException)),
        Some("AWSServiceNotEnabledException") => {
            Ok(Some(ScopeProviderCode::AwsServiceNotEnabledException))
        }
        Some("ServiceNotEnabledException") => {
            Ok(Some(ScopeProviderCode::ServiceNotEnabledException))
        }
        Some("SubscriptionRequiredException") => {
            Ok(Some(ScopeProviderCode::SubscriptionRequiredException))
        }
        Some("AccessDenied") => Ok(Some(ScopeProviderCode::AccessDenied)),
        Some("AccessDeniedException") => Ok(Some(ScopeProviderCode::AccessDeniedException)),
        Some("Unauthorized") => Ok(Some(ScopeProviderCode::Unauthorized)),
        Some("UnauthorizedException") => Ok(Some(ScopeProviderCode::UnauthorizedException)),
        Some("UnauthorizedOperation") => Ok(Some(ScopeProviderCode::UnauthorizedOperation)),
        Some("UnrecognizedClient") => Ok(Some(ScopeProviderCode::UnrecognizedClient)),
        Some("UnrecognizedClientException") => {
            Ok(Some(ScopeProviderCode::UnrecognizedClientException))
        }
        Some("InvalidClientTokenId") => Ok(Some(ScopeProviderCode::InvalidClientTokenId)),
        Some("ValidationException") => Ok(Some(ScopeProviderCode::ValidationException)),
        Some("InvalidParameter") => Ok(Some(ScopeProviderCode::InvalidParameter)),
        Some("InvalidParameterException") => Ok(Some(ScopeProviderCode::InvalidParameterException)),
        Some("InvalidParameterValue") => Ok(Some(ScopeProviderCode::InvalidParameterValue)),
        Some("MalformedQueryString") => Ok(Some(ScopeProviderCode::MalformedQueryString)),
        Some(_) => Err(StoreError::StoredRow),
    }
}

fn age(now: i64, observed: i64) -> u64 {
    now.saturating_sub(observed).max(0).unsigned_abs()
}

pub(crate) fn outcome(value: &str) -> Result<ScopeOutcome, StoreError> {
    match value {
        "complete" => Ok(ScopeOutcome::Complete),
        "partial" => Ok(ScopeOutcome::Partial),
        "inaccessible" => Ok(ScopeOutcome::Inaccessible),
        "unsupported" => Ok(ScopeOutcome::Unsupported),
        "failed" => Ok(ScopeOutcome::Failed),
        "unobserved" => Ok(ScopeOutcome::Unobserved),
        _ => Err(StoreError::StoredRow),
    }
}

#[cfg(test)]
mod tests {
    use super::{ScopeOutcomeCounts, StoreError, validate_report_counts};

    #[test]
    fn report_counts_accept_empty_and_partially_listed_reports() {
        assert!(validate_report_counts(&ScopeOutcomeCounts::default(), 0, 0, 0).is_ok());
        let counts = ScopeOutcomeCounts {
            complete: 1,
            partial: 2,
            inaccessible: 3,
            unsupported: 4,
            failed: 5,
            unobserved: 6,
        };
        assert!(validate_report_counts(&counts, 21, 10, 4).is_ok());
        assert!(validate_report_counts(&counts, 21, 21, 21).is_ok());
    }

    #[test]
    fn report_counts_reject_inconsistent_totals_and_overflow() {
        let counts = ScopeOutcomeCounts {
            complete: 2,
            ..ScopeOutcomeCounts::default()
        };
        for (total, matching, listed) in [(1, 1, 1), (3, 1, 1), (2, 3, 1), (2, 1, 2)] {
            assert!(matches!(
                validate_report_counts(&counts, total, matching, listed),
                Err(StoreError::StoredRow)
            ));
        }
        let overflowing = ScopeOutcomeCounts {
            complete: u64::MAX,
            partial: 1,
            ..ScopeOutcomeCounts::default()
        };
        assert!(matches!(
            validate_report_counts(&overflowing, u64::MAX, 0, 0),
            Err(StoreError::StoredRow)
        ));
    }

    #[test]
    fn postgres_given_future_or_extreme_timestamps_when_computing_age_then_values_are_bounded()
    -> Result<(), std::num::TryFromIntError> {
        assert_eq!(super::age(10, 20), 0);
        assert_eq!(super::age(20, 10), 10);
        assert_eq!(super::age(i64::MAX, i64::MIN), u64::try_from(i64::MAX)?);
        Ok(())
    }
}
