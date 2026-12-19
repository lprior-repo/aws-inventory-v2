#![no_main]
#![forbid(unsafe_code)]

use inventory_assessment::finance::cost_explorer_adapter::{
    CeDimension, CeError, CeGroup, CeMetric, CeMetricAmount, CeRawPeriod, CeResponse,
    CeResultByTime, adapt_ce_response,
};
use inventory_assessment::prices::p01::parse_decimal;
use libfuzzer_sys::fuzz_target;

fn check(input: &str) {
    let Ok(dimension) = CeDimension::parse("SERVICE") else {
        return;
    };
    let dimensions = [dimension];
    let keys = [input];
    let metrics = [CeMetricAmount {
        name: "UnblendedCost",
        amount: Some(input),
        unit: Some("USD"),
    }];
    let groups = [CeGroup { keys: &keys, metrics: &metrics }];
    let periods = [CeResultByTime {
        period: CeRawPeriod { start: Some("2026-01-01"), end: Some("2026-02-01") },
        groups: &groups,
        estimated: false,
    }];
    let response = CeResponse {
        source_id: "fuzz-source",
        results_by_time: &periods,
        next_page_token: None,
    };
    let result = adapt_ce_response(&response, &dimensions, CeMetric::UnblendedCost);
    match result {
        Ok(observation) => {
            let Some(point) = observation.points().first() else {
                panic!("adapter accepted a response without its grouped point");
            };
            assert_eq!(observation.points().len(), 1);
            assert_eq!(point.key().values(), &[input]);
            let expected = parse_decimal(input);
            match expected {
                Ok(amount) => assert_eq!(point.amount().scaled_units(), amount.scaled_units()),
                Err(error) => panic!("adapter accepted amount rejected by shared parser: {error}"),
            }
        }
        Err(CeError::InvalidAmount { .. }) => {
            assert!(parse_decimal(input).is_err());
        }
        Err(CeError::InvalidGroup { .. }) => {
            assert!(input.len() > inventory_assessment::finance::cost_explorer_adapter::MAX_CE_GROUP_VALUE_BYTES
                || input.chars().any(char::is_control));
        }
        Err(error) => panic!("unexpected fuzz error: {error}"),
    }
}

fuzz_target!(|input: &str| check(input));
