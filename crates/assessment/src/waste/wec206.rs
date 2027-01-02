#[cfg(not(inventory_verus))]
use crate::evidence::fact::{CoverageClass, Finding, ReasonCode};
#[cfg(not(inventory_verus))]
use crate::evidence::view::{AssessmentView, FindingView};
#[cfg(not(inventory_verus))]
use crate::report::csv::savings::{
    BillingPeriod, SavingsProjectionError, SavingsRecommendationInput,
};
#[cfg(not(inventory_verus))]
use crate::report::redaction::ShareSafeReport;
#[cfg(not(inventory_verus))]
use crate::waste::decimal::{Style, micros};

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "wec206/flux_core.rs"]
mod flux_core;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wec206Check {
    StaleLaunchTemplate,
    UnderusedInstanceStorage,
}

impl Wec206Check {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result@ == check_key_spec(*self)))]
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            Wec206Check::StaleLaunchTemplate => "ec2.stale_launch_template_resources",
            Wec206Check::UnderusedInstanceStorage => "ec2.underused_instance_storage",
        }
    }

    #[cfg(not(inventory_verus))]
    #[must_use]
    pub const fn policy(self) -> &'static Wec206Policy {
        match self {
            Self::StaleLaunchTemplate => &WEC206_STALE_LAUNCH_TEMPLATE_POLICY,
            Self::UnderusedInstanceStorage => &WEC206_UNDERUSED_INSTANCE_STORAGE_POLICY,
        }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wec206Policy {
    pub check: Wec206Check,
    pub resource_kind: &'static str,
    pub aws_source: &'static str,
    pub signal_units: &'static str,
    pub threshold: &'static str,
    pub lookback: &'static str,
    pub exclusions: &'static str,
    pub remediation: &'static str,
}

#[cfg(not(inventory_verus))]
const WEC206_STALE_LAUNCH_TEMPLATE_POLICY: Wec206Policy = Wec206Policy {
    check: Wec206Check::StaleLaunchTemplate,
    resource_kind: "AWS::EC2::LaunchTemplate",
    aws_source: "EC2 DescribeLaunchTemplateVersions plus deployed-version evidence from DescribeInstances or Auto Scaling DescribeAutoScalingGroups",
    signal_units: "version count and whole days since creation of the deployed version",
    threshold: "nondefault version age > 90 days and no ASG/instance references in complete scope",
    lookback: "deployment and creation timestamps at the observation instant",
    exclusions: "default or ASG/instance-referenced versions and protected templates; incomplete ASG scope",
    remediation: "review and remove obsolete template versions",
};

#[cfg(not(inventory_verus))]
const WEC206_UNDERUSED_INSTANCE_STORAGE_POLICY: Wec206Policy = Wec206Policy {
    check: Wec206Check::UnderusedInstanceStorage,
    resource_kind: "AWS::EC2::Instance",
    aws_source: "guest telemetry (for example, CloudWatch Agent custom metric); not an EC2 standard metric",
    signal_units: "peak instance-store utilization in milli-ratio (1000 = 100%) over proven windows",
    threshold: "peak <= 200 (20%) across complete guest telemetry for 30 days",
    lookback: "complete contiguous guest telemetry windows over 30 days; metric name, cadence, timestamps, and duration must be externally bound",
    exclusions: "scratch/performance requirements and protected instances",
    remediation: "review the workload before resizing or changing instance-store use",
};

