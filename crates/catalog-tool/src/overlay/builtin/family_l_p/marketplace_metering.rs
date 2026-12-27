use crate::classes::DenyReason;

define_overlay! { "marketplace-metering";
    deny(DenyReason::Mutating) => [BatchMeterUsage, RegisterUsage],
    defer("Metering submits billable consumption or resolves a supplied registration token; no metadata resource discovery exists.") => [
        MeterUsage, ResolveCustomer,
    ],
}
