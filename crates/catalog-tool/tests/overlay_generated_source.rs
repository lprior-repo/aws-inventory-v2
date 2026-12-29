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

use catalog_tool::overlay::{self, Origin, OverlayClass, ServiceOverlay};
use std::error::Error;

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;
const HEADER: &str = "format = 1\nreviewed = \"2026-11-15\"\nreviewer = \"generated\"\n";

fn generated(service: &str, entries: &str) -> Result<ServiceOverlay> {
    Ok(ServiceOverlay::parse(
        service,
        &format!("{HEADER}{entries}"),
        Origin::Generated,
    )?)
}

#[test]
fn given_no_generated_policies_when_merged_then_all_embedded_policies_are_unchanged() -> Result {
    assert_eq!(overlay::with_generated(Vec::new())?, overlay::embedded()?);
    Ok(())
}

#[test]
fn given_conflicting_generated_entries_when_merged_then_embedded_entries_win() -> Result {
    let original = overlay::embedded()?;
    let merged = overlay::with_generated(vec![generated(
        "ec2",
        "[operation.DescribeVpcs]\nclass = \"defer\"\ndefer_reason = \"generated conflict\"\n[operation.DescribeOverlayOnly]\nclass = \"defer\"\ndefer_reason = \"generated only\"\n",
    )?])?;
    let hand = service(&original, "ec2")?;
    let actual = service(&merged, "ec2")?;
    then_hand_preserved(actual, hand);
    let name = overlay::OperationName::new("DescribeOverlayOnly")?;
    assert_eq!(actual.origin_of(&name), Origin::Generated);
    assert_eq!(
        actual.operations().get(&name).and_then(|entry| entry.class),
        Some(OverlayClass::Defer)
    );
    assert_eq!(actual.reviewer(), hand.reviewer());
    assert_eq!(actual.reviewed(), hand.reviewed());
    Ok(())
}

fn service<'a>(policies: &'a [ServiceOverlay], name: &str) -> Result<&'a ServiceOverlay> {
    policies
        .iter()
        .find(|service| service.service() == name)
        .ok_or_else(|| "missing service".into())
}

fn then_hand_preserved(actual: &ServiceOverlay, hand: &ServiceOverlay) {
    for (name, policy) in hand.operations() {
        assert_eq!(actual.operations().get(name), Some(policy));
        assert_eq!(actual.origin_of(name), Origin::Hand);
    }
}

#[test]
fn given_wrong_reviewer_when_parsed_then_origin_impersonation_is_rejected() {
    assert!(ServiceOverlay::parse("sample", HEADER, Origin::Hand).is_err());
    let hand = HEADER.replace("\"generated\"", "\"human\"");
    assert!(ServiceOverlay::parse("sample", &hand, Origin::Generated).is_err());
    assert!(ServiceOverlay::parse("sample", &hand, Origin::Hand).is_ok());
}
