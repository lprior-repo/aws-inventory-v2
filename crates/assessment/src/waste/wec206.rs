//! wec206 — EC2 waste checks: `stale_launch_template` and
//! `underused_instance_storage`.
//!
//! Policy scope and signal contract:
//! - `wec206.stale_launch_template` applies to an EC2 launch template with at
//!   least two versions when the version observed in use is older than 180
//!   days. EC2 `DescribeLaunchTemplateVersions` supplies version creation
//!   times; EC2 `DescribeInstances` or Auto Scaling `DescribeAutoScalingGroups`
//!   must establish the deployed version. The producer computes elapsed whole
//!   days at the observation instant. Protected templates
//!   are excluded. Review references before deleting old versions; this hygiene
//!   finding does not assert cost.
//! - `wec206.underused_instance_storage` applies only to EC2 instance-store
//!   utilization, not EBS volumes. AWS/EC2 does not expose guest filesystem
//!   occupancy as a standard instance metric; `peak_utilization_milli` must be
//!   derived from guest telemetry (for example, a CloudWatch Agent custom
//!   metric) as a ratio where 1000 = 100%. A peak below 200 (20%) across at
//!   least six proven windows flags the instance. Protected instances are
//!   excluded. This evidence type does not encode the metric name, sampling
//!   cadence, timestamps, or lookback duration, so callers must prove those
//!   details and cannot treat six windows as a fixed calendar lookback. Review
//!   the workload before resizing; this hygiene signal alone proves no avoided
//!   spend.
//!
//! Single-source production logic (no mirrored engine): every function is the
//! one used in production and carries the in-repo Verus attributes
//! (`verus_verify` / `verus_spec`) with a Flux signature where a refinement
//! applies, mirroring `evidence::e06::decision`. The stale-launch-template
//! signal is the proven age in days of the launch-template version in use;
//! the underused-instance-storage signal is the metered peak storage
//! utilization ratio over proven observation windows. Both signals are
//! integer scaled (days, milli-ratio) and every quantity is checked
//! arithmetic; a removed required field yields `NotAssessed` with an explicit
//! reason — never a negative, a zero, or a savings claim.
//!
//! The arithmetic classifier can model rates for isolated policy proofs, but
//! neither signal proves avoidable billed spend: template versions are not
//! individually metered, and low instance-storage utilization does not prove
//! an instance can be stopped. Production intake therefore strips synthetic
//! rates and leaves qualifying observations `Unpriced` until an exact dated
//! EC2 offer and independently proven avoidable quantity are available.
//!
//! Each check ID is isolated: a launch template never matches the storage
//! check and an instance never matches the template check, so only its own
//! ID, evidence and priced component (or explicit unpriced reason) is
//! emitted.
//!
//! The production consumer is the existing savings projection
//! (`crate::report::csv::savings`): because this hygiene policy has no proven
//! billable avoided quantity, its adapter emits no savings recommendation and
//! the CSV retains explicit `unknown` coverage. Arithmetic-only
//! [`priced_amount_decimal`] results are not used by production intake.
// The savings-projection adapter depends on crate-internal evidence and
// report types. Those types are not part of the standalone Verus proof
// root (`specs/verus/proofAiwec206.rs` compiles this file via `#[path]`,
// where `crate::` has no `evidence`/`report`), so the adapter is isolated
// to cargo builds and stays outside the verified core.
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

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(not(inventory_verus))]
#[path = "wec206/flux_core.rs"]
mod flux_core;

/// Stable check IDs — one per EC2 waste check.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wec206Check {
    /// Launch template whose version in use is stale while newer versions exist.
    StaleLaunchTemplate,
    /// Instance whose metered peak storage utilization stays underused.
    UnderusedInstanceStorage,
}

impl Wec206Check {
    /// Stable registration key; never renumbered.
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result@ == check_key_spec(*self)))]
    pub const fn as_str(&self) -> &'static str {
        match self {
            Wec206Check::StaleLaunchTemplate => "wec206.stale_launch_template",
            Wec206Check::UnderusedInstanceStorage => "wec206.underused_instance_storage",
        }
    }

    #[cfg(not(inventory_verus))]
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
    threshold: "at least 2 versions and deployed version age > 180 days",
    lookback: "deployment and creation timestamps at the observation instant; no rolling lookback",
    exclusions: "protected templates",
    remediation: "review and remove obsolete template versions",
};

