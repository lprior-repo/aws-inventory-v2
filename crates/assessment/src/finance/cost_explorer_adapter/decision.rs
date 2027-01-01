#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_CE_PERIODS: usize = 12;
#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_CE_GROUPS_PER_PERIOD: usize = 4096;
#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_CE_DIMENSIONS: usize = 5;
#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_CE_METRICS_PER_GROUP: usize = 16;
#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_CE_AMOUNT_BYTES: usize = 128;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(status: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoverageStatus {
    #[cfg_attr(flux, flux::variant(CoverageStatus[0]))]
    ResponseComplete,
    #[cfg_attr(flux, flux::variant(CoverageStatus[1]))]
    Partial,
    #[cfg_attr(flux, flux::variant(CoverageStatus[2]))]
    ObservedEmpty,
}
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result == CoverageStatus::Partial) == has_next_page,
    (result == CoverageStatus::ObservedEmpty) == (!has_next_page && points_empty),
    (result == CoverageStatus::ResponseComplete) == (!has_next_page && !points_empty),
))]
#[cfg_attr(flux, flux::sig(fn(has_next_page: bool, points_empty: bool) -> CoverageStatus[if has_next_page { 1 } else if points_empty { 2 } else { 0 }]))]
pub(crate) const fn coverage_status(has_next_page: bool, points_empty: bool) -> CoverageStatus {
    if has_next_page {
        CoverageStatus::Partial
    } else if points_empty {
        CoverageStatus::ObservedEmpty
    } else {
        CoverageStatus::ResponseComplete
    }
}
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (count <= MAX_CE_PERIODS),))]
#[cfg_attr(flux, flux::sig(fn(count: usize) -> bool[count <= 12]))]
#[must_use]
pub const fn period_count_within_limit(count: usize) -> bool {
    count <= MAX_CE_PERIODS
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (count <= MAX_CE_GROUPS_PER_PERIOD),))]
#[cfg_attr(flux, flux::sig(fn(count: usize) -> bool[count <= 4096]))]
#[must_use]
pub const fn group_count_within_limit(count: usize) -> bool {
    count <= MAX_CE_GROUPS_PER_PERIOD
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (count <= MAX_CE_DIMENSIONS),))]
#[cfg_attr(flux, flux::sig(fn(count: usize) -> bool[count <= 5]))]
#[must_use]
pub const fn dimension_count_within_limit(count: usize) -> bool {
    count <= MAX_CE_DIMENSIONS
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (count <= MAX_CE_METRICS_PER_GROUP),))]
#[cfg_attr(flux, flux::sig(fn(count: usize) -> bool[count <= 16]))]
#[must_use]
pub const fn metric_count_within_limit(count: usize) -> bool {
    count <= MAX_CE_METRICS_PER_GROUP
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (bytes <= MAX_CE_AMOUNT_BYTES),))]
#[cfg_attr(flux, flux::sig(fn(bytes: usize) -> bool[bytes <= 128]))]
#[must_use]
pub const fn amount_bytes_within_limit(bytes: usize) -> bool {
    bytes <= MAX_CE_AMOUNT_BYTES
}

#[cfg(test)]
mod tests {
    use super::super::{
        CeDimension, CeError, CeGroup, CeMetric, CeMetricAmount, CeRawPeriod, CeResponse,
        CeResultByTime, PeriodField, parse_metric, parse_period, validate_group, validate_response,
    };
    use super::*;
    use crate::prices::p01::PriceError;