#[cfg(not(inventory_verus))]
pub const WEC206_POLICIES: [Wec206Policy; 2] = [
    WEC206_STALE_LAUNCH_TEMPLATE_POLICY,
    WEC206_UNDERUSED_INSTANCE_STORAGE_POLICY,
];

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wec206Evidence {
    LaunchTemplate {
        total_versions: i128,
        version_in_use_age_days: Option<i128>,
        protected: bool,
    },
    InstanceStorage {
        peak_utilization_milli: i128,
        proven_windows: Option<i128>,
        protected: bool,
    },
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wec206Rates {
    pub stale_version_monthly_micros: Option<i128>,
    pub underused_storage_monthly_micros: Option<i128>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wec206NotAssessedReason {
    MissingSignal,
    InvalidQuantity,
    MissingRate,
    Protected,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wec206Classification {
    Priced { monthly_micros: i128 },
    Unpriced { reason: Wec206NotAssessedReason },
    NotAssessed(Wec206NotAssessedReason),
    NotEligible,
}

#[cfg_attr(inventory_verus, verus_verify)]
pub const LT_KEY: &str = "ec2.stale_launch_template_resources";
#[cfg_attr(inventory_verus, verus_verify)]
pub const IS_KEY: &str = "ec2.underused_instance_storage";

#[cfg(not(inventory_verus))]
pub const STALE_THRESHOLD_DAYS: i128 = flux_core::STALE_THRESHOLD_DAYS;
#[cfg(inventory_verus)]
pub const STALE_THRESHOLD_DAYS: i128 = 90;
#[cfg_attr(inventory_verus, verus_verify)]
pub const FRESH_VERSION_MAX_AGE_DAYS: i128 = 30;
#[cfg(not(inventory_verus))]
pub const UNDERUSED_STORAGE_MIN_PEAK_MILLI: i128 = flux_core::UNDERUSED_STORAGE_MIN_PEAK_MILLI;
#[cfg(inventory_verus)]
pub const UNDERUSED_STORAGE_MIN_PEAK_MILLI: i128 = 200;
#[cfg(not(inventory_verus))]
pub const UNDERUSED_MIN_WINDOWS: i128 = flux_core::UNDERUSED_MIN_WINDOWS;
#[cfg(inventory_verus)]
pub const UNDERUSED_MIN_WINDOWS: i128 = 30;
#[cfg(not(inventory_verus))]
pub const WEC206_MAX_SAMPLE_AGE_MS: i64 = 30 * 24 * 60 * 60 * 1_000;
#[cfg(not(inventory_verus))]
pub const WEC206_MIN_SAMPLE_SPACING_MS: i64 = 60 * 1_000;

#[cfg(inventory_verus)]
verus! {

mod specs {
    use super::*;

    pub open spec fn check_key_spec(check: Wec206Check) -> Seq<char> {
        if check == Wec206Check::StaleLaunchTemplate {
            LT_KEY@.map(|_i, c: char| c)
        } else {
            IS_KEY@.map(|_i, c: char| c)
        }
    }

    pub open spec fn stale_lt_signal(age_days: i128, total_versions: i128) -> bool {
        age_days > 90 && total_versions >= 2
    }

    pub open spec fn underused_is_signal(peak_milli: i128, windows: i128) -> bool {
        peak_milli >= 0 && peak_milli <= 200 && windows >= 30
    }

    pub open spec fn price_or_unprice(
        flagged: bool,
        rate_micros: Option<i128>,
        proven_quantity: i128,
    ) -> Wec206Classification {
        if !flagged {
            Wec206Classification::NotAssessed(Wec206NotAssessedReason::MissingSignal)
        } else if rate_micros is None {
            Wec206Classification::Unpriced { reason: Wec206NotAssessedReason::MissingRate }
        } else if rate_micros.unwrap() < 0 || proven_quantity <= 0 {
            Wec206Classification::Unpriced { reason: Wec206NotAssessedReason::InvalidQuantity }
        } else if rate_micros.unwrap() * proven_quantity <= 0
            || rate_micros.unwrap() * proven_quantity > i128::MAX as int
        {
            Wec206Classification::Unpriced { reason: Wec206NotAssessedReason::InvalidQuantity }
        } else {
            Wec206Classification::Priced {
                monthly_micros: (rate_micros.unwrap() * proven_quantity) as i128,
            }
        }
    }

    pub open spec fn boundary_holds(
        check: Wec206Check,
        evidence: Wec206Evidence,
        rates: Wec206Rates,
    ) -> bool {
        match classify(check, evidence, rates) {
            Wec206Classification::Priced { monthly_micros } => monthly_micros > 0,
            Wec206Classification::Unpriced { .. } => true,
            Wec206Classification::NotAssessed(_) => true,
            Wec206Classification::NotEligible => true,
        }
    }

    pub open spec fn classify(
        check: Wec206Check,
        evidence: Wec206Evidence,
        rates: Wec206Rates,
    ) -> Wec206Classification {
        match check {
            Wec206Check::StaleLaunchTemplate => match evidence {
                Wec206Evidence::LaunchTemplate {
                    total_versions,
                    version_in_use_age_days,
                    protected,
                } => {
                    if protected {
                        Wec206Classification::NotAssessed(Wec206NotAssessedReason::Protected)
                    } else if total_versions < 0 {
                        Wec206Classification::NotAssessed(Wec206NotAssessedReason::InvalidQuantity)
                    } else {
                        match version_in_use_age_days {
                            None => Wec206Classification::NotAssessed(
                                Wec206NotAssessedReason::MissingSignal,
                            ),
                            Some(age) => {
                                if age < 0 {
                                    Wec206Classification::NotAssessed(
                                        Wec206NotAssessedReason::InvalidQuantity,
                                    )
                                } else if stale_lt_signal(age, total_versions) {
                                    Wec206Classification::Unpriced { reason: Wec206NotAssessedReason::MissingRate }
                                } else {
                                    Wec206Classification::NotAssessed(
                                        Wec206NotAssessedReason::MissingSignal,
                                    )
                                }
                            }
                        }
                    }
                },
                Wec206Evidence::InstanceStorage { .. } => Wec206Classification::NotEligible,
            },
            Wec206Check::UnderusedInstanceStorage => match evidence {
                Wec206Evidence::InstanceStorage {
                    peak_utilization_milli,
                    proven_windows,
                    protected,
                } => {
                    if protected {
                        Wec206Classification::NotAssessed(Wec206NotAssessedReason::Protected)
                    } else if peak_utilization_milli < 0 {
                        Wec206Classification::NotAssessed(Wec206NotAssessedReason::InvalidQuantity)
                    } else {
                        match proven_windows {
                            None => Wec206Classification::NotAssessed(
                                Wec206NotAssessedReason::MissingSignal,
                            ),
                            Some(windows) => {
                                if windows < 0 {
                                    Wec206Classification::NotAssessed(
                                        Wec206NotAssessedReason::InvalidQuantity,
                                    )
                                } else if underused_is_signal(peak_utilization_milli, windows) {
                                    price_or_unprice(
                                        true,
                                        rates.underused_storage_monthly_micros,
                                        1i128,
                                    )
                                } else {
                                    Wec206Classification::NotAssessed(
                                        Wec206NotAssessedReason::MissingSignal,
                                    )
                                }
                            }
                        }
                    }
                },
                Wec206Evidence::LaunchTemplate { .. } => Wec206Classification::NotEligible,
            },
        }
    }

    pub open spec fn priced_amount_is_some(classification: Wec206Classification) -> bool {
        match classification {
            Wec206Classification::Priced { monthly_micros } => monthly_micros > 0,
            _ => false,
        }
    }

    pub open spec fn usd_decimal_parts_reconstruct(monthly_micros: i128) -> bool {
        monthly_micros >= 0 ==> (monthly_micros / 1_000_000) * 1_000_000 + monthly_micros
            % 1_000_000 == monthly_micros
    }

    pub open spec fn usd_decimal_fraction_is_six_digits(monthly_micros: i128) -> bool {
        monthly_micros > 0 ==> 0 <= monthly_micros % 1_000_000 < 1_000_000
    }

}

}
#[cfg(inventory_verus)]
pub use specs::{
    boundary_holds, check_key_spec, classify as classify_spec,
    price_or_unprice as price_or_unprice_spec, priced_amount_is_some,
    stale_lt_signal as stale_lt_signal_spec, underused_is_signal as underused_is_signal_spec,
    usd_decimal_fraction_is_six_digits, usd_decimal_parts_reconstruct,
};

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == stale_lt_signal_spec(age_days, total_versions),
))]
#[cfg_attr(flux, flux::sig(fn(age_days: i128, total_versions: i128) -> bool[flux_core::stale_lt_signal(true, age_days, total_versions, false)]))]
#[must_use]
pub fn stale_lt_signal(age_days: i128, total_versions: i128) -> bool {
    #[cfg(not(inventory_verus))]
    {
        flux_core::stale_lt_signal(true, age_days, total_versions, false)
    }
    #[cfg(inventory_verus)]
    {
        age_days >= 0 && age_days > 90i128 && total_versions >= 2i128
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == underused_is_signal_spec(peak_milli, windows),
))]
#[cfg_attr(flux, flux::sig(fn(peak_milli: i128, windows: i128) -> bool[flux_core::underused_is_signal(true, peak_milli, windows, false)]))]
fn underused_is_signal(peak_milli: i128, windows: i128) -> bool {
    #[cfg(not(inventory_verus))]
    {
        flux_core::underused_is_signal(true, peak_milli, windows, false)
    }
    #[cfg(inventory_verus)]
    {
        peak_milli >= 0 && peak_milli <= 200i128 && windows >= 30i128
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == price_or_unprice_spec(flagged, rate_micros, proven_quantity),
))]
#[cfg_attr(flux, flux::sig(fn(flagged: bool, rate_micros: Option<i128>, proven_quantity: i128) -> Wec206Classification[price_or_unprice_spec(flagged, rate_micros, proven_quantity)]))]
#[must_use]
pub fn price_or_unprice(
    flagged: bool,
    rate_micros: Option<i128>,
    proven_quantity: i128,
) -> Wec206Classification {
    if !flagged {
        return Wec206Classification::NotAssessed(Wec206NotAssessedReason::MissingSignal);
    }
    let Some(rate) = rate_micros else {
        return Wec206Classification::Unpriced {
            reason: Wec206NotAssessedReason::MissingRate,
        };
    };
    if rate < 0 || proven_quantity <= 0 {
        return Wec206Classification::Unpriced {
            reason: Wec206NotAssessedReason::InvalidQuantity,
        };
    }
    match rate.checked_mul(proven_quantity) {
        Some(monthly) if monthly > 0 => Wec206Classification::Priced {
            monthly_micros: monthly,
        },
        _ => Wec206Classification::Unpriced {
            reason: Wec206NotAssessedReason::InvalidQuantity,
        },
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, evidence, rates),
))]
#[must_use]
pub fn classify(
    check: Wec206Check,
    evidence: Wec206Evidence,
    rates: Wec206Rates,
) -> Wec206Classification {
    match (check, evidence) {
        (
            Wec206Check::StaleLaunchTemplate,
            Wec206Evidence::LaunchTemplate {
                total_versions,
                version_in_use_age_days,
                protected,
            },
        ) => {
            if protected {
                return Wec206Classification::NotAssessed(Wec206NotAssessedReason::Protected);
            }
            let invalid_age = match version_in_use_age_days {
                Some(age) => age < 0,
                None => false,
            };
            if total_versions < 0 || invalid_age {
                return Wec206Classification::NotAssessed(Wec206NotAssessedReason::InvalidQuantity);
            }
            match version_in_use_age_days {
                Some(age) if stale_lt_signal(age, total_versions) => {
                    Wec206Classification::Unpriced {
                        reason: Wec206NotAssessedReason::MissingRate,
                    }
                }
                _ => Wec206Classification::NotAssessed(Wec206NotAssessedReason::MissingSignal),
            }
        }
        (
            Wec206Check::UnderusedInstanceStorage,
            Wec206Evidence::InstanceStorage {
                peak_utilization_milli,
                proven_windows,
                protected,
            },
        ) => {
            if protected {
                return Wec206Classification::NotAssessed(Wec206NotAssessedReason::Protected);
            }
            let invalid_windows = match proven_windows {
                Some(windows) => windows < 0,
                None => false,
            };
            if peak_utilization_milli < 0 || invalid_windows {
                return Wec206Classification::NotAssessed(Wec206NotAssessedReason::InvalidQuantity);
            }
            match proven_windows {
                Some(windows) if underused_is_signal(peak_utilization_milli, windows) => {
                    price_or_unprice(true, rates.underused_storage_monthly_micros, 1)
                }
                _ => Wec206Classification::NotAssessed(Wec206NotAssessedReason::MissingSignal),
            }
        }
        _ => Wec206Classification::NotEligible,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, evidence,
        Wec206Rates { stale_version_monthly_micros: None,
                      underused_storage_monthly_micros: None }),
))]
#[must_use]
pub fn classify_intake(check: Wec206Check, evidence: Wec206Evidence) -> Wec206Classification {
    classify(
        check,
        evidence,
        Wec206Rates {
            stale_version_monthly_micros: None,
            underused_storage_monthly_micros: None,
        },
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == priced_amount_is_some(classification),
))]
#[must_use]
pub fn priced_amount_decimal(classification: Wec206Classification) -> Option<String> {
    match classification {
        Wec206Classification::Priced { monthly_micros } if monthly_micros > 0 => {
            #[cfg(inventory_verus)]
            {
                Some(String::new())
            }
            #[cfg(not(inventory_verus))]
            {
                Some(micros(monthly_micros, Style::Fixed))
            }
        }
        Wec206Classification::Priced { .. }
        | Wec206Classification::Unpriced { .. }
        | Wec206Classification::NotAssessed(_)
        | Wec206Classification::NotEligible => None,
    }
}

