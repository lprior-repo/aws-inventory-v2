use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "GetDeployments",
            "Required selectors DeviceName, DeviceFleetName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Deployments. Pinned purpose: Use to get the active deployments from a device.",
        ),
        (
            "GetDeviceRegistration",
            "Required selectors DeviceName, DeviceFleetName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members DeviceRegistration, CacheTTL. Pinned purpose: Use to check if a device is registered with SageMaker Edge Manager.",
        ),
    ],
    denied: &[(DenyReason::Mutating, &["SendHeartbeat"])],
};