#[cfg(not(inventory_verus))]
const WEC206_UNDERUSED_INSTANCE_STORAGE_POLICY: Wec206Policy = Wec206Policy {
    check: Wec206Check::UnderusedInstanceStorage,
    resource_kind: "AWS::EC2::Instance",
    aws_source: "guest telemetry (for example, CloudWatch Agent custom metric); not an EC2 standard metric",
    signal_units: "peak instance-store utilization in milli-ratio (1000 = 100%) over proven windows",
    threshold: "peak < 200 (20%) over at least 6 proven windows",
    lookback: "producer-defined windows; metric name, cadence, timestamps, and duration must be externally bound",
    exclusions: "protected instances and EBS-backed utilization signals",
    remediation: "review the workload before resizing or changing instance-store use",
};

#[cfg(not(inventory_verus))]
pub const WEC206_POLICIES: [Wec206Policy; 2] = [
    WEC206_STALE_LAUNCH_TEMPLATE_POLICY,
    WEC206_UNDERUSED_INSTANCE_STORAGE_POLICY,
];

/// Proven per-subject evidence. Absent fields mean unknown, never zero.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wec206Evidence {
    LaunchTemplate {
        /// Proven count from EC2 `DescribeLaunchTemplateVersions`; to establish
        /// deployment/attachment, evidence must also reference the in-use
        /// version observed in EC2 instances or ASG launch configuration.
        /// This hygiene evidence does not prove a billable quantity.
        total_versions: i128,
        /// Elapsed whole days from version creation to observation for the
        /// deployed version established by EC2/ASG evidence; `None` if that
        /// version or either timestamp is unobserved.
        version_in_use_age_days: Option<i128>,
        /// Protection or retention policy blocks cleanup guidance.
        protected: bool,
    },
    InstanceStorage {
        /// Peak guest-telemetry instance-store utilization ratio in milli-ratio
        /// (1000 = 100%); this is not an EBS metric or an EC2 standard metric.
        /// The producer must bind it to a named metric, sampling cadence and
        /// timestamps outside this policy type.
        peak_utilization_milli: i128,
        /// Proven observation windows backing the peak; `None` when no window
        /// was observed.
        proven_windows: Option<i128>,
        /// Protection or retention policy blocks cleanup guidance.
        protected: bool,
    },
}

