use vstd::prelude::*;

use super::{
    assess, baseline_default, check_id_str, deployed_amounts_valid, deployed_fields_valid,
    deployed_invalid, deployed_observation_valid, deployed_qualifies, deployed_ready,
    deployed_scope_valid, iops_rule, published_micros, rule_for, throughput_rule, Assessment,
    AwsSource, CheckId, DependencyScope, DeploymentEvidence, EvidenceUnit, ExcessPrice,
    ProtectionStatus, RetentionStatus, Unpriced, VolumeEvidence, VolumeKind,
};

verus! {
    fn evidence(
        check: CheckId,
        provisioned: i128,
        observed: Option<i128>,
        lookback_days: Option<u16>,
    ) -> DeploymentEvidence {
        let rule = rule_for(check);
        DeploymentEvidence {
            volume: VolumeEvidence {
                provisioned,
                max_observed: observed,
                lookback_days,
            },
            kind: Some(rule.eligible_kind),
            config_source: Some(rule.config_source),
            metric_source: Some(rule.metric_source),
            unit: Some(rule.unit),
            scope: DependencyScope::Known,
            protection: ProtectionStatus::Unprotected,
            retention: RetentionStatus::None,
        }
    }

    pub fn deployed_ids_keep_their_own_evidence_and_price() {
        proof! {
            reveal(deployed_fields_valid);
            reveal(deployed_amounts_valid);
            reveal(deployed_observation_valid);
            reveal(deployed_scope_valid);
            reveal(deployed_ready);
            reveal(deployed_qualifies);
            reveal(deployed_invalid);
        }
        let throughput_evidence = evidence(CheckId::ExcessThroughput, 500, Some(120), Some(30));
        let throughput_price = Some(ExcessPrice {
            priced_quantity: 375,
            monthly_micros: 2625,
        });
        assert(deployed_ready(CheckId::ExcessThroughput, throughput_evidence, throughput_price));
        assert(deployed_qualifies(CheckId::ExcessThroughput, throughput_evidence));
        let throughput = assess(CheckId::ExcessThroughput, throughput_evidence, throughput_price);
        assert(throughput == Assessment::Priced {
            excess: 375,
            monthly_micros: 2625,
        });
        assert(published_micros(throughput) == Some(2625));
        let wrong_throughput_id = assess(CheckId::ExcessIops, throughput_evidence, throughput_price);
        assert(deployed_invalid(CheckId::ExcessIops, throughput_evidence, throughput_price));
        assert(match wrong_throughput_id {
            Assessment::NotAssessed(_) => true,
            _ => false,
        });
        assert(published_micros(wrong_throughput_id).is_none());

        let iops_evidence = evidence(CheckId::ExcessIops, 5000, Some(2900), Some(30));
        let iops_price = Some(ExcessPrice {
            priced_quantity: 2000,
            monthly_micros: 8000,
        });
        assert(deployed_ready(CheckId::ExcessIops, iops_evidence, iops_price));
        assert(deployed_qualifies(CheckId::ExcessIops, iops_evidence));
        let iops = assess(CheckId::ExcessIops, iops_evidence, iops_price);
        assert(iops == Assessment::Priced {
            excess: 2000,
            monthly_micros: 8000,
        });
        assert(published_micros(iops) == Some(8000));
        let wrong_iops_id = assess(CheckId::ExcessThroughput, iops_evidence, iops_price);
        assert(deployed_invalid(CheckId::ExcessThroughput, iops_evidence, iops_price));
        assert(match wrong_iops_id {
            Assessment::NotAssessed(_) => true,
            _ => false,
        });
        assert(published_micros(wrong_iops_id).is_none());
        assert(CheckId::ExcessThroughput != CheckId::ExcessIops);
    }

    pub fn every_invalid_input_is_unknown_and_unpublished(
        check: CheckId,
        input: DeploymentEvidence,
        price: Option<ExcessPrice>,
    )
        requires deployed_invalid(check, input, price),
    {
        let result = assess(check, input, price);
        assert(match result {
            Assessment::NotAssessed(_) => true,
            _ => false,
        });
        assert(published_micros(result).is_none());
    }

    pub fn every_active_counterexample_is_below_threshold(
        check: CheckId,
        input: DeploymentEvidence,
        price: Option<ExcessPrice>,
    )
        requires
            deployed_ready(check, input, price),
            match input.volume.max_observed {
                Some(observed) => observed > rule_for(check).threshold,
                None => false,
            },
    {
        proof! {
            reveal(deployed_fields_valid);
            reveal(deployed_amounts_valid);
            reveal(deployed_observation_valid);
            reveal(deployed_scope_valid);
            reveal(deployed_ready);
            reveal(deployed_qualifies);
            reveal(deployed_invalid);
        }
        assert(!deployed_qualifies(check, input));
        let result = assess(check, input, price);
        assert(result == Assessment::BelowThreshold);
        assert(published_micros(result).is_none());
    }

    pub fn accepted_then_adverse_has_no_stale_success() {
        proof! {
            reveal(deployed_fields_valid);
            reveal(deployed_amounts_valid);
            reveal(deployed_observation_valid);
            reveal(deployed_scope_valid);
            reveal(deployed_ready);
            reveal(deployed_qualifies);
            reveal(deployed_invalid);
        }
        let check = CheckId::ExcessThroughput;
        let price = Some(ExcessPrice {
            priced_quantity: 375,
            monthly_micros: 2625,
        });
        let accepted_input = evidence(check, 500, Some(120), Some(30));
        let accepted = assess(check, accepted_input, price);
        assert(accepted == Assessment::Priced {
            excess: 375,
            monthly_micros: 2625,
        });
        assert(published_micros(accepted) == Some(2625));

        let missing_observation = evidence(check, 500, None, Some(30));
        assert(deployed_invalid(check, missing_observation, price));
        let unknown = assess(check, missing_observation, price);
        assert(match unknown {
            Assessment::NotAssessed(_) => true,
            _ => false,
        });
        assert(published_micros(unknown).is_none());

        let short_interval = evidence(check, 500, Some(120), Some(29));
        assert(deployed_invalid(check, short_interval, price));
        let unknown = assess(check, short_interval, price);
        assert(match unknown {
            Assessment::NotAssessed(_) => true,
            _ => false,
        });
        assert(published_micros(unknown).is_none());

        let mut missing_scope = evidence(check, 500, Some(120), Some(30));
        missing_scope.scope = DependencyScope::Unknown;
        assert(deployed_invalid(check, missing_scope, price));
        let unknown = assess(check, missing_scope, price);
        assert(match unknown {
            Assessment::NotAssessed(_) => true,
            _ => false,
        });
        assert(published_micros(unknown).is_none());

        let active_input = evidence(check, 500, Some(126), Some(30));
        let active = assess(check, active_input, price);
        assert(active == Assessment::BelowThreshold);
        assert(published_micros(active).is_none());
    }

    pub fn exact_thresholds_and_unpriced_reasons_are_total() {
        proof! {
            reveal(deployed_fields_valid);
            reveal(deployed_amounts_valid);
            reveal(deployed_observation_valid);
            reveal(deployed_scope_valid);
            reveal(deployed_ready);
            reveal(deployed_qualifies);
            reveal(deployed_invalid);
        }
        let throughput = CheckId::ExcessThroughput;
        let at_threshold = evidence(throughput, 125, Some(120), Some(30));
        assert(assess(throughput, at_threshold, None) == Assessment::BelowThreshold);
        let above_threshold = evidence(throughput, 126, Some(125), Some(30));
        let one = Some(ExcessPrice { priced_quantity: 1, monthly_micros: 7 });
        assert(assess(throughput, above_threshold, one) == Assessment::Priced {
            excess: 1,
            monthly_micros: 7,
        });
        let no_rate = assess(throughput, above_threshold, None);
        assert(no_rate == Assessment::Unpriced {
            excess: 1,
            reason: Unpriced::NoProvenRate,
        });
        assert(published_micros(no_rate).is_none());
        let mismatch = assess(
            throughput,
            above_threshold,
            Some(ExcessPrice { priced_quantity: 2, monthly_micros: 7 }),
        );
        assert(mismatch == Assessment::Unpriced {
            excess: 1,
            reason: Unpriced::QuantityMismatch,
        });
        assert(published_micros(mismatch).is_none());

        let iops = CheckId::ExcessIops;
        let at_threshold = evidence(iops, 3000, Some(2900), Some(30));
        assert(assess(iops, at_threshold, None) == Assessment::BelowThreshold);
        let above_threshold = evidence(iops, 3001, Some(3000), Some(30));
        assert(assess(iops, above_threshold, one) == Assessment::Priced {
            excess: 1,
            monthly_micros: 7,
        });
        let active = evidence(iops, 3001, Some(3001), Some(30));
        assert(assess(iops, active, one) == Assessment::BelowThreshold);
    }

    pub fn protection_and_retention_never_publish_amounts() {
        let check = CheckId::ExcessIops;
        let price = Some(ExcessPrice {
            priced_quantity: 2000,
            monthly_micros: 8000,
        });
        let mut protected = evidence(check, 5000, Some(2900), Some(30));
        protected.protection = ProtectionStatus::Protected;
        let protected_result = assess(check, protected, price);
        assert(match protected_result {
            Assessment::Priced { .. } | Assessment::Unpriced { .. } => false,
            _ => true,
        });
        assert(published_micros(protected_result).is_none());

        let mut retained = evidence(check, 5000, Some(2900), Some(30));
        retained.retention = RetentionStatus::Retained;
        let retained_result = assess(check, retained, price);
        assert(match retained_result {
            Assessment::Priced { .. } | Assessment::Unpriced { .. } => false,
            _ => true,
        });
        assert(published_micros(retained_result).is_none());
    }

    pub fn rule_table_and_baseline_are_bounded() {
        assert(check_id_str(CheckId::ExcessThroughput) == "webs03.excess_gp3_throughput");
        assert(check_id_str(CheckId::ExcessIops) == "webs03.excess_gp3_iops");
        let baseline = baseline_default();
        assert(baseline.included_throughput_mibs == 125 && baseline.included_iops == 3000);
        let throughput = throughput_rule();
        assert(throughput.check == CheckId::ExcessThroughput);
        assert(throughput.eligible_kind == VolumeKind::Gp3);
        assert(throughput.config_source == AwsSource::Config);
        assert(throughput.metric_source == AwsSource::CloudWatch);
        assert(throughput.unit == EvidenceUnit::ThroughputMibs);
        assert(throughput.threshold == 125 && throughput.lookback_days == 30);
        assert(throughput.honor_protection && throughput.honor_retention);
        let iops = iops_rule();
        assert(iops.check == CheckId::ExcessIops);
        assert(iops.eligible_kind == VolumeKind::Gp3);
        assert(iops.config_source == AwsSource::Config);
        assert(iops.metric_source == AwsSource::CloudWatch);
        assert(iops.unit == EvidenceUnit::Iops);
        assert(iops.threshold == 3000 && iops.lookback_days == 30);
        assert(iops.honor_protection && iops.honor_retention);
        assert(throughput.check != iops.check);
        assert(throughput.unit != iops.unit);
    }
}
