#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

pub mod endpoints_support;

use catalog_tool::endpoints::{
    DerivedEndpoint, Error, Fault, OverlayNeed, RuleSet, ServiceClass, VerificationFailure,
    build_report,
};
use endpoints_support::report::{fixture, write_service};
use endpoints_support::{TestResult, rules};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;

#[test]
fn fixed_url_with_regional_signing_is_regional() -> TestResult {
    assert_eq!(
        derive(
            json!("https://fixed.test"),
            signing(json!("{Region}"), None)
        )?,
        resolved("https://fixed.test", "trait-sign", "{region}")
    );
    Ok(())
}

#[test]
fn regional_url_with_fixed_signing_is_regional() -> TestResult {
    assert_eq!(
        derive(
            json!("https://svc.{Region}.test"),
            signing(json!("us-east-1"), None)
        )?,
        resolved("https://svc.{region}.test", "trait-sign", "us-east-1")
    );
    Ok(())
}

#[test]
fn modeled_signing_name_overrides_the_sigv4_trait() -> TestResult {
    assert_eq!(
        derive(
            json!("https://svc.{Region}.test"),
            signing(json!("us-east-1"), Some("modeled-sign"))
        )?,
        resolved("https://svc.{region}.test", "modeled-sign", "us-east-1")
    );
    Ok(())
}

#[test]
fn unsupported_endpoint_auth_scheme_is_not_downgraded_to_sigv4() -> TestResult {
    let endpoint = derive(
        json!("https://svc.{Region}.test"),
        json!({"authSchemes":[{"name":"sigv4a","signingName":"s3"}]}),
    )?;
    assert_eq!(
        endpoint,
        DerivedEndpoint::Unsupported {
            reason: "unsupported endpoint auth scheme".into(),
        }
    );
    Ok(())
}

#[test]
fn malformed_auth_scheme_collection_is_not_treated_as_sigv4() -> TestResult {
    assert_eq!(
        derive(
            json!("https://svc.{Region}.test"),
            json!({"authSchemes":"sigv4"}),
        )?,
        DerivedEndpoint::Unsupported {
            reason: "unsupported endpoint auth scheme".into(),
        }
    );
    Ok(())
}

#[test]
fn sigv4_path_options_are_verified_for_all_boolean_combinations() -> TestResult {
    for (disable_double, disable_normalize) in
        [(false, false), (true, false), (false, true), (true, true)]
    {
        let endpoint = verified_with_path_options(disable_double, disable_normalize)?;
        assert_eq!(
            endpoint.operation_path_options("ListThings"),
            Some((disable_double, disable_normalize))
        );
    }
    Ok(())
}

fn verified_with_path_options(
    disable_double: bool,
    disable_normalize: bool,
) -> Result<catalog_tool::endpoints::VerifiedEndpoint, Box<dyn std::error::Error>> {
    let properties = json!({"authSchemes":[{
        "name":"sigv4",
        "signingName":"things",
        "signingRegion":"{Region}",
        "disableDoubleEncoding":disable_double,
        "disableNormalizePath":disable_normalize
    }]});
    let document = rules(
        json!({"Region":{"type":"string"}}),
        json!([{
            "type":"endpoint",
            "conditions":[],
            "endpoint":{"url":"https://svc.{Region}.test","properties":properties}
        }]),
    );
    let parsed = RuleSet::parse(Path::new("options.json"), &document)?;
    let cases = ["us-east-1", "us-west-2"].map(|region| {
        json!({
            "params":{"Region":region},
            "expect":{"endpoint":{
                "url":format!("https://svc.{region}.test"),
                "properties":{"authSchemes":[{
                    "name":"sigv4",
                    "signingName":"things",
                    "signingRegion":region,
                    "disableDoubleEncoding":disable_double,
                    "disableNormalizePath":disable_normalize
                }]}
            }}
        })
    });
    let resolved_cases: Vec<catalog_tool::endpoints::Case> = serde_json::from_value(json!(cases))?;
    parsed
        .run_cases(&resolved_cases)?
        .verified_endpoint(Some("things"))
        .map_err(|error| format!("endpoint verification failed: {error:?}").into())
}