/// Synthetic monthly micros for isolated classifier arithmetic only. These
/// are not an authoritative quote or production price input; `None` leaves a
/// flagged classification explicitly `Unpriced`.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wec206Rates {
    /// Monthly cost per stale launch-template version.
    pub stale_version_monthly_micros: Option<i128>,
    /// Monthly cost of one underused instance-storage month.
    pub underused_storage_monthly_micros: Option<i128>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wec206NotAssessedReason {
    /// A required proven field was absent.
    MissingSignal,
    /// A proven quantity (version count, ratio, windows) or rate is negative.
    InvalidQuantity,
    /// The rate needed to price the flagged quantity was not resolved.
    MissingRate,
    /// Protection or retention policy forbids cleanup guidance.
    Protected,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wec206Classification {
    /// Flagged waste with a priced monthly component.
    Priced { monthly_micros: i128 },
    /// Evidence proven but the item is unpriced: explicit reason, no amount.
    Unpriced { reason: Wec206NotAssessedReason },
    /// Evidence insufficient to assess; no savings claim.
    NotAssessed(Wec206NotAssessedReason),
    /// Subject kind does not match this check's eligible kind.
    NotEligible,
}

/// Stable check keys; never renumbered.
#[cfg_attr(inventory_verus, verus_verify)]
pub const LT_KEY: &'static str = "wec206.stale_launch_template";
#[cfg_attr(inventory_verus, verus_verify)]
pub const IS_KEY: &'static str = "wec206.underused_instance_storage";

#[cfg(not(inventory_verus))]
pub const STALE_THRESHOLD_DAYS: i128 = flux_core::STALE_THRESHOLD_DAYS;
#[cfg(inventory_verus)]
pub const STALE_THRESHOLD_DAYS: i128 = 180;
/// A version in use at or below this age is fresh; never flagged.
#[cfg_attr(inventory_verus, verus_verify)]
pub const FRESH_VERSION_MAX_AGE_DAYS: i128 = 30;
#[cfg(not(inventory_verus))]
pub const UNDERUSED_STORAGE_MIN_PEAK_MILLI: i128 = flux_core::UNDERUSED_STORAGE_MIN_PEAK_MILLI;
#[cfg(inventory_verus)]
pub const UNDERUSED_STORAGE_MIN_PEAK_MILLI: i128 = 200;
#[cfg(not(inventory_verus))]
pub const UNDERUSED_MIN_WINDOWS: i128 = flux_core::UNDERUSED_MIN_WINDOWS;
#[cfg(inventory_verus)]
pub const UNDERUSED_MIN_WINDOWS: i128 = 6;
/// A telemetry sample must be no older than this bounded observation window.
#[cfg(not(inventory_verus))]
pub const WEC206_MAX_SAMPLE_AGE_MS: i64 = 30 * 24 * 60 * 60 * 1_000;
/// Samples must represent distinct windows rather than repeated reads.
#[cfg(not(inventory_verus))]
pub const WEC206_MIN_SAMPLE_SPACING_MS: i64 = 60 * 1_000;

// =====================================================================
// Spec layer. In Verus mode these are the trusted definitions the exec
// functions below are verified against via `verus_verify` / `verus_spec`
// postconditions; in cargo mode they are inert (cfg'd out) and the exec
// functions are the single production implementation.
// =====================================================================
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

    /// Flagged when the version in use is strictly older than the threshold
    /// and the template still owns at least two versions.
    pub open spec fn stale_lt_signal(age_days: i128, total_versions: i128) -> bool {
        age_days > 180 && total_versions >= 2
    }

    /// Flagged when the proven peak stays below the minimum over at least the
    /// minimum proven windows.
    pub open spec fn underused_is_signal(peak_milli: i128, windows: i128) -> bool {
        peak_milli < 200 && windows >= 6
    }

    /// The single pricing decision: a flagged item with an unresolved rate
    /// stays `Unpriced`; a negative rate or non-positive proven quantity never
    /// prices; otherwise the flagged amount is rate times quantity.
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

    /// The either-side invariant: a Priced result is strictly positive, an
    /// Unpriced result carries only an explicit reason (no amount), and
    /// NotAssessed / NotEligible never price.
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

    /// Classify one subject against one check: eligibility gate, quantity
    /// validity, signal presence, then the flag-and-price decision.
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
                                    match total_versions.checked_sub(1) {
                                        Some(stale_versions) => price_or_unprice(
                                            true,
                                            rates.stale_version_monthly_micros,
                                            stale_versions,
                                        ),
                                        None => Wec206Classification::NotAssessed(
                                            Wec206NotAssessedReason::InvalidQuantity,
                                        ),
                                    }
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

    /// A priced amount exists only for a strictly positive `Priced`
    /// classification; zero, negative and every other outcome leave it unset.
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

} // verus!
#[cfg(inventory_verus)]
pub use specs::{
    boundary_holds, check_key_spec, classify as classify_spec,
    price_or_unprice as price_or_unprice_spec, priced_amount_is_some,
    stale_lt_signal as stale_lt_signal_spec, underused_is_signal as underused_is_signal_spec,
    usd_decimal_fraction_is_six_digits, usd_decimal_parts_reconstruct,
};

/// Production stale launch-template signal, matching the Verus policy spec.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == stale_lt_signal_spec(age_days, total_versions),
))]
#[cfg_attr(flux, flux::sig(fn(age_days: i128, total_versions: i128) -> bool[flux_core::stale_lt_signal(true, age_days, total_versions, false)]))]
fn stale_lt_signal(age_days: i128, total_versions: i128) -> bool {
    #[cfg(not(inventory_verus))]
    {
        flux_core::stale_lt_signal(true, age_days, total_versions, false)
    }
    #[cfg(inventory_verus)]
    {
        age_days > 180 && total_versions >= 2
    }
}

/// Production underused-storage signal, matching the Verus policy spec.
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
        peak_milli < 200 && windows >= 6
    }
}

// =====================================================================
// Production functions — single source, verified against the spec layer.
// =====================================================================

/// The single pricing decision: a flagged item with an unresolved rate stays
/// `Unpriced`; a negative rate or a non-positive proven quantity (including a
/// rate-times-quantity overflow that does not stay positive) never prices.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == price_or_unprice_spec(flagged, rate_micros, proven_quantity),
))]
#[cfg_attr(flux, flux::sig(fn(flagged: bool, rate_micros: Option<i128>, proven_quantity: i128) -> Wec206Classification[price_or_unprice_spec(flagged, rate_micros, proven_quantity)]))]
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