    const SINGLE_GROUP_METRICS: [CeMetricAmount<'static>; 1] = [CeMetricAmount {
        name: "AmortizedCost",
        amount: Some("1.25"),
        unit: Some("USD"),
    }];

    fn group(keys: &'static [&'static str]) -> CeGroup<'static> {
        CeGroup {
            keys,
            metrics: &SINGLE_GROUP_METRICS,
        }
    }

    const EC2_GROUPS: [CeGroup<'static>; 1] = [CeGroup {
        keys: &["EC2"],
        metrics: &SINGLE_GROUP_METRICS,
    }];

    fn result_by_time(
        period_start: &'static str,
        period_end: &'static str,
        groups: &'static [CeGroup<'static>],
    ) -> CeResultByTime<'static> {
        CeResultByTime {
            period: CeRawPeriod {
                start: Some(period_start),
                end: Some(period_end),
            },
            groups,
            estimated: false,
        }
    }

    #[test]
    fn aib08_coverage_status_maps_page_and_empty_observations() {
        assert_eq!(coverage_status(true, true), CoverageStatus::Partial);
        assert_eq!(coverage_status(true, false), CoverageStatus::Partial);
        assert_eq!(coverage_status(false, true), CoverageStatus::ObservedEmpty);
        assert_eq!(
            coverage_status(false, false),
            CoverageStatus::ResponseComplete
        );
    }

    #[test]
    fn aib08_limit_boundaries_are_exact() {
        assert!(period_count_within_limit(MAX_CE_PERIODS));
        assert!(!period_count_within_limit(MAX_CE_PERIODS + 1));
        assert!(group_count_within_limit(MAX_CE_GROUPS_PER_PERIOD));
        assert!(!group_count_within_limit(MAX_CE_GROUPS_PER_PERIOD + 1));
        assert!(dimension_count_within_limit(MAX_CE_DIMENSIONS));
        assert!(!dimension_count_within_limit(MAX_CE_DIMENSIONS + 1));
        assert!(metric_count_within_limit(MAX_CE_METRICS_PER_GROUP));
        assert!(!metric_count_within_limit(MAX_CE_METRICS_PER_GROUP + 1));
        assert!(amount_bytes_within_limit(MAX_CE_AMOUNT_BYTES));
        assert!(!amount_bytes_within_limit(MAX_CE_AMOUNT_BYTES + 1));
    }

    #[test]
    fn aib08_validate_response_accepts_valid_and_rejects_period_flood() {
        let dimensions = [
            CeDimension::parse("SERVICE").expect("SERVICE is a bounded Cost Explorer dimension")
        ];
        let ec2_groups: &'static [CeGroup<'static>; 1] = &EC2_GROUPS;
        let period = result_by_time("2026-01-01", "2026-02-01", ec2_groups);
        let response = CeResponse {
            source_id: "src",
            results_by_time: &[period],
            next_page_token: None,
        };
        assert!(validate_response(&response, &dimensions).is_ok());

        let flood: Vec<CeResultByTime> = (0..MAX_CE_PERIODS + 1)
            .map(|_| result_by_time("2026-01-01", "2026-02-01", ec2_groups))
            .collect();
        let flood_response = CeResponse {
            source_id: "src",
            results_by_time: &flood,
            next_page_token: None,
        };
        assert!(matches!(
            validate_response(&flood_response, &dimensions),
            Err(CeError::TooManyPeriods { .. })
        ));
    }

    #[test]
    fn aib08_parse_period_rejects_reversed_and_missing_fields() {
        let reversed = CeRawPeriod {
            start: Some("2026-02-01"),
            end: Some("2026-01-01"),
        };
        assert!(matches!(
            parse_period("src", 0, reversed),
            Err(CeError::InvalidPeriod {
                field: PeriodField::Order,
                ..
            })
        ));
        let missing_end = CeRawPeriod {
            start: Some("2026-01-01"),
            end: None,
        };
        assert!(matches!(
            parse_period("src", 0, missing_end),
            Err(CeError::InvalidPeriod {
                field: PeriodField::End,
                ..
            })
        ));
        let valid = CeRawPeriod {
            start: Some("2026-01-01"),
            end: Some("2026-02-01"),
        };
        assert!(parse_period("src", 0, valid).is_ok());
    }

    #[test]
    fn aib08_validate_group_rejects_key_count_mismatch() {
        let two_keys = CeGroup {
            keys: &["EC2", "us-east-1"],
            metrics: &[],
        };
        assert!(validate_group("src", 0, 0, &two_keys, 1).is_err());
        let one_key = CeGroup {
            keys: &["EC2"],
            metrics: &[],
        };
        assert!(validate_group("src", 0, 0, &one_key, 1).is_ok());
    }

    #[test]
    fn aib08_parse_metric_enforces_count_and_missing_selection() {
        let many_metrics: Vec<CeMetricAmount> = (0..MAX_CE_METRICS_PER_GROUP + 1)
            .map(|index| CeMetricAmount {
                name: if index == 0 {
                    "AmortizedCost"
                } else {
                    "BlendedCost"
                },
                amount: Some("1.25"),
                unit: Some("USD"),
            })
            .collect();
        let metric_group = CeGroup {
            keys: &["EC2"],
            metrics: &many_metrics,
        };
        assert!(matches!(
            parse_metric("src", 0, 0, &metric_group, CeMetric::AmortizedCost),
            Err(CeError::TooManyMetrics { .. })
        ));

        let missing = CeGroup {
            keys: &["EC2"],
            metrics: &[CeMetricAmount {
                name: "BlendedCost",
                amount: Some("1.25"),
                unit: Some("USD"),
            }],
        };
        assert!(matches!(
            parse_metric("src", 0, 0, &missing, CeMetric::AmortizedCost),
            Err(CeError::MissingMetric { .. })
        ));

        let single = group(&["EC2"]);
        assert!(parse_metric("src", 0, 0, &single, CeMetric::AmortizedCost).is_ok());
    }

    #[test]
    fn aib08_parse_metric_rejects_duplicate_metrics_and_missing_unit() {
        let duplicated = CeGroup {
            keys: &["EC2"],
            metrics: &[
                CeMetricAmount {
                    name: "AmortizedCost",
                    amount: Some("1.25"),
                    unit: Some("USD"),
                },
                CeMetricAmount {
                    name: "AmortizedCost",
                    amount: Some("2.50"),
                    unit: Some("USD"),
                },
            ],
        };
        assert!(matches!(
            parse_metric("src", 0, 0, &duplicated, CeMetric::AmortizedCost),
            Err(CeError::DuplicateAnyMetric { .. })
        ));

        let no_unit = CeGroup {
            keys: &["EC2"],
            metrics: &[CeMetricAmount {
                name: "AmortizedCost",
                amount: Some("1.25"),
                unit: None,
            }],
        };
        assert!(matches!(
            parse_metric("src", 0, 0, &no_unit, CeMetric::AmortizedCost),
            Err(CeError::MissingUnit { .. })
        ));
    }

    #[test]
    fn aib08_parse_metric_rejects_malformed_decimal_text() {
        let malformed = CeGroup {
            keys: &["EC2"],
            metrics: &[CeMetricAmount {
                name: "AmortizedCost",
                amount: Some("abc"),
                unit: Some("USD"),
            }],
        };
        assert!(matches!(
            parse_metric("src", 0, 0, &malformed, CeMetric::AmortizedCost),
            Err(CeError::InvalidAmount {
                error: PriceError::InvalidDecimal,
                ..
            })
        ));

        let bad_exponent = CeGroup {
            keys: &["EC2"],
            metrics: &[CeMetricAmount {
                name: "AmortizedCost",
                amount: Some("1.5e"),
                unit: Some("USD"),
            }],
        };
        assert!(matches!(
            parse_metric("src", 0, 0, &bad_exponent, CeMetric::AmortizedCost),
            Err(CeError::InvalidAmount {
                error: PriceError::InvalidDecimal,
                ..
            })
        ));
    }

    #[test]
    fn aib08_parse_metric_converts_trailing_zero_decimals_exactly() {
        let exact = CeGroup {
            keys: &["EC2"],
            metrics: &[CeMetricAmount {
                name: "AmortizedCost",
                amount: Some("1.2300"),
                unit: Some("USD"),
            }],
        };
        let money = parse_metric("src", 0, 0, &exact, CeMetric::AmortizedCost)
            .expect("1.2300 USD is a bounded exact decimal");
        assert_eq!(money.scaled_units(), 12_300_000_000_i128);

        let scaled = CeGroup {
            keys: &["EC2"],
            metrics: &[CeMetricAmount {
                name: "AmortizedCost",
                amount: Some("1.2300e0"),
                unit: Some("USD"),
            }],
        };
        let exponent_money = parse_metric("src", 0, 0, &scaled, CeMetric::AmortizedCost)
            .expect("1.2300e0 USD equals 1.2300 USD");
        assert_eq!(exponent_money.scaled_units(), 12_300_000_000_i128);
    }

    #[test]
    fn aib08_parse_metric_rejects_oversized_amount_text() {
        let long_amount = "9".repeat(MAX_CE_AMOUNT_BYTES + 1);
        let oversized = CeGroup {
            keys: &["EC2"],
            metrics: &[CeMetricAmount {
                name: "AmortizedCost",
                amount: Some(long_amount.as_str()),
                unit: Some("USD"),
            }],
        };
        assert!(matches!(
            parse_metric("src", 0, 0, &oversized, CeMetric::AmortizedCost),
            Err(CeError::InvalidAmount { .. })
        ));
    }
}