#[test]
fn inconsistent_sigv4_path_options_make_endpoint_unsupported() -> TestResult {
    let endpoint = |conditions: Value, disabled: bool| {
        json!({
            "type":"endpoint",
            "conditions":conditions,
            "endpoint":{"url":"https://svc.{Region}.test","properties":{
                "authSchemes":[{"name":"sigv4","signingName":"things","signingRegion":"{Region}",
                    "disableDoubleEncoding":disabled}]
            }}
        })
    };
    let document = rules(
        json!({"Region":{"type":"string"}}),
        json!([
            endpoint(
                json!([{"fn":"stringEquals","argv":[{"ref":"Region"},"us-east-1"]}]),
                true
            ),
            endpoint(json!([]), false)
        ]),
    );
    let parsed = RuleSet::parse(Path::new("inconsistent-options.json"), &document)?;
    let cases = [("us-east-1", true), ("us-west-2", false)].map(|(region, disable_double)| {
        json!({
            "params":{"Region":region},
            "expect":{"endpoint":{
                "url":format!("https://svc.{region}.test"),
                "properties":{"authSchemes":[{
                    "name":"sigv4",
                    "signingName":"things",
                    "signingRegion":region,
                    "disableDoubleEncoding":disable_double
                }]}
            }}
        })
    });
    let resolved_cases: Vec<catalog_tool::endpoints::Case> = serde_json::from_value(json!(cases))?;
    let run = parsed.run_cases(&resolved_cases)?;
    assert_eq!(run.in_scope(), 2);
    assert_eq!(run.failed(), 0);
    assert!(matches!(
        run.verified_endpoint(Some("things")),
        Err(VerificationFailure::UnresolvedCandidate)
    ));
    Ok(())
}

#[test]
fn malformed_sigv4_path_option_makes_endpoint_unsupported() -> TestResult {
    let document = rules(
        json!({"Region":{"type":"string"}}),
        json!([{
            "type":"endpoint",
            "conditions":[],
            "endpoint":{"url":"https://svc.{Region}.test","properties":{
                "authSchemes":[{
                    "name":"sigv4",
                    "signingName":"things",
                    "signingRegion":"{Region}",
                    "disableDoubleEncoding":"yes"
                }]
            }}
        }]),
    );
    let parsed = RuleSet::parse(Path::new("malformed-options.json"), &document)?;
    let cases = ["us-east-1", "us-west-2"].map(|region| {
        json!({
            "params":{"Region":region},
            "expect":{"endpoint":{
                "url":format!("https://svc.{region}.test"),
                "properties":{"authSchemes":[{
                    "name":"sigv4",
                    "signingName":"things",
                    "signingRegion":region,
                    "disableDoubleEncoding":"yes"
                }]}
            }}
        })
    });
    let resolved_cases: Vec<catalog_tool::endpoints::Case> = serde_json::from_value(json!(cases))?;
    let run = parsed.run_cases(&resolved_cases)?;
    assert_eq!(run.in_scope(), 2);
    assert_eq!(run.failed(), 0);
    assert!(matches!(
        run.verified_endpoint(Some("things")),
        Err(VerificationFailure::UnresolvedCandidate)
    ));
    Ok(())
}

#[test]
fn absent_signing_region_remains_regional() -> TestResult {
    assert_eq!(
        derive(
            json!("https://svc.{Region}.test"),
            json!({"authSchemes":[{"name":"sigv4","signingName":"modeled"}]}),
        )?,
        resolved("https://svc.{region}.test", "modeled", "{region}")
    );
    Ok(())
}

#[test]
fn absent_auth_schemes_fall_back_to_trait_name_and_each_probe_region() -> TestResult {
    assert_eq!(
        derive(json!("https://svc.{Region}.test"), json!({}))?,
        resolved("https://svc.{region}.test", "trait-sign", "{region}")
    );
    Ok(())
}

