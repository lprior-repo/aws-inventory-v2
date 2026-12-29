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

use inventory_core::inventory::Region;

#[test]
fn region_cursors_follow_bytewise_text_order() -> Result<(), Box<dyn std::error::Error>> {
    let mut regions = [
        Region::parse("us-east-1")?,
        Region::Global,
        Region::parse("eu-west-1")?,
    ];
    regions.sort();
    let names: Vec<_> = regions.iter().map(Region::as_str).collect();
    assert_eq!(names, ["eu-west-1", "global", "us-east-1"]);
    Ok(())
}