/// Classify one subject against one check. Returns `NotEligible` when the
/// evidence kind does not match the check's eligible kind, `NotAssessed` when
/// required evidence is missing or invalid, otherwise the flag-and-price
/// decision.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, evidence, rates),
))]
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
                    let stale_versions = total_versions.checked_sub(1);
                    match stale_versions {
                        Some(count) => {
                            price_or_unprice(true, rates.stale_version_monthly_micros, count)
                        }
                        None => Wec206Classification::NotAssessed(
                            Wec206NotAssessedReason::InvalidQuantity,
                        ),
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

/// Classify the production intake without treating caller-supplied monthly
/// micros as an authoritative EC2 quote. These hygiene signals do not identify
/// a billable, avoidable EC2 quantity: stale template versions are not billed
/// individually, and low instance-storage utilization does not prove the
/// instance can be stopped or terminated. Until evidence and an exact dated
/// EC2 offer establish such a quantity, qualifying findings stay explicitly
/// unpriced. The pure `classify` function remains for arithmetic policy
/// verification, but the only production intake calls this rate-less adapter.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, evidence,
        Wec206Rates { stale_version_monthly_micros: None,
                      underused_storage_monthly_micros: None }),
))]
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

// =====================================================================
// Rule-specific intake into the existing savings projection.
// =====================================================================

/// Amount string for a priced classification: integer USD micros rendered
/// with six fractional digits (e.g. 500 micros => "0.000500"). Unpriced
/// items never allocate.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == priced_amount_is_some(classification),
))]
pub fn priced_amount_decimal(classification: Wec206Classification) -> Option<String> {
    match classification {
        Wec206Classification::Priced { monthly_micros } if monthly_micros > 0 => {
            #[cfg(inventory_verus)]
            {
                Some(String::new())
            }
            #[cfg(not(inventory_verus))]
            {
                let whole = monthly_micros / 1_000_000;
                let frac = monthly_micros % 1_000_000;
                Some(format!("{whole}.{:06}", frac))
            }
        }
        _ => None,
    }
}

/// Rule-specific intake failures, each an explicit rejection with a reason.
#[cfg(not(inventory_verus))]
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Wec206IntakeError {
    /// The finding does not carry the exact rule id requested by the caller.
    ForeignRule,
    /// Observation does not match the AWS resource kind declared by its check.
    WrongResourceKind,
    /// Observation is not bound to this check, finding, and exact resource identity.
    ForeignSubject,
    /// Evidence carries the wrong kind for the selected policy check.
    IneligibleEvidence,
    /// The finding is not fresh, its view is not the exact finding, or the
    /// observation/rate is absent or malformed.
    UnfittedEvidence,
    /// Deployment identity or required observation timing is absent or invalid.
    InvalidEvidenceBinding,
}

#[must_use]
pub fn rule_id_for(check: Wec206Check) -> &'static str {
    check.as_str()
}

/// Real observation values bound to a single check and subject, not a cost
/// amount or a value inferred from one. This Rust type cannot attest its AWS
/// query, timestamps, metric name, cadence, or window boundaries. The upstream
/// producer is responsible for binding those dimensions to source evidence;
/// the current assessment finding's evidence link is not a proof of this
/// caller-supplied observation's origin.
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
    pub window_start_ms: i64,
    pub window_end_ms: i64,
    pub cadence_ms: i64,
    pub query_complete: bool,
    pub observed_at_ms: i64,
}

/// Runtime provenance the scalar policy classifier cannot carry. A launch
/// template must bind its age to the exact deployed version and timestamps;
/// instance-storage samples must all bind to the same resource, deployment,
/// metric, and bounded, ordered observation window.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wec206EvidenceBinding {
    /// AWS account and region to which the source query is explicitly scoped.
    pub account_id: String,
    pub region: String,
    /// Source operation and completed scope outcome for this identity.
    pub source_operation: String,
    pub scope_complete: bool,
    /// Exact deployment identity. For a launch template this is its version ID.
    pub deployed_version_id: String,
    /// Source evidence identity binding this deployment to the resource.
    pub deployment_evidence_id: String,
    /// Source evidence identity binding timestamped measurements to the deployment.
    pub measurement_evidence_id: String,
    /// Independently observed version-in-use identity for launch templates.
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