fn derive(url: Value, properties: Value) -> Result<DerivedEndpoint, Box<dyn std::error::Error>> {
    let document = rules(
        json!({"Region":{"type":"string"}}),
        json!([
            {"type":"endpoint","conditions":[],"endpoint":{"url":url,"properties":properties}}
        ]),
    );
    Ok(RuleSet::parse(Path::new("derive.json"), &document)?.derive(Some("trait-sign"))?)
}

fn signing(region: Value, name: Option<&str>) -> Value {
    let scheme = match name {
        Some(present_name) => {
            json!({"name":"sigv4","signingRegion":region,"signingName":present_name})
        }
        None => json!({"name":"sigv4","signingRegion":region}),
    };
    json!({"authSchemes":[scheme]})
}

fn resolved(url: &str, name: &str, region: &str) -> DerivedEndpoint {
    DerivedEndpoint::Resolved {
        class: ServiceClass::Regional,
        url_template: url.into(),
        signing_name: name.into(),
        signing_region: region.into(),
    }
}

#[test]
fn modeled_error_text_is_not_typed_missing_parameter() -> TestResult {
    let overlay = error_rules("Bucket is required");
    let parsed = RuleSet::parse(Path::new("overlay.json"), &overlay)?;
    assert_eq!(
        parsed.derive(Some("svc"))?,
        DerivedEndpoint::Unsupported {
            reason: "Bucket is required".into()
        }
    );
    let misleading = error_rules("Not a Bucket problem");
    let parsed_parsed = RuleSet::parse(Path::new("unsupported.json"), &misleading)?;
    assert_eq!(
        parsed_parsed.derive(Some("svc"))?,
        DerivedEndpoint::Unsupported {
            reason: "Not a Bucket problem".into()
        }
    );
    Ok(())
}

#[test]
fn evaluator_missing_parameter_remains_a_typed_overlay_requirement() -> TestResult {
    let missing = rules(
        json!({"Bucket":{"type":"string","required":true}}),
        json!([endpoints_support::endpoint(
            json!({"ref":"Bucket"}),
            json!([])
        )]),
    );
    let parsed = RuleSet::parse(Path::new("missing.json"), &missing)?;
    assert!(matches!(
        parsed.evaluate(&BTreeMap::new()),
        Err(Error::Model { kind: Fault::MissingParameter(name), .. }) if name == "Bucket"
    ));
    assert_eq!(
        parsed.derive(Some("svc"))?,
        DerivedEndpoint::NeedsOverlay {
            need: OverlayNeed::Parameter("Bucket".into())
        }
    );
    Ok(())
}

fn error_rules(message: &str) -> Value {
    rules(
        json!({"Bucket":{"type":"string"}}),
        json!([{"type":"error","conditions":[],"error":message}]),
    )
}

#[test]
fn four_service_report_pins_non_resolved_rows_and_totals() -> TestResult {
    let dir = fixture()?;
    write_service(
        dir.path(),
        "overlay",
        error_rules("Bucket is required"),
        json!([]),
    )?;
    write_service(
        dir.path(),
        "unsupported",
        error_rules("unrelated modeled failure"),
        json!([]),
    )?;
    assert_eq!(
        build_report(dir.path())?,
        concat!(
            "cases 11\nin_scope 4\npassed 3\nfailed 1\nskipped 7\n",
            "skipped other_partition 1\nskipped fips 1\nskipped dual_stack 1\n",
            "skipped custom_endpoint 1\nskipped other_parameters 1\nskipped operation_inputs 1\n",
            "skipped request_time_function 1\nservices 4\nglobal 1\nregional 1\n",
            "needs_overlay 0\nunsupported 2\n",
            "services_with_exceptions 0\nexceptions 0\n",
            "service global global https://global.example global-sign us-east-1\n",
            "service overlay unsupported - - - \"Bucket is required\"\n",
            "service regional regional https://regional.{region}.example regional-sign {region}\n",
            "unsupported_case regional 8 parseURL\n",
            "case_failure regional 1 \"actual outcome differs from expected outcome\"\n",
            "service unsupported unsupported - - - \"unrelated modeled failure\"\n"
        )
    );
    Ok(())
}
