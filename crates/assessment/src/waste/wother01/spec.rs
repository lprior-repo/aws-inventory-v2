use super::decision::series_validation_spec;
use super::*;

#[cfg(inventory_verus)]
verus! {
    pub open spec fn identifier_bytes_spec(bytes: Seq<u8>) -> bool {
        0 < bytes.len() && bytes.len() <= MAX_IDENTIFIER_BYTES
            && (forall|position: int| 0 <= position < bytes.len() ==>
                #[trigger] bytes[position] < 128)
    }

    pub open spec fn identifier_spec(id: &str) -> bool {
        identifier_bytes_spec(id.spec_bytes())
    }

    pub open spec fn account_id_spec(bytes: Seq<u8>) -> bool {
        bytes.len() == 12
            && (forall|position: int| 0 <= position < bytes.len() ==>
                #[trigger] b'0' <= bytes[position] <= b'9)
    }

    pub open spec fn cache_rule_spec() -> MetricRule {
        MetricRule {
            source: "AWS/ElastiCache",
            identity: MetricIdentity::ProcessedCommands,
            unit: MetricUnit::Count,
            statistic: MetricStatistic::Sum,
            scope: MetricScope::CacheNode,
            threshold: MetricReading::Count(0),
        }
    }

    pub open spec fn redshift_cpu_rule_spec() -> MetricRule {
        MetricRule {
            source: "AWS/Redshift",
            identity: MetricIdentity::CpuUtilization,
            unit: MetricUnit::Percent,
            statistic: MetricStatistic::Maximum,
            scope: MetricScope::Cluster,
            threshold: MetricReading::PercentMilli(0),
        }
    }

    pub open spec fn redshift_connections_rule_spec() -> MetricRule {
        MetricRule {
            source: "AWS/Redshift",
            identity: MetricIdentity::DatabaseConnections,
            unit: MetricUnit::Count,
            statistic: MetricStatistic::Maximum,
            scope: MetricScope::Cluster,
            threshold: MetricReading::Count(0),
        }
    }

    pub open spec fn policy_spec(check: CheckId) -> PolicyDefinition {
        match check {
            CheckId::IdleElastiCacheCluster => PolicyDefinition {
                check,
                resource: ResourceKind::ElastiCacheCacheCluster,
                eligible_engines: &[CloudEngine::RedisOss, CloudEngine::Valkey],
                signals: &[cache_rule_spec()],
                lookback_days: LOOKBACK_DAYS,
                remediation: Remediation::OwnerReviewBeforeCacheResizeOrRetirement,
            },
            CheckId::IdleRedshiftCluster => PolicyDefinition {
                check,
                resource: ResourceKind::RedshiftCluster,
                eligible_engines: &[],
                signals: &[redshift_cpu_rule_spec(), redshift_connections_rule_spec()],
                lookback_days: LOOKBACK_DAYS,
                remediation: Remediation::OwnerReviewBeforeRedshiftSuspendOrResize,
            },
        }
    }

    pub open spec fn window_end_spec(
        start: i64,
        days: u16,
    ) -> Result<i64, NotAssessedReason> {
        if days != LOOKBACK_DAYS {
            Err(NotAssessedReason::InvalidLookback)
        } else if start < 0 || start % DAY_MS != 0 {
            Err(NotAssessedReason::InvalidWindow)
        } else if (days as int) * (DAY_MS as int) > (i64::MAX as int)
            || (start as int) + (days as int) * (DAY_MS as int) > (i64::MAX as int)
        {
            Err(NotAssessedReason::InvalidWindow)
        } else {
            Ok((start as int + (days as int) * (DAY_MS as int)) as i64)
        }
    }

    pub open spec fn resource_identity_spec(cluster_id: &str, region_id: &str) -> bool {
        identifier_spec(cluster_id) && identifier_spec(region_id)
    }

    pub open spec fn resource_identity_bytes_spec(
        cluster_id: Seq<u8>,
        region_id: Seq<u8>,
    ) -> bool {
        identifier_bytes_spec(cluster_id) && identifier_bytes_spec(region_id)
    }

    pub open spec fn cache_engine_supported_spec(engine: CloudEngine) -> bool {
        engine == CloudEngine::RedisOss || engine == CloudEngine::Valkey
    }

    pub open spec fn protection_reason_spec(
        protected: bool,
        retained: bool,
    ) -> Option<IneligibleReason> {
        if protected {
            Some(IneligibleReason::Protected)
        } else if retained {
            Some(IneligibleReason::RetentionLocked)
        } else {
            None
        }
    }

    pub open spec fn cache_expected_node_ids_spec(
        input: &CacheInput,
        index: int,
    ) -> Result<(), NotAssessedReason>
        recommends 0 <= index && index <= input.expected_node_ids@.len()
        decreases input.expected_node_ids@.len() - index
    {
        if index >= input.expected_node_ids@.len() {
            Ok(())
        } else if !identifier_bytes_spec(input.expected_node_ids@[index].spec_bytes()) {
            Err(NotAssessedReason::InvalidIdentifier)
        } else if (exists|prior: int| 0 <= prior && prior < index
            && input.expected_node_ids@[prior]@ == input.expected_node_ids@[index]@)
        {
            Err(NotAssessedReason::DuplicateNode)
        } else {
            cache_expected_node_ids_spec(input, index + 1)
        }
    }

    pub open spec fn cache_nodes_spec(
        input: &CacheInput,
        index: int,
    ) -> Result<(), NotAssessedReason>
        recommends 0 <= index && index <= input.nodes@.len()
        decreases input.nodes@.len() - index
    {
        if index >= input.nodes@.len() {
            Ok(())
        } else if !identifier_bytes_spec(input.nodes@[index].node_id.spec_bytes()) {
            Err(NotAssessedReason::InvalidIdentifier)
        } else if (exists|prior: int| 0 <= prior && prior < index
            && input.nodes@[prior].node_id@ == input.nodes@[index].node_id@)
        {
            Err(NotAssessedReason::DuplicateNode)
        } else if !(exists|expected: int| 0 <= expected && expected < input.expected_node_ids@.len()
            && input.expected_node_ids@[expected]@ == input.nodes@[index].node_id@)
        {
            Err(NotAssessedReason::NodeOutOfScope)
        } else {
            cache_nodes_spec(input, index + 1)
        }
    }

    pub open spec fn cache_coverage_valid_spec(
        input: &CacheInput,
    ) -> Result<(), NotAssessedReason> {
        if input.expected_node_ids@.len() == 0
            || input.expected_node_ids@.len() > MAX_NODES
            || input.nodes@.len() != input.expected_node_ids@.len()
        {
            Err(NotAssessedReason::PartialNodeCoverage)
        } else {
            match cache_expected_node_ids_spec(input, 0) {
                Err(reason) => Err(reason),
                Ok(()) => match cache_nodes_spec(input, 0) {
                    Err(reason) => Err(reason),
                    Ok(()) => if (exists|expected: int|
                        0 <= expected && expected < input.expected_node_ids@.len()
                        && !(exists|node: int| 0 <= node && node < input.nodes@.len()
                            && input.nodes@[node].node_id@ == input.expected_node_ids@[expected]@))
                    {
                        Err(NotAssessedReason::PartialNodeCoverage)
                    } else {
                        Ok(())
                    },
                },
            }
        }
    }

    pub open spec fn sample_order_error_spec(
        samples: Seq<Sample>,
        index: int,
    ) -> Result<(), NotAssessedReason>
        recommends 0 <= index && index <= samples.len()
        decreases samples.len() - index
    {
        if index + 1 >= samples.len() {
            Ok(())
        } else if samples[index].timestamp_ms == samples[index + 1].timestamp_ms {
            Err(NotAssessedReason::DuplicateSample)
        } else if samples[index].timestamp_ms > samples[index + 1].timestamp_ms {
            Err(NotAssessedReason::OutOfOrderSample)
        } else {
            sample_order_error_spec(samples, index + 1)
        }
    }

    pub open spec fn validate_series_metadata_spec(
        series: &Series,
        rule: MetricRule,
        cluster_id: Seq<char>,
        region_id: Seq<char>,
        scope_id: Seq<char>,
        start: i64,
        end: i64,
    ) -> Result<bool, NotAssessedReason> {
        if series.identity != rule.identity {
            Err(NotAssessedReason::WrongMetric)
        } else if series.source@ != rule.source@ {
            Err(NotAssessedReason::WrongSource)
        } else if series.unit != rule.unit {
            Err(NotAssessedReason::WrongUnit)
        } else if series.statistic != rule.statistic {
            Err(NotAssessedReason::WrongStatistic)
        } else if series.scope != rule.scope {
            Err(NotAssessedReason::WrongScope)
        } else if !identifier_bytes_spec(series.scope_id.spec_bytes())
            || !identifier_bytes_spec(series.owner_cluster_id.spec_bytes())
            || !identifier_bytes_spec(series.region_id.spec_bytes())
        {
            Err(NotAssessedReason::InvalidIdentifier)
        } else if series.owner_cluster_id@ != cluster_id {
            Err(NotAssessedReason::ClusterIdentityMismatch)
        } else if series.region_id@ != region_id {
            Err(NotAssessedReason::RegionIdentityMismatch)
        } else if series.scope_id@ != scope_id {
            Err(NotAssessedReason::ScopeIdentityMismatch)
        } else if series.samples@.len() == 0 {
            Err(NotAssessedReason::EmptySeries)
        } else if series.samples@.len() > MAX_DAILY_POINTS {
            Err(NotAssessedReason::TooManySamples)
        } else if series.samples@.len() != MAX_DAILY_POINTS {
            Err(NotAssessedReason::PartialWindow)
        } else {
            match sample_order_error_spec(series.samples@, 0) {
                Err(reason) => Err(reason),
                Ok(()) => series_validation_spec(
                    series.samples@,
                    0,
                    rule.unit,
                    rule.threshold,
                    start,
                    end,
                    true,
                ),
            }
        }
    }

    pub open spec fn cache_node_valid_spec(input: &CacheInput, end: i64) -> bool {
        forall|index: int| 0 <= index < input.nodes@.len() ==>
            validate_series_metadata_spec(
                &input.nodes@[index].processed_commands,
                cache_rule_spec(),
                input.cluster_id@,
                input.region_id@,
                input.nodes@[index].node_id@,
                input.window_start_ms,
                end,
            ).is_ok()
    }

    pub open spec fn cache_node_decision_spec(
        input: &CacheInput,
        end: i64,
        decision: bool,
    ) -> bool {
        forall|index: int| 0 <= index < input.nodes@.len() ==>
            validate_series_metadata_spec(
                &input.nodes@[index].processed_commands,
                cache_rule_spec(),
                input.cluster_id@,
                input.region_id@,
                input.nodes@[index].node_id@,
                input.window_start_ms,
                end,
            ) == Ok(decision)
    }

    pub open spec fn cache_nodes_decision_spec(
        input: &CacheInput,
        end: i64,
        index: int,
    ) -> Result<bool, NotAssessedReason>
        recommends 0 <= index && index <= input.nodes@.len()
        decreases input.nodes@.len() - index
    {
        if index >= input.nodes@.len() {
            Ok(true)
        } else {
            match validate_series_metadata_spec(
                &input.nodes@[index].processed_commands,
                cache_rule_spec(),
                input.cluster_id@,
                input.region_id@,
                input.nodes@[index].node_id@,
                input.window_start_ms,
                end,
            ) {
                Err(reason) => Err(reason),
                Ok(false) => Ok(false),
                Ok(true) => cache_nodes_decision_spec(input, end, index + 1),
            }
        }
    }

    pub open spec fn cache_admitted_spec(input: &CacheInput) -> bool {
        cache_engine_supported_spec(input.engine)
            && protection_reason_spec(input.protected, input.retention_locked).is_none()
            && account_id_spec(input.account_id.spec_bytes())
            && resource_identity_bytes_spec(input.cluster_id.spec_bytes(), input.region_id.spec_bytes())
            && cache_coverage_valid_spec(input).is_ok()
            && match window_end_spec(input.window_start_ms, input.lookback_days) {
                Ok(end) => cache_node_valid_spec(input, end),
                Err(_) => false,
            }
    }

    pub open spec fn cache_accepted_spec(input: &CacheInput) -> bool {
        cache_admitted_spec(input)
            && match window_end_spec(input.window_start_ms, input.lookback_days) {
                Ok(end) => cache_node_decision_spec(input, end, true),
                Err(_) => false,
            }
    }

    pub open spec fn cache_active_spec(input: &CacheInput) -> bool {
        cache_admitted_spec(input)
            && match window_end_spec(input.window_start_ms, input.lookback_days) {
                Ok(end) => (exists|index: int| 0 <= index && index < input.nodes@.len()
                    && validate_series_metadata_spec(
                        &input.nodes@[index].processed_commands,
                        cache_rule_spec(),
                        input.cluster_id@,
                        input.region_id@,
                        input.nodes@[index].node_id@,
                        input.window_start_ms,
                        end,
                    ) == Ok(false)),
                Err(_) => false,
            }
    }

    pub open spec fn redshift_valid_spec(input: &RedshiftInput, end: i64) -> bool {
        validate_series_metadata_spec(
            &input.cpu,
            redshift_cpu_rule_spec(),
            input.cluster_id@,
            input.region_id@,
            input.cluster_id@,
            input.window_start_ms,
            end,
        ).is_ok()
            && validate_series_metadata_spec(
                &input.connections,
                redshift_connections_rule_spec(),
                input.cluster_id@,
                input.region_id@,
                input.cluster_id@,
                input.window_start_ms,
                end,
            ).is_ok()
    }

    pub open spec fn redshift_admitted_spec(input: &RedshiftInput) -> bool {
        protection_reason_spec(input.protected, input.retention_locked).is_none()
            && account_id_spec(input.account_id.spec_bytes())
            && resource_identity_bytes_spec(input.cluster_id.spec_bytes(), input.region_id.spec_bytes())
            && match window_end_spec(input.window_start_ms, input.lookback_days) {
                Ok(end) => redshift_valid_spec(input, end),
                Err(_) => false,
            }
    }

    pub open spec fn redshift_accepted_spec(input: &RedshiftInput) -> bool {
        redshift_admitted_spec(input)
            && match window_end_spec(input.window_start_ms, input.lookback_days) {
                Ok(end) =>
                    validate_series_metadata_spec(
                        &input.cpu,
                        redshift_cpu_rule_spec(),
                        input.cluster_id@,
                        input.region_id@,
                        input.cluster_id@,
                        input.window_start_ms,
                        end,
                    ) == Ok(true)
                        && validate_series_metadata_spec(
                            &input.connections,
                            redshift_connections_rule_spec(),
                            input.cluster_id@,
                            input.region_id@,
                            input.cluster_id@,
                            input.window_start_ms,
                            end,
                        ) == Ok(true),
                Err(_) => false,
            }
    }

    pub open spec fn redshift_active_spec(input: &RedshiftInput) -> bool {
        redshift_admitted_spec(input)
            && match window_end_spec(input.window_start_ms, input.lookback_days) {
                Ok(end) =>
                    validate_series_metadata_spec(
                        &input.cpu,
                        redshift_cpu_rule_spec(),
                        input.cluster_id@,
                        input.region_id@,
                        input.cluster_id@,
                        input.window_start_ms,
                        end,
                    ) == Ok(false)
                        || validate_series_metadata_spec(
                            &input.connections,
                            redshift_connections_rule_spec(),
                            input.cluster_id@,
                            input.region_id@,
                            input.cluster_id@,
                            input.window_start_ms,
                            end,
                        ) == Ok(false),
                Err(_) => false,
            }
    }

    pub open spec fn cache_before_coverage_spec(input: &CacheInput) -> bool {
        cache_engine_supported_spec(input.engine)
            && protection_reason_spec(input.protected, input.retention_locked).is_none()
            && account_id_spec(input.account_id.spec_bytes())
            && window_end_spec(input.window_start_ms, input.lookback_days).is_ok()
            && resource_identity_bytes_spec(
                input.cluster_id.spec_bytes(),
                input.region_id.spec_bytes(),
            )
    }

    pub open spec fn redshift_before_series_spec(input: &RedshiftInput) -> bool {
        protection_reason_spec(input.protected, input.retention_locked).is_none()
            && account_id_spec(input.account_id.spec_bytes())
            && window_end_spec(input.window_start_ms, input.lookback_days).is_ok()
            && resource_identity_bytes_spec(
                input.cluster_id.spec_bytes(),
                input.region_id.spec_bytes(),
            )
    }

    pub open spec fn cache_invalid_identity_spec(input: &CacheInput) -> bool {
        cache_engine_supported_spec(input.engine)
            && protection_reason_spec(input.protected, input.retention_locked).is_none()
            && window_end_spec(input.window_start_ms, input.lookback_days).is_ok()
            && !account_id_spec(input.account_id.spec_bytes())
    }

    pub open spec fn redshift_invalid_identity_spec(input: &RedshiftInput) -> bool {
        protection_reason_spec(input.protected, input.retention_locked).is_none()
            && window_end_spec(input.window_start_ms, input.lookback_days).is_ok()
            && !account_id_spec(input.account_id.spec_bytes())
    }

    pub open spec fn cache_invalid_window_spec(input: &CacheInput) -> bool {
        cache_engine_supported_spec(input.engine)
            && protection_reason_spec(input.protected, input.retention_locked).is_none()
            && window_end_spec(input.window_start_ms, input.lookback_days).is_err()
    }

    pub open spec fn redshift_invalid_window_spec(input: &RedshiftInput) -> bool {
        protection_reason_spec(input.protected, input.retention_locked).is_none()
            && window_end_spec(input.window_start_ms, input.lookback_days).is_err()
    }

    pub open spec fn window_error_reason_spec(
        start: i64,
        days: u16,
    ) -> NotAssessedReason {
        match window_end_spec(start, days) {
            Err(reason) => reason,
            Ok(_) => NotAssessedReason::InvalidWindow,
        }
    }

    pub open spec fn idle_finding_exact_spec(
        classification: Classification,
        check: CheckId,
        resource_id: Seq<char>,
        evidence: Evidence,
    ) -> bool {
        match classification {
            Classification::Idle { finding } =>
                finding.resource_id@ == resource_id
                    && finding.check == check
                    && finding.evidence == evidence
                    && finding.unpriced_reason == UnpricedReason::NoProvenBillableQuantity
                    && finding.remediation == policy_spec(check).remediation,
            _ => false,
        }
    }

    pub open spec fn not_assessed_exact_spec(
        classification: Classification,
        check: CheckId,
        reason: NotAssessedReason,
    ) -> bool {
        match classification {
            Classification::NotAssessed { check: actual, reason: actual_reason } =>
                actual == check && actual_reason == reason,
            _ => false,
        }
    }

    pub open spec fn not_eligible_exact_spec(
        classification: Classification,
        check: CheckId,
        reason: IneligibleReason,
    ) -> bool {
        match classification {
            Classification::NotEligible { check: actual, reason: actual_reason } =>
                actual == check && actual_reason == reason,
            _ => false,
        }
    }

    pub open spec fn no_finding_exact_spec(
        classification: Classification,
        check: CheckId,
    ) -> bool {
        match classification {
            Classification::NoFinding { check: actual } => actual == check,
            _ => false,
        }
    }

    pub open spec fn cache_idle_exact_spec(
        classification: Classification,
        input: &CacheInput,
    ) -> bool {
        match classification {
            Classification::Idle { finding } =>
                finding.resource_id@ == input.cluster_id@
                    && finding.check == CheckId::IdleElastiCacheCluster
                    && finding.evidence == Evidence::CacheCluster {
                        covered_nodes: input.nodes@.len() as usize,
                        days: input.lookback_days,
                    }
                    && finding.unpriced_reason == UnpricedReason::NoProvenBillableQuantity
                    && finding.remediation == Remediation::OwnerReviewBeforeCacheResizeOrRetirement,
            _ => false,
        }
    }

    pub open spec fn redshift_idle_exact_spec(
        classification: Classification,
        input: &RedshiftInput,
    ) -> bool {
        match classification {
            Classification::Idle { finding } =>
                finding.resource_id@ == input.cluster_id@
                    && finding.check == CheckId::IdleRedshiftCluster
                    && finding.evidence == Evidence::RedshiftCluster {
                        cpu_days: input.lookback_days,
                        connection_days: input.lookback_days,
                    }
                    && finding.unpriced_reason == UnpricedReason::NoProvenBillableQuantity
                    && finding.remediation == Remediation::OwnerReviewBeforeRedshiftSuspendOrResize,
            _ => false,
        }
    }

    /// Exact deployed cache classification, including the first adverse node.
    pub open spec fn cache_classification_exact_spec(
        classification: Classification,
        input: &CacheInput,
    ) -> bool {
        if !cache_engine_supported_spec(input.engine) {
            not_eligible_exact_spec(
                classification,
                CheckId::IdleElastiCacheCluster,
                IneligibleReason::UnsupportedEngine,
            )
        } else {
            match protection_reason_spec(input.protected, input.retention_locked) {
                Some(reason) => not_eligible_exact_spec(
                    classification,
                    CheckId::IdleElastiCacheCluster,
                    reason,
                ),
                None => match window_end_spec(input.window_start_ms, input.lookback_days) {
                    Err(reason) => not_assessed_exact_spec(
                        classification,
                        CheckId::IdleElastiCacheCluster,
                        reason,
                    ),
                    Ok(end) => {
                        if !account_id_spec(input.account_id.spec_bytes())
                            || !resource_identity_bytes_spec(
                                input.cluster_id.spec_bytes(),
                                input.region_id.spec_bytes(),
                            )
                        {
                            not_assessed_exact_spec(
                                classification,
                                CheckId::IdleElastiCacheCluster,
                                NotAssessedReason::InvalidIdentifier,
                            )
                        } else {
                            match cache_coverage_valid_spec(input) {
                                Err(reason) => not_assessed_exact_spec(
                                    classification,
                                    CheckId::IdleElastiCacheCluster,
                                    reason,
                                ),
                                Ok(()) => match cache_nodes_decision_spec(input, end, 0) {
                                    Err(reason) => not_assessed_exact_spec(
                                        classification,
                                        CheckId::IdleElastiCacheCluster,
                                        reason,
                                    ),
                                    Ok(false) => no_finding_exact_spec(
                                        classification,
                                        CheckId::IdleElastiCacheCluster,
                                    ),
                                    Ok(true) => cache_idle_exact_spec(classification, input),
                                },
                            }
                        }
                    }
                },
            }
        }
    }

    /// Exact deployed Redshift classification. Both series are validated before
    /// an active CPU reading can produce NoFinding, matching the executable.
    pub open spec fn redshift_classification_exact_spec(
        classification: Classification,
        input: &RedshiftInput,
    ) -> bool {
        match protection_reason_spec(input.protected, input.retention_locked) {
            Some(reason) => not_eligible_exact_spec(
                classification,
                CheckId::IdleRedshiftCluster,
                reason,
            ),
            None => match window_end_spec(input.window_start_ms, input.lookback_days) {
                Err(reason) => not_assessed_exact_spec(
                    classification,
                    CheckId::IdleRedshiftCluster,
                    reason,
                ),
                Ok(end) => {
                    if !account_id_spec(input.account_id.spec_bytes())
                        || !resource_identity_bytes_spec(
                            input.cluster_id.spec_bytes(),
                            input.region_id.spec_bytes(),
                        )
                    {
                        not_assessed_exact_spec(
                            classification,
                            CheckId::IdleRedshiftCluster,
                            NotAssessedReason::InvalidIdentifier,
                        )
                    } else {
                        match validate_series_metadata_spec(
                            &input.cpu,
                            redshift_cpu_rule_spec(),
                            input.cluster_id@,
                            input.region_id@,
                            input.cluster_id@,
                            input.window_start_ms,
                            end,
                        ) {
                            Err(reason) => not_assessed_exact_spec(
                                classification,
                                CheckId::IdleRedshiftCluster,
                                reason,
                            ),
                            Ok(cpu_zero) => match validate_series_metadata_spec(
                                &input.connections,
                                redshift_connections_rule_spec(),
                                input.cluster_id@,
                                input.region_id@,
                                input.cluster_id@,
                                input.window_start_ms,
                                end,
                            ) {
                                Err(reason) => not_assessed_exact_spec(
                                    classification,
                                    CheckId::IdleRedshiftCluster,
                                    reason,
                                ),
                                Ok(connections_zero) => {
                                    if !cpu_zero || !connections_zero {
                                        no_finding_exact_spec(
                                            classification,
                                            CheckId::IdleRedshiftCluster,
                                        )
                                    } else {
                                        redshift_idle_exact_spec(classification, input)
                                    }
                                }
                            },
                        }
                    }
                }
            },
        }
    }
}