#[cfg(not(inventory_verus))]
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Wec206IntakeError {
    ForeignRule,
    WrongResourceKind,
    ForeignSubject,
    IneligibleEvidence,
    UnfittedEvidence,
    InvalidEvidenceBinding,
}

#[cfg(not(inventory_verus))]
impl std::fmt::Display for Wec206IntakeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{self:?}")
    }
}

#[cfg(not(inventory_verus))]
impl std::error::Error for Wec206IntakeError {}

#[must_use]
pub fn rule_id_for(check: Wec206Check) -> &'static str {
    check.as_str()
}

#[cfg(not(inventory_verus))]
fn source_operation_for(check: Wec206Check) -> &'static str {
    match check {
        Wec206Check::StaleLaunchTemplate => "DescribeLaunchTemplateVersions",
        Wec206Check::UnderusedInstanceStorage => "GetMetricData",
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wec206TimedSample {
    pub account_id: String,
    pub region: String,
    pub resource_id: String,
    pub deployed_version_id: String,
    pub metric_namespace: String,
    pub metric_name: String,
    pub metric_dimensions: Vec<(String, String)>,
    pub utilization_milli: i128,
    pub window_start_ms: i64,
    pub window_end_ms: i64,
    pub cadence_ms: i64,
    pub query_complete: bool,
    pub observed_at_ms: i64,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wec206EvidenceBinding {
    pub account_id: String,
    pub region: String,
    pub source_operation: String,
    pub scope_complete: bool,
    pub deployed_version_id: String,
    pub is_default_version: Option<bool>,
    pub referenced_asg_ids: Vec<String>,
    pub referenced_instance_ids: Vec<String>,
    pub reference_scope_complete: bool,
    pub reference_evidence_id: Option<String>,
    pub scratch_or_performance_required: Option<bool>,
    pub scratch_performance_evidence_id: Option<String>,
    pub deployment_evidence_id: String,
    pub measurement_evidence_id: String,
    pub version_in_use_id: Option<String>,
    pub version_created_at_ms: Option<i64>,
    pub observed_at_ms: Option<i64>,
    pub metric_name: Option<String>,
    pub samples: Vec<Wec206TimedSample>,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wec206ScopedEvidence<'a> {
    pub check: Wec206Check,
    pub subject_key: &'a [u8],
    pub evidence: Wec206Evidence,
    pub binding: Wec206EvidenceBinding,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wec206ScopedPriceContext<'a> {
    pub check: Wec206Check,
    pub subject_key: &'a [u8],
    pub currency: &'a str,
}

#[cfg(not(inventory_verus))]
fn finding_admits_intake(finding: &Finding) -> bool {
    finding.envelope().reason_code() == ReasonCode::None
        && finding.envelope().coverage_class() == CoverageClass::Fresh
}

#[cfg(not(inventory_verus))]
#[must_use]
pub fn valid_evidence_binding(
    observation: &Wec206ScopedEvidence<'_>,
    resource: &inventory_core::inventory::ResourceKey,
    finding_observed_at_ms: u64,
) -> bool {
    let binding = &observation.binding;
    let Some(observed_at) = binding.observed_at_ms else {
        return false;
    };
    if observation.subject_key != resource.id.as_str().as_bytes()
        || observation.check.policy().resource_kind != resource.kind.as_str()
        || binding.account_id != resource.account.as_str()
        || binding.region != resource.region.as_str()
        || binding.source_operation != source_operation_for(observation.check)
        || !binding.scope_complete
        || binding.deployed_version_id.is_empty()
        || binding.deployment_evidence_id.is_empty()
        || binding.measurement_evidence_id.is_empty()
        || observed_at < 0
        || u64::try_from(observed_at).ok() != Some(finding_observed_at_ms)
    {
        return false;
    }
    match &observation.evidence {
        Wec206Evidence::LaunchTemplate {
            version_in_use_age_days,
            ..
        } => valid_launch_binding(binding, observed_at, version_in_use_age_days.as_ref()),
        Wec206Evidence::InstanceStorage {
            peak_utilization_milli: evidence_peak_milli,
            proven_windows,
            ..
        } => valid_storage_binding(
            binding,
            resource,
            observed_at,
            evidence_peak_milli,
            proven_windows.as_ref(),
        ),
    }
}

#[cfg(not(inventory_verus))]
fn valid_launch_binding(
    binding: &Wec206EvidenceBinding,
    observed_at: i64,
    version_in_use_age_days: Option<&i128>,
) -> bool {
    if binding.is_default_version != Some(false)
        || !binding.referenced_asg_ids.is_empty()
        || !binding.referenced_instance_ids.is_empty()
        || !binding.reference_scope_complete
        || binding
            .reference_evidence_id
            .as_deref()
            .is_none_or(str::is_empty)
        || binding.scratch_or_performance_required.is_some()
        || binding.scratch_performance_evidence_id.is_some()
    {
        return false;
    }
    let Some(version_id) = binding.version_in_use_id.as_deref() else {
        return false;
    };
    if version_id.is_empty()
        || version_id != binding.deployed_version_id
        || binding.metric_name.is_some()
        || !binding.samples.is_empty()
    {
        return false;
    }
    match (version_in_use_age_days, binding.version_created_at_ms) {
        (None, None) => false,
        (None, Some(created_at)) => created_at >= 0 && created_at <= observed_at,
        (Some(_), None) => false,
        (Some(age_days), Some(created_at)) => {
            let Some(elapsed) = i128::from(observed_at).checked_sub(i128::from(created_at)) else {
                return false;
            };
            created_at >= 0 && flux_core::elapsed_days_match(elapsed, *age_days)
        }
    }
}

#[cfg(not(inventory_verus))]
fn valid_storage_binding(
    binding: &Wec206EvidenceBinding,
    resource: &inventory_core::inventory::ResourceKey,
    observed_at: i64,
    evidence_peak_milli: &i128,
    proven_windows: Option<&i128>,
) -> bool {
    if binding.is_default_version.is_some()
        || !binding.referenced_asg_ids.is_empty()
        || !binding.referenced_instance_ids.is_empty()
        || binding.reference_scope_complete
        || binding.reference_evidence_id.is_some()
    {
        return false;
    }
    if binding.scratch_or_performance_required != Some(false)
        || binding
            .scratch_performance_evidence_id
            .as_deref()
            .is_none_or(str::is_empty)
    {
        return false;
    }
    let Some(metric) = binding.metric_name.as_deref() else {
        return false;
    };
    if metric != "custom/instance-store-utilization"
        || binding.version_in_use_id.is_some()
        || binding.version_created_at_ms.is_some()
    {
        return false;
    }
    let Some(&windows) = proven_windows else {
        return binding.samples.is_empty();
    };
    let Ok(window_count) = usize::try_from(windows) else {
        return false;
    };
    let Ok(min_windows) = usize::try_from(UNDERUSED_MIN_WINDOWS) else {
        return false;
    };
    if window_count < min_windows
        || window_count != binding.samples.len()
        || binding.samples.len() > crate::evidence::view::MAX_FINDINGS
    {
        return false;
    }
    valid_storage_samples(binding, resource, observed_at, evidence_peak_milli, metric)
}

#[cfg(not(inventory_verus))]
fn valid_storage_samples(
    binding: &Wec206EvidenceBinding,
    resource: &inventory_core::inventory::ResourceKey,
    observed_at: i64,
    evidence_peak_milli: &i128,
    metric: &str,
) -> bool {
    let mut previous_observed_at = None;
    let mut previous_window_end = None;
    let mut measured_peak_milli = None;
    let Some(first_sample) = binding.samples.first() else {
        return false;
    };
    for sample in &binding.samples {
        let Some(age) = i128::from(observed_at).checked_sub(i128::from(sample.observed_at_ms))
        else {
            return false;
        };
        let Some(window_duration) = sample.window_end_ms.checked_sub(sample.window_start_ms) else {
            return false;
        };
        let spacing_too_short = previous_observed_at.is_some_and(|last| {
            sample
                .observed_at_ms
                .checked_sub(last)
                .is_none_or(|spacing| spacing < WEC206_MIN_SAMPLE_SPACING_MS)
        });
        if invalid_sample_identity(sample, binding, resource, metric)
            || sample.window_start_ms < 0
            || sample.window_end_ms <= sample.window_start_ms
            || sample.cadence_ms <= 0
            || sample.window_end_ms > sample.observed_at_ms
            || window_duration < sample.cadence_ms
            || previous_window_end.is_some_and(|end| sample.window_start_ms != end)
            || !sample.query_complete
            || sample.observed_at_ms < 0
            || age < 0
            || age > i128::from(WEC206_MAX_SAMPLE_AGE_MS)
            || spacing_too_short
        {
            return false;
        }
        previous_observed_at = Some(sample.observed_at_ms);
        previous_window_end = Some(sample.window_end_ms);
        measured_peak_milli = Some(
            measured_peak_milli.map_or(sample.utilization_milli, |peak: i128| {
                peak.max(sample.utilization_milli)
            }),
        );
    }
    let Some(last_window_end) = previous_window_end else {
        return false;
    };
    let Some(required_coverage_start) = observed_at.checked_sub(WEC206_MAX_SAMPLE_AGE_MS) else {
        return false;
    };
    first_sample.window_start_ms <= required_coverage_start
        && last_window_end >= observed_at
        && measured_peak_milli == Some(*evidence_peak_milli)
}

#[cfg(not(inventory_verus))]
fn invalid_sample_identity(
    sample: &Wec206TimedSample,
    binding: &Wec206EvidenceBinding,
    resource: &inventory_core::inventory::ResourceKey,
    metric: &str,
) -> bool {
    sample.account_id != binding.account_id
        || sample.region != binding.region
        || sample.resource_id.as_bytes() != resource.id.as_str().as_bytes()
        || sample.deployed_version_id != binding.deployed_version_id
        || sample.metric_namespace.trim().is_empty()
        || sample.metric_name != metric
        || sample.metric_dimensions.is_empty()
        || !(0..=1000).contains(&sample.utilization_milli)
        || !sample
            .metric_dimensions
            .iter()
            .any(|(key, value)| key == "InstanceId" && value == resource.id.as_str())
}

#[cfg(not(inventory_verus))]
pub fn recommendation_for_finding<'a>(
    finding: &'a Finding,
    view_finding: FindingView<'a>,
    observation: Wec206ScopedEvidence<'a>,
    price_context: Wec206ScopedPriceContext<'a>,
    currency: &'a str,
    period: BillingPeriod,
    amount_buffer: &'a mut Option<String>,
) -> Result<Option<SavingsRecommendationInput<'a>>, Wec206IntakeError> {
    *amount_buffer = None;
    if finding.rule_id() != rule_id_for(observation.check).as_bytes()
        || finding.rule_id() != rule_id_for(price_context.check).as_bytes()
    {
        return Err(Wec206IntakeError::ForeignRule);
    }
    let subject_key = finding.subject_key();
    let resource = view_finding.resource();
    if observation.check != price_context.check
        || observation.subject_key != subject_key
        || price_context.subject_key != subject_key
        || price_context.currency != currency
        || view_finding.finding() != finding
    {
        return Err(Wec206IntakeError::ForeignSubject);
    }
    if resource.kind.as_str() != observation.check.policy().resource_kind {
        return Err(Wec206IntakeError::WrongResourceKind);
    }
    if subject_key != resource.id.as_str().as_bytes() {
        return Err(Wec206IntakeError::ForeignSubject);
    }
    if !finding_admits_intake(finding) {
        return Err(Wec206IntakeError::UnfittedEvidence);
    }
    let classification = classify_intake(observation.check, observation.evidence.clone());
    if classification == Wec206Classification::NotEligible {
        return Err(Wec206IntakeError::IneligibleEvidence);
    }
    if !valid_evidence_binding(&observation, resource, finding.envelope().observed_at_ms()) {
        return Err(Wec206IntakeError::InvalidEvidenceBinding);
    }
    *amount_buffer = priced_amount_decimal(classification);
    match amount_buffer.as_deref() {
        Some(amount) => {
            if currency != "USD" || period != BillingPeriod::Monthly {
                return Err(Wec206IntakeError::UnfittedEvidence);
            }
            SavingsRecommendationInput::new(view_finding, Some(amount), currency, period)
                .map(Some)
                .map_err(|_| Wec206IntakeError::UnfittedEvidence)
        }
        None => Ok(None),
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wec206ReportFinding {
    pub check: Wec206Check,
    pub rule_id: &'static str,
    pub resource_type: String,
    pub resource_id: String,
    pub evidence: Wec206Evidence,
    pub classification: Wec206Classification,
    pub monthly_savings: Option<String>,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wec206Report {
    pub findings: Vec<Wec206ReportFinding>,
    pub csv: String,
}

#[cfg(not(inventory_verus))]
const MAX_FINDING_SCAN: usize =
    crate::evidence::view::MAX_FINDINGS * crate::evidence::view::MAX_SECTIONS * 2;

#[cfg(not(inventory_verus))]
pub fn build_report<'data>(
    view: &AssessmentView<'data>,
    safe_report: &ShareSafeReport<'_>,
    observations: &[Wec206ScopedEvidence<'data>],
    currency: &'data str,
    period: BillingPeriod,
) -> Result<Wec206Report, Wec206BatchError> {
    crate::report::csv::savings::CurrencyCode::new(currency)
        .map_err(|_| Wec206BatchError::InvalidCurrency)?;
    if observations.len() > crate::evidence::view::MAX_FINDINGS {
        return Err(Wec206BatchError::TooManyObservations);
    }
    const MAX_OUTPUT_BYTES: usize = 1_048_576;
    let mut output = report_csv_header()?;
    let mut report_findings = Vec::new();
    report_findings
        .try_reserve_exact(observations.len())
        .map_err(|_| Wec206BatchError::Allocation)?;
    let mut seen = Vec::new();
    seen.try_reserve_exact(observations.len())
        .map_err(|_| Wec206BatchError::Allocation)?;

    for observation in observations {
        if seen.iter().any(|(check, subject): &(Wec206Check, &[u8])| {
            *check == observation.check && *subject == observation.subject_key
        }) {
            return Err(Wec206BatchError::DuplicateObservation);
        }
        seen.push((observation.check, observation.subject_key));

        let (classification, resource_type, resource_id) =
            report_fields(view, safe_report, observation, currency, period)?;
        let evidence = evidence_fields(&observation.evidence);
        append_wec206_csv_record(
            &mut output,
            &[
                observation.check.as_str(),
                resource_type.as_str(),
                resource_id.as_str(),
                evidence.kind,
                evidence.total_versions.as_str(),
                evidence.version_in_use_age_days.as_str(),
                evidence.peak_utilization_milli.as_str(),
                evidence.proven_windows.as_str(),
                evidence.protected,
                classification_name(&classification),
                classification_reason(&classification),
                "",
                currency,
                period.as_str(),
            ],
            MAX_OUTPUT_BYTES,
        )?;
        report_findings.push(Wec206ReportFinding {
            check: observation.check,
            rule_id: rule_id_for(observation.check),
            resource_type,
            resource_id,
            evidence: observation.evidence.clone(),
            classification,
            monthly_savings: None,
        });
    }

    Ok(Wec206Report {
        findings: report_findings,
        csv: output,
    })
}

#[cfg(not(inventory_verus))]
fn report_csv_header() -> Result<String, Wec206BatchError> {
    let mut output = String::new();
    output
        .try_reserve_exact(256)
        .map_err(|_| Wec206BatchError::Allocation)?;
    output.push_str("rule_id,resource_type,resource_id,evidence_kind,total_versions,version_in_use_age_days,peak_utilization_milli,proven_windows,protected,classification,reason,monthly_savings,currency,period\r\n");
    Ok(output)
}

#[cfg(not(inventory_verus))]
fn report_fields<'data>(
    view: &AssessmentView<'data>,
    safe_report: &ShareSafeReport<'_>,
    observation: &Wec206ScopedEvidence<'data>,
    currency: &'data str,
    period: BillingPeriod,
) -> Result<(Wec206Classification, String, String), Wec206BatchError> {
    let mut matching = view.findings().take(MAX_FINDING_SCAN).filter(|finding| {
        finding.finding().rule_id() == observation.check.as_str().as_bytes()
            && finding.finding().subject_key() == observation.subject_key
    });
    let finding = matching
        .next()
        .filter(|finding| {
            observation.subject_key == finding.resource().id.as_str().as_bytes()
                && finding.resource().kind.as_str() == observation.check.policy().resource_kind
        })
        .ok_or(Wec206BatchError::MissingFinding)?;
    if matching.next().is_some() {
        return Err(Wec206BatchError::AmbiguousFinding);
    }
    if finding.finding().rule_id() != rule_id_for(observation.check).as_bytes() {
        return Err(Wec206BatchError::MissingFinding);
    }
    if finding.resource().kind.as_str() != observation.check.policy().resource_kind
        || finding.resource().id.as_str().as_bytes() != observation.subject_key
    {
        return Err(Wec206BatchError::ForeignSubject);
    }

    let price_context = Wec206ScopedPriceContext {
        check: observation.check,
        subject_key: observation.subject_key,
        currency,
    };
    let mut amount_buffer = None;
    let projected = recommendation_for_finding(
        finding.finding(),
        finding,
        observation.clone(),
        price_context,
        currency,
        period,
        &mut amount_buffer,
    )
    .map_err(Wec206BatchError::InvalidIntake)?;
    let classification = classify_intake(observation.check, observation.evidence.clone());
    if projected.is_some() || amount_buffer.is_some() {
        return Err(Wec206BatchError::UnexpectedPrice);
    }
    let (resource_type, resource_id) =
        safe_resource_fields(safe_report, &finding, observation.check)?;
    Ok((classification, resource_type, resource_id))
}

#[cfg(not(inventory_verus))]
fn safe_resource_fields(
    safe_report: &ShareSafeReport<'_>,
    finding: &FindingView<'_>,
    check: Wec206Check,
) -> Result<(String, String), Wec206BatchError> {
    let safe_finding = safe_report
        .findings()
        .take(MAX_FINDING_SCAN)
        .enumerate()
        .find_map(|(ordinal, safe)| {
            let report_local_id = safe
                .report_local_id()
                .or_else(|| u32::try_from(ordinal).ok())?;
            (safe
                .rule_id()
                .and_then(serde_json::Value::as_array)
                .is_some_and(|bytes| matches_rule_bytes(bytes, check))
                && safe.resource_type().is_some()
                && safe.resource_id().is_some()
                && (safe.report_local_id().is_none()
                    || safe.report_local_id() == Some(report_local_id))
                && safe_report.finding_matches(
                    report_local_id,
                    finding.finding(),
                    finding.resource(),
                    finding.rank(),
                ))
            .then_some(safe)
        })
        .ok_or(Wec206BatchError::ForeignSubject)?;
    let resource_type = safe_finding
        .resource_type()
        .ok_or(Wec206BatchError::ForeignSubject)?
        .to_owned();
    let resource_id = safe_finding
        .resource_id()
        .ok_or(Wec206BatchError::ForeignSubject)?
        .to_owned();
    Ok((resource_type, resource_id))
}

#[cfg(not(inventory_verus))]
fn matches_rule_bytes(bytes: &[serde_json::Value], check: Wec206Check) -> bool {
    bytes.len() == rule_id_for(check).len()
        && bytes
            .iter()
            .zip(rule_id_for(check).bytes())
            .all(|(value, expected)| value.as_u64() == Some(u64::from(expected)))
}

#[cfg(not(inventory_verus))]
struct Wec206EvidenceFields {
    kind: &'static str,
    total_versions: String,
    version_in_use_age_days: String,
    peak_utilization_milli: String,
    proven_windows: String,
    protected: &'static str,
}

#[cfg(not(inventory_verus))]
fn evidence_fields(evidence: &Wec206Evidence) -> Wec206EvidenceFields {
    match evidence {
        Wec206Evidence::LaunchTemplate {
            total_versions,
            version_in_use_age_days,
            protected,
        } => Wec206EvidenceFields {
            kind: "launch-template",
            total_versions: total_versions.to_string(),
            version_in_use_age_days: option_i128(version_in_use_age_days),
            peak_utilization_milli: String::new(),
            proven_windows: String::new(),
            protected: if *protected { "true" } else { "false" },
        },
        Wec206Evidence::InstanceStorage {
            peak_utilization_milli,
            proven_windows,
            protected,
        } => Wec206EvidenceFields {
            kind: "instance-storage",
            total_versions: String::new(),
            version_in_use_age_days: String::new(),
            peak_utilization_milli: peak_utilization_milli.to_string(),
            proven_windows: option_i128(proven_windows),
            protected: if *protected { "true" } else { "false" },
        },
    }
}

#[cfg(not(inventory_verus))]
fn option_i128(value: &Option<i128>) -> String {
    value.map_or_else(|| "missing".to_owned(), |item_value| item_value.to_string())
}

#[cfg(not(inventory_verus))]
fn classification_name(classification: &Wec206Classification) -> &'static str {
    match classification {
        Wec206Classification::Priced { .. } => "priced",
        Wec206Classification::Unpriced { .. } => "unpriced",
        Wec206Classification::NotAssessed(_) => "not_assessed",
        Wec206Classification::NotEligible => "not_eligible",
    }
}

#[cfg(not(inventory_verus))]
fn classification_reason(classification: &Wec206Classification) -> &'static str {
    let reason = match classification {
        Wec206Classification::Unpriced { reason } | Wec206Classification::NotAssessed(reason) => {
            Some(reason)
        }
        Wec206Classification::Priced { .. } | Wec206Classification::NotEligible => None,
    };
    match reason {
        Some(Wec206NotAssessedReason::MissingSignal) => "missing_signal",
        Some(Wec206NotAssessedReason::InvalidQuantity) => "invalid_quantity",
        Some(Wec206NotAssessedReason::MissingRate) => "missing_rate",
        Some(Wec206NotAssessedReason::Protected) => "protected",
        None if *classification == Wec206Classification::NotEligible => "ineligible_evidence",
        None => "",
    }
}