/// Currency and identity context for an intentionally unpriced hygiene finding.
/// No caller-provided amount is accepted: neither stale launch-template
/// versions nor low instance-storage utilization proves avoidable EC2 spend.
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
pub fn valid_evidence_binding(
    observation: &Wec206ScopedEvidence<'_>,
    resource: &inventory_core::inventory::ResourceKey,
    finding_observed_at_ms: u64,
) -> bool {
    let binding = &observation.binding;
    let Some(observed_at) = binding.observed_at_ms else {
        return false;
    };
    if binding.account_id != resource.account.as_str()
        || binding.region != resource.region.as_str()
        || binding.source_operation.is_empty()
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
        } => {
            let (Some(version_id), Some(created_at)) = (
                binding.version_in_use_id.as_deref(),
                binding.version_created_at_ms,
            ) else {
                return false;
            };
            let elapsed = i128::from(observed_at) - i128::from(created_at);
            !version_id.is_empty()
                && version_id == binding.deployed_version_id
                && created_at >= 0
                && version_in_use_age_days
                    .as_ref()
                    .is_none_or(|age_days| flux_core::elapsed_days_match(elapsed, *age_days))
                && binding.metric_name.is_none()
                && binding.samples.is_empty()
        }
        Wec206Evidence::InstanceStorage { proven_windows, .. } => {
            let Some(metric) = binding.metric_name.as_deref() else {
                return false;
            };
            if metric.trim().is_empty()
                || binding.version_in_use_id.is_some()
                || binding.version_created_at_ms.is_some()
            {
                return false;
            }
            let Some(windows) = *proven_windows else {
                return binding.samples.is_empty();
            };
            let Ok(window_count) = usize::try_from(windows) else {
                return false;
            };
            if metric.trim().is_empty()
                || binding.version_in_use_id.is_some()
                || binding.version_created_at_ms.is_some()
                || window_count < UNDERUSED_MIN_WINDOWS as usize
                || window_count != binding.samples.len()
                || binding.samples.len() > crate::evidence::view::MAX_FINDINGS
            {
                return false;
            }
            let mut previous_observed_at = None;
            let mut previous_window_end = None;
            for sample in &binding.samples {
                let age = i128::from(observed_at) - i128::from(sample.observed_at_ms);
                if sample.account_id != binding.account_id
                    || sample.region != binding.region
                    || sample.resource_id.as_bytes() != resource.id.as_str().as_bytes()
                    || sample.deployed_version_id != binding.deployed_version_id
                    || sample.metric_namespace.trim().is_empty()
                    || sample.metric_name != metric
                    || sample.metric_dimensions.is_empty()
                    || !sample
                        .metric_dimensions
                        .iter()
                        .any(|(key, value)| key == "InstanceId" && value == resource.id.as_str())
                    || sample.window_start_ms < 0
                    || sample.window_end_ms <= sample.window_start_ms
                    || sample.cadence_ms <= 0
                    || sample.window_end_ms > sample.observed_at_ms
                    || sample.window_end_ms - sample.window_start_ms < sample.cadence_ms
                    || previous_window_end.is_some_and(|end| sample.window_start_ms < end)
                    || !sample.query_complete
                    || sample.observed_at_ms < 0
                    || age < 0
                    || age > i128::from(WEC206_MAX_SAMPLE_AGE_MS)
                    || previous_observed_at.is_some_and(|last| {
                        sample.observed_at_ms - last < WEC206_MIN_SAMPLE_SPACING_MS
                    })
                {
                    return false;
                }
                previous_observed_at = Some(sample.observed_at_ms);
                previous_window_end = Some(sample.window_end_ms);
            }
            true
        }
    }
}

/// Projects only fresh findings with exact identity-bound observation and
/// currency context through the existing savings pipeline. Since this policy
/// proves no billable avoided quantity, it emits no savings recommendation;
/// caller-provided amounts cannot override the core's MissingRate result.
/// `amount_buffer` is cleared on every call.
///
/// Cargo-build-only: this adapter joins the verified core above to the
/// crate's savings projection, whose types do not exist in the standalone
/// Verus proof root.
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
            SavingsRecommendationInput::new(view_finding, Some(amount), currency, period)
                .map(Some)
                .map_err(|_| Wec206IntakeError::UnfittedEvidence)
        }
        None => Ok(None),
    }
}

