#![no_main]
#![forbid(unsafe_code)]

use inventory_assessment::finance::b27::{CurManifest, ReadBounds, ReadPlanError, plan_cur2_read};
use inventory_assessment::finance::cur_line::BillingPeriod;
use libfuzzer_sys::fuzz_target;

const MAX_MANIFEST_BYTES: usize = 2_097_152;

fn exercise(bytes: &[u8]) {
    let Ok(manifest) = CurManifest::parse(bytes) else {
        return;
    };
    let Ok(period) = BillingPeriod::parse(manifest.billing_period()) else {
        return;
    };
    let result = plan_cur2_read(&manifest, &period, &ReadBounds::standard());
    if let Ok(plan) = result {
        assert_eq!(plan.billing_period(), period.as_str());
        assert!(plan.missing_shards() <= manifest.expected_shards());
        assert!(plan.selected_partitions().count() <= manifest.expected_shards());
    } else if let Err(error) = result {
        assert!(matches!(
            error,
            ReadPlanError::AllocationFailure
                | ReadPlanError::TooManyShards
                | ReadPlanError::SizeLimit
                | ReadPlanError::InvalidPartitions
        ));
    }
}

fuzz_target!(|bytes: &[u8]| {
    if bytes.len() <= MAX_MANIFEST_BYTES {
        exercise(bytes);
    }
});
