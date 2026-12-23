#![no_main]

//! The manifest parser never panics, and every plan it accepts holds unique
//! Parquet parts inside the requested partition and a bounded row count.

use aws_inventory::cost_command::manifest::{plan_manifest, select_manifest};
use libfuzzer_sys::fuzz_target;
use std::collections::BTreeSet;

fuzz_target!(|data: &[u8]| {
    let period = "2026-01";
    if let Ok(plan) = plan_manifest(data, period) {
        let unique: BTreeSet<&String> = plan.parts.iter().collect();
        assert_eq!(unique.len(), plan.parts.len());
        assert!(plan.parts.len() <= 4096);
        assert!(plan.row_count <= 100_000);
        for part in &plan.parts {
            let rest = part
                .strip_prefix("data/BILLING_PERIOD=2026-01/")
                .expect("part inside the partition");
            assert!(part.ends_with(".parquet"));
            assert!(
                rest.split('/')
                    .all(|c| !c.is_empty() && c != "." && c != "..")
            );
            assert!(!part.chars().any(char::is_control));
        }
    }
    // Names derived from the input: never panics, picks at most one.
    let names: Vec<String> = String::from_utf8_lossy(data)
        .split('\n')
        .map(str::to_owned)
        .collect();
    if let Ok(name) = select_manifest(&names, period) {
        assert!(name.ends_with("Manifest.json"));
        assert_eq!(
            names
                .iter()
                .filter(|n| n.ends_with("Manifest.json"))
                .count(),
            1
        );
    }
});