/// One exact current EC2 waste finding and its independently supplied
/// observation. The classification always carries the explicit unpriced or
/// not-assessed reason; these hygiene checks never assert billable savings.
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

/// Policy results joined to a share-safe assessment and its savings projection.
/// The typed findings retain each stable check ID, the exact input evidence,
/// and the explicit unpriced result instead of collapsing the checks into
/// indistinguishable generic unknown-coverage rows.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wec206Report {
    pub findings: Vec<Wec206ReportFinding>,
    pub csv: String,
}

/// Build a report for current WEC206 observations and project its unpriced
/// rows through the deployed savings CSV encoder. The report is returned only
/// after the entire batch has validated and projected.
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
    const MAX_FINDING_SCAN: usize =
        crate::evidence::view::MAX_FINDINGS * crate::evidence::view::MAX_SECTIONS * 2;
    if observations.len() > crate::evidence::view::MAX_FINDINGS {
        return Err(Wec206BatchError::TooManyObservations);
    }
    const MAX_OUTPUT_BYTES: usize = 1_048_576;
    let mut output = String::new();
    output
        .try_reserve_exact(256)
        .map_err(|_| Wec206BatchError::Allocation)?;
    output.push_str("rule_id,resource_type,resource_id,evidence_kind,total_versions,version_in_use_age_days,peak_utilization_milli,proven_windows,protected,classification,reason,monthly_savings,currency,period\r\n");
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

        let mut matching = view.findings().take(MAX_FINDING_SCAN).filter(|finding| {
            finding.finding().rule_id() == observation.check.as_str().as_bytes()
                && finding.finding().subject_key() == observation.subject_key
        });
        let finding = matching.next().ok_or(Wec206BatchError::MissingFinding)?;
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
        let finding_index = view
            .findings()
            .take(MAX_FINDING_SCAN)
            .position(|current| {
                current.finding() == finding.finding()
                    && current.resource() == finding.resource()
                    && current.rank() == finding.rank()
            })
            .ok_or(Wec206BatchError::MissingFinding)?;
        let view_ordinal =
            u32::try_from(finding_index).map_err(|_| Wec206BatchError::MissingFinding)?;
        let safe_finding = safe_report
            .findings()
            .take(MAX_FINDING_SCAN)
            .nth(finding_index)
            .filter(|safe| {
                safe.rule_id().and_then(serde_json::Value::as_str)
                    == Some(observation.check.as_str())
                    && safe.resource_type().is_some()
                    && safe.resource_id().is_some()
                    && (safe.report_local_id().is_none()
                        || safe.report_local_id() == Some(view_ordinal))
                    && safe_report.finding_matches(
                        view_ordinal,
                        finding.finding(),
                        finding.resource(),
                        finding.rank(),
                    )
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
        let evidence = evidence_fields(&observation.evidence);
        append_wec206_csv_record(
            &mut output,
            [
                observation.check.as_str(),
                resource_type.as_str(),
                resource_id.as_str(),
                evidence.kind,
                evidence.total_versions.as_str(),
                evidence.version_in_use_age_days.as_str(),
                evidence.peak_utilization_milli.as_str(),
                evidence.proven_windows.as_str(),
                evidence.protected,
                classification_name(classification),
                classification_reason(classification),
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
struct Wec206EvidenceFields {
    kind: &'static str,
    total_versions: String,
    version_in_use_age_days: String,
    peak_utilization_milli: String,
    proven_windows: String,
    protected: &'static str,
}

#[cfg(not(inventory_verus))]
/// Converts each evidence field once for a CSV record; the callers borrow these fields.
fn evidence_fields(evidence: &Wec206Evidence) -> Wec206EvidenceFields {
    match evidence {
        Wec206Evidence::LaunchTemplate {
            total_versions,
            version_in_use_age_days,
            protected,
        } => Wec206EvidenceFields {
            kind: "launch-template",
            total_versions: total_versions.to_string(),
            version_in_use_age_days: option_i128(*version_in_use_age_days),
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
            proven_windows: option_i128(*proven_windows),
            protected: if *protected { "true" } else { "false" },
        },
    }
}

#[cfg(not(inventory_verus))]
fn option_i128(value: Option<i128>) -> String {
    value.map_or_else(|| "missing".to_owned(), |value| value.to_string())
}

#[cfg(not(inventory_verus))]
fn classification_name(classification: Wec206Classification) -> &'static str {
    match classification {
        Wec206Classification::Priced { .. } => "priced",
        Wec206Classification::Unpriced { .. } => "unpriced",
        Wec206Classification::NotAssessed(_) => "not_assessed",
        Wec206Classification::NotEligible => "not_eligible",
    }
}

#[cfg(not(inventory_verus))]
fn classification_reason(classification: Wec206Classification) -> &'static str {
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
        None if classification == Wec206Classification::NotEligible => "ineligible_evidence",
        None => "",
    }
}

#[cfg(not(inventory_verus))]
fn append_wec206_csv_record(
    output: &mut String,
    fields: [&str; 14],
    max_output_bytes: usize,
) -> Result<(), Wec206BatchError> {
    use crate::report::csv::field::{append_field, encoded_field_len};

    let mut required = 2usize;
    for (index, field) in fields.into_iter().enumerate() {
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
    for (index, field) in fields.into_iter().enumerate() {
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

    fn lt(total: i128, age: Option<i128>, protected: bool) -> Wec206Evidence {
        Wec206Evidence::LaunchTemplate {
            total_versions: total,
            version_in_use_age_days: age,
            protected,
        }
    }

    fn is_(peak: i128, windows: Option<i128>, protected: bool) -> Wec206Evidence {
        Wec206Evidence::InstanceStorage {
            peak_utilization_milli: peak,
            proven_windows: windows,
            protected,
        }
    }

    fn rates() -> Wec206Rates {
        Wec206Rates {
            stale_version_monthly_micros: Some(500),
            underused_storage_monthly_micros: Some(1200),
        }
    }

    // ---- happy paths ----

    #[test]
    fn stale_lt_priced_for_two_versions() {
        // 1 stale version in use out of 2 proven versions @500 micros.
        let c = classify(
            Wec206Check::StaleLaunchTemplate,
            lt(2, Some(200), false),
            rates(),
        );
        assert_eq!(
            c,
            Wec206Classification::Priced {
                monthly_micros: 500
            }
        );
    }

    #[test]
    fn stale_lt_prices_each_stale_version() {
        // 4 versions => 3 stale versions @500 micros each.
        let c = classify(
            Wec206Check::StaleLaunchTemplate,
            lt(4, Some(365), false),
            rates(),
        );
        assert_eq!(
            c,
            Wec206Classification::Priced {
                monthly_micros: 1500
            }
        );
    }

    #[test]
    fn underused_is_priced_for_proven_windows() {
        // Peak 5% (< 20%) over 6 proven windows @1200 micros.
        let c = classify(
            Wec206Check::UnderusedInstanceStorage,
            is_(50, Some(6), false),
            rates(),
        );
        assert_eq!(
            c,
            Wec206Classification::Priced {
                monthly_micros: 1200
            }
        );
    }

    // ---- threshold exactness on both sides ----

    #[test]
    fn stale_lt_boundary_age_exactly_180_does_not_flag() {
        let c = classify(
            Wec206Check::StaleLaunchTemplate,
            lt(2, Some(180), false),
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
            lt(2, Some(181), false),
            rates(),
        );
        assert_eq!(
            c,
            Wec206Classification::Priced {
                monthly_micros: 500
            }
        );
    }

    #[test]
    fn stale_lt_fresh_version_never_flags() {
        let c = classify(
            Wec206Check::StaleLaunchTemplate,
            lt(2, Some(FRESH_VERSION_MAX_AGE_DAYS), false),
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
            lt(1, Some(400), false),
            rates(),
        );
        assert_eq!(
            c,
            Wec206Classification::NotAssessed(Wec206NotAssessedReason::MissingSignal)
        );
    }

    #[test]
    fn underused_is_boundary_peak_exactly_20pct_does_not_flag() {
        let c = classify(
            Wec206Check::UnderusedInstanceStorage,
            is_(200, Some(6), false),
            rates(),
        );
        assert_eq!(
            c,
            Wec206Classification::NotAssessed(Wec206NotAssessedReason::MissingSignal)
        );
    }

    #[test]
    fn underused_is_one_milli_below_threshold_flags() {
        let c = classify(
            Wec206Check::UnderusedInstanceStorage,
            is_(199, Some(6), false),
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
    fn underused_is_one_window_short_does_not_flag() {
        let c = classify(
            Wec206Check::UnderusedInstanceStorage,
            is_(50, Some(5), false),
            rates(),
        );
        assert_eq!(
            c,
            Wec206Classification::NotAssessed(Wec206NotAssessedReason::MissingSignal)
        );
    }

    // ---- eligibility isolation ----

    #[test]
    fn storage_evidence_is_not_eligible_for_lt_check() {
        assert_eq!(
            classify(
                Wec206Check::StaleLaunchTemplate,
                is_(50, Some(6), false),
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
                lt(2, Some(400), false),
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

    // ---- adverse cases ----

    #[test]
    fn missing_age_is_not_assessed() {
        assert_eq!(
            classify(
                Wec206Check::StaleLaunchTemplate,
                lt(2, None, false),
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
                is_(50, None, false),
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
                lt(-2, Some(200), false),
                rates()
            ),
            Wec206Classification::NotAssessed(Wec206NotAssessedReason::InvalidQuantity)
        );
        assert_eq!(
            classify(
                Wec206Check::UnderusedInstanceStorage,
                is_(-1, Some(6), false),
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
            classify(Wec206Check::StaleLaunchTemplate, lt(2, Some(200), false), r),
            Wec206Classification::Unpriced {
                reason: Wec206NotAssessedReason::MissingRate
            }
        );
        let r = Wec206Rates {
            stale_version_monthly_micros: Some(500),
            underused_storage_monthly_micros: None,
        };
        assert_eq!(
            classify(
                Wec206Check::UnderusedInstanceStorage,
                is_(50, Some(6), false),
                r
            ),
            Wec206Classification::Unpriced {
                reason: Wec206NotAssessedReason::MissingRate
            }
        );
    }

    #[test]
    fn negative_rate_is_unpriced_never_negative_savings() {
        let r = Wec206Rates {
            stale_version_monthly_micros: Some(-500),
            underused_storage_monthly_micros: Some(1200),
        };
        assert_eq!(
            classify(Wec206Check::StaleLaunchTemplate, lt(2, Some(200), false), r),
            Wec206Classification::Unpriced {
                reason: Wec206NotAssessedReason::InvalidQuantity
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
                lt(i128::MAX, Some(200), false),
                r
            ),
            Wec206Classification::Unpriced {
                reason: Wec206NotAssessedReason::InvalidQuantity
            }
        );
    }

    #[test]
    fn priced_amount_is_positive_and_otherwise_none() {
        let priced = classify(
            Wec206Check::StaleLaunchTemplate,
            lt(2, Some(200), false),
            rates(),
        );
        assert_eq!(priced_amount_decimal(priced).as_deref(), Some("0.000500"));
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
            lt(2, Some(200), false),
            Wec206Rates {
                stale_version_monthly_micros: None,
                ..rates()
            },
        );
        assert_eq!(priced_amount_decimal(unpriced), None);
        let not_assessed = classify(
            Wec206Check::StaleLaunchTemplate,
            lt(2, None, false),
            rates(),
        );
        assert_eq!(priced_amount_decimal(not_assessed), None);
        let not_eligible = classify(
            Wec206Check::StaleLaunchTemplate,
            is_(50, Some(6), false),
            rates(),
        );
        assert_eq!(priced_amount_decimal(not_eligible), None);
    }

    // ---- one subject yields one classification per check ----

    #[test]
    fn each_check_is_independent_and_single() {
        let evidence = lt(2, Some(200), false);
        let a = classify(Wec206Check::StaleLaunchTemplate, evidence, rates());
        let b = classify(Wec206Check::UnderusedInstanceStorage, evidence, rates());
        assert_eq!(
            a,
            Wec206Classification::Priced {
                monthly_micros: 500
            }
        );
        assert_eq!(b, Wec206Classification::NotEligible);
    }

    // ---- protection and retention block cleanup guidance ----

    #[test]
    fn protected_subjects_are_not_flagged() {
        let c = classify(
            Wec206Check::StaleLaunchTemplate,
            lt(2, Some(200), true),
            rates(),
        );
        assert_eq!(
            c,
            Wec206Classification::NotAssessed(Wec206NotAssessedReason::Protected)
        );
        let c = classify(
            Wec206Check::UnderusedInstanceStorage,
            is_(50, Some(6), true),
            rates(),
        );
        assert_eq!(
            c,
            Wec206Classification::NotAssessed(Wec206NotAssessedReason::Protected)
        );
    }
}