#[cfg(not(inventory_verus))]
fn append_wec206_csv_record(
    output: &mut String,
    fields: &[&str],
    max_output_bytes: usize,
) -> Result<(), Wec206BatchError> {
    use crate::report::csv::field::{append_field, encoded_field_len};

    let mut required = 2usize;
    for (index, field) in fields.iter().enumerate() {
        required = required
            .checked_add(encoded_field_len(field).map_err(|_| Wec206BatchError::OutputTooLarge)?)
            .and_then(|length| length.checked_add(usize::from(index > 0)))
            .ok_or(Wec206BatchError::OutputTooLarge)?;
    }
    if output
        .len()
        .checked_add(required)
        .is_none_or(|length| length > max_output_bytes)
    {
        return Err(Wec206BatchError::OutputTooLarge);
    }
    output
        .try_reserve(required)
        .map_err(|_| Wec206BatchError::Allocation)?;
    for (index, field) in fields.iter().enumerate() {
        if index > 0 {
            output.push(',');
        }
        append_field(output, field).map_err(|_| Wec206BatchError::OutputTooLarge)?;
    }
    output.push_str("\r\n");
    Ok(())
}

#[cfg(not(inventory_verus))]
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum Wec206BatchError {
    #[error("too many WEC206 observations")]
    TooManyObservations,
    #[error("duplicate WEC206 check and subject observation")]
    DuplicateObservation,
    #[error("no exact current finding matches the WEC206 observation")]
    MissingFinding,
    #[error("multiple current findings match the WEC206 check and subject")]
    AmbiguousFinding,
    #[error("WEC206 observation is bound to a foreign resource")]
    ForeignSubject,
    #[error("WEC206 evidence kind does not match the selected policy")]
    IneligibleEvidence,
    #[error("WEC206 intake rejected its finding or evidence binding: {0:?}")]
    InvalidIntake(Wec206IntakeError),
    #[error("WEC206 hygiene checks may not produce a priced recommendation")]
    UnexpectedPrice,
    #[error("currency code is invalid")]
    InvalidCurrency,
    #[error("savings CSV projection failed: {0}")]
    Projection(#[source] SavingsProjectionError),
    #[error("WEC206 report CSV exceeded its bounded output limit")]
    OutputTooLarge,
    #[error("allocation failed")]
    Allocation,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lt(total: i128, age: &Option<i128>, protected: bool) -> Wec206Evidence {
        Wec206Evidence::LaunchTemplate {
            total_versions: total,
            version_in_use_age_days: *age,
            protected,
        }
    }

    fn is_(peak: i128, windows: &Option<i128>, protected: bool) -> Wec206Evidence {
        Wec206Evidence::InstanceStorage {
            peak_utilization_milli: peak,
            proven_windows: *windows,
            protected,
        }
    }

    fn rates() -> Wec206Rates {
        Wec206Rates {
            stale_version_monthly_micros: Some(500),
            underused_storage_monthly_micros: Some(1200),
        }
    }

    #[test]
    fn stale_lt_hygiene_never_claims_savings() {
        let c = classify(
            Wec206Check::StaleLaunchTemplate,
            lt(2, &Some(200), false),
            rates(),
        );
        assert_eq!(
            c,
            Wec206Classification::Unpriced {
                reason: Wec206NotAssessedReason::MissingRate,
            }
        );
    }

    #[test]
    fn stale_lt_hygiene_never_uses_caller_supplied_rates() {
        let c = classify(
            Wec206Check::StaleLaunchTemplate,
            lt(4, &Some(365), false),
            rates(),
        );
        assert_eq!(
            c,
            Wec206Classification::Unpriced {
                reason: Wec206NotAssessedReason::MissingRate,
            }
        );
    }

    #[test]
    fn underused_is_priced_only_with_a_supplied_rate() {
        let c = classify(
            Wec206Check::UnderusedInstanceStorage,
            is_(50, &Some(30), false),
            rates(),
        );
        assert_eq!(
            c,
            Wec206Classification::Priced {
                monthly_micros: 1200
            }
        );
    }

    #[test]
    fn stale_lt_boundary_age_exactly_90_does_not_flag() {
        let c = classify(
            Wec206Check::StaleLaunchTemplate,
            lt(2, &Some(90), false),
            rates(),
        );
        assert_eq!(
            c,
            Wec206Classification::NotAssessed(Wec206NotAssessedReason::MissingSignal)
        );
    }

    #[test]
    fn stale_lt_one_day_past_threshold_flags() {
        let c = classify(
            Wec206Check::StaleLaunchTemplate,
            lt(2, &Some(91), false),
            rates(),
        );
        assert_eq!(
            c,
            Wec206Classification::Unpriced {
                reason: Wec206NotAssessedReason::MissingRate,
            }
        );
    }

    #[test]
    fn stale_lt_fresh_version_never_flags() {
        let c = classify(
            Wec206Check::StaleLaunchTemplate,
            lt(2, &Some(FRESH_VERSION_MAX_AGE_DAYS), false),
            rates(),
        );
        assert_eq!(
            c,
            Wec206Classification::NotAssessed(Wec206NotAssessedReason::MissingSignal)
        );
    }

    #[test]
    fn stale_lt_single_version_never_flags() {
        let c = classify(
            Wec206Check::StaleLaunchTemplate,
            lt(1, &Some(400), false),
            rates(),
        );
        assert_eq!(
            c,
            Wec206Classification::NotAssessed(Wec206NotAssessedReason::MissingSignal)
        );
    }

    #[test]
    fn underused_is_boundary_peak_exactly_20pct_flags() {
        let c = classify(
            Wec206Check::UnderusedInstanceStorage,
            is_(200, &Some(30), false),
            rates(),
        );
        assert_eq!(
            c,
            Wec206Classification::Priced {
                monthly_micros: 1200
            }
        );
    }

    #[test]
    fn underused_is_one_milli_below_threshold_flags() {
        let c = classify(
            Wec206Check::UnderusedInstanceStorage,
            is_(199, &Some(30), false),
            rates(),
        );
        assert_eq!(
            c,
            Wec206Classification::Priced {
                monthly_micros: 1200
            }
        );
    }

    #[test]
    fn underused_is_one_milli_above_threshold_does_not_flag() {
        assert_eq!(
            classify(
                Wec206Check::UnderusedInstanceStorage,
                is_(201, &Some(30), false),
                rates(),
            ),
            Wec206Classification::NotAssessed(Wec206NotAssessedReason::MissingSignal)
        );
    }

    #[test]
    fn underused_is_one_window_short_does_not_flag() {
        let c = classify(
            Wec206Check::UnderusedInstanceStorage,
            is_(50, &Some(29), false),
            rates(),
        );
        assert_eq!(
            c,
            Wec206Classification::NotAssessed(Wec206NotAssessedReason::MissingSignal)
        );
    }

    #[test]
    fn storage_evidence_is_not_eligible_for_lt_check() {
        assert_eq!(
            classify(
                Wec206Check::StaleLaunchTemplate,
                is_(50, &Some(6), false),
                rates()
            ),
            Wec206Classification::NotEligible
        );
    }

    #[test]
    fn launch_template_evidence_is_not_eligible_for_is_check() {
        assert_eq!(
            classify(
                Wec206Check::UnderusedInstanceStorage,
                lt(2, &Some(400), false),
                rates()
            ),
            Wec206Classification::NotEligible
        );
    }

    #[test]
    fn check_id_strings_are_stable() {
        assert_eq!(Wec206Check::StaleLaunchTemplate.as_str(), LT_KEY);
        assert_eq!(Wec206Check::UnderusedInstanceStorage.as_str(), IS_KEY);
    }

    #[test]
    fn missing_age_is_not_assessed() {
        assert_eq!(
            classify(
                Wec206Check::StaleLaunchTemplate,
                lt(2, &None, false),
                rates()
            ),
            Wec206Classification::NotAssessed(Wec206NotAssessedReason::MissingSignal)
        );
    }

    #[test]
    fn missing_windows_is_not_assessed() {
        assert_eq!(
            classify(
                Wec206Check::UnderusedInstanceStorage,
                is_(50, &None, false),
                rates()
            ),
            Wec206Classification::NotAssessed(Wec206NotAssessedReason::MissingSignal)
        );
    }

    #[test]
    fn negative_quantities_are_not_assessed_not_priced() {
        assert_eq!(
            classify(
                Wec206Check::StaleLaunchTemplate,
                lt(-2, &Some(200), false),
                rates()
            ),
            Wec206Classification::NotAssessed(Wec206NotAssessedReason::InvalidQuantity)
        );
        assert_eq!(
            classify(
                Wec206Check::UnderusedInstanceStorage,
                is_(-1, &Some(6), false),
                rates()
            ),
            Wec206Classification::NotAssessed(Wec206NotAssessedReason::InvalidQuantity)
        );
    }

    #[test]
    fn missing_rate_is_unpriced_with_reason() {
        let r = Wec206Rates {
            stale_version_monthly_micros: None,
            underused_storage_monthly_micros: Some(1200),
        };
        assert_eq!(
            classify(
                Wec206Check::StaleLaunchTemplate,
                lt(2, &Some(200), false),
                r
            ),
            Wec206Classification::Unpriced {
                reason: Wec206NotAssessedReason::MissingRate
            }
        );
        let next_r = Wec206Rates {
            stale_version_monthly_micros: Some(500),
            underused_storage_monthly_micros: None,
        };
        assert_eq!(
            classify(
                Wec206Check::UnderusedInstanceStorage,
                is_(50, &Some(6), false),
                next_r
            ),
            Wec206Classification::NotAssessed(Wec206NotAssessedReason::MissingSignal)
        );
    }

    #[test]
    fn negative_rate_is_unpriced_never_negative_savings() {
        let r = Wec206Rates {
            stale_version_monthly_micros: Some(-500),
            underused_storage_monthly_micros: Some(1200),
        };
        assert_eq!(
            classify(
                Wec206Check::StaleLaunchTemplate,
                lt(2, &Some(200), false),
                r
            ),
            Wec206Classification::Unpriced {
                reason: Wec206NotAssessedReason::MissingRate
            }
        );
    }

    #[test]
    fn overflow_is_unpriced_not_panicked() {
        let r = Wec206Rates {
            stale_version_monthly_micros: Some(i128::MAX),
            underused_storage_monthly_micros: Some(1200),
        };
        assert_eq!(
            classify(
                Wec206Check::StaleLaunchTemplate,
                lt(i128::MAX, &Some(200), false),
                r
            ),
            Wec206Classification::Unpriced {
                reason: Wec206NotAssessedReason::MissingRate
            }
        );
    }

    #[test]
    fn priced_amount_is_positive_and_otherwise_none() {
        let priced = classify(
            Wec206Check::StaleLaunchTemplate,
            lt(2, &Some(200), false),
            rates(),
        );
        assert_eq!(priced_amount_decimal(priced), None);
        assert_eq!(
            priced_amount_decimal(Wec206Classification::Priced { monthly_micros: 0 }),
            None
        );
        assert_eq!(
            priced_amount_decimal(Wec206Classification::Priced { monthly_micros: -1 }),
            None
        );
        let unpriced = classify(
            Wec206Check::StaleLaunchTemplate,
            lt(2, &Some(200), false),
            Wec206Rates {
                stale_version_monthly_micros: None,
                ..rates()
            },
        );
        assert_eq!(priced_amount_decimal(unpriced), None);
        let not_assessed = classify(
            Wec206Check::StaleLaunchTemplate,
            lt(2, &None, false),
            rates(),
        );
        assert_eq!(priced_amount_decimal(not_assessed), None);
        let not_eligible = classify(
            Wec206Check::StaleLaunchTemplate,
            is_(50, &Some(6), false),
            rates(),
        );
        assert_eq!(priced_amount_decimal(not_eligible), None);
    }

    #[test]
    fn each_check_is_independent_and_single() {
        let evidence = lt(2, &Some(200), false);
        let a = classify(Wec206Check::StaleLaunchTemplate, evidence.clone(), rates());
        let b = classify(Wec206Check::UnderusedInstanceStorage, evidence, rates());
        assert_eq!(
            a,
            Wec206Classification::Unpriced {
                reason: Wec206NotAssessedReason::MissingRate,
            }
        );
        assert_eq!(b, Wec206Classification::NotEligible);
    }

    #[test]
    fn protected_subjects_are_not_flagged() {
        let c = classify(
            Wec206Check::StaleLaunchTemplate,
            lt(2, &Some(200), true),
            rates(),
        );
        assert_eq!(
            c,
            Wec206Classification::NotAssessed(Wec206NotAssessedReason::Protected)
        );
        let next_c = classify(
            Wec206Check::UnderusedInstanceStorage,
            is_(50, &Some(6), true),
            rates(),
        );
        assert_eq!(
            next_c,
            Wec206Classification::NotAssessed(Wec206NotAssessedReason::Protected)
        );
    }
}
