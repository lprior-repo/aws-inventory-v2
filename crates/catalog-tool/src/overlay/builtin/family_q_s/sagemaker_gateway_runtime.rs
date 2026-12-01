use super::{NameError, ServiceOverlay, construction};
use crate::classes::DenyReason;

const DECISIONS: construction::Decisions = construction::Decisions {
    deferred: &[],
    denied: &[(
        DenyReason::Content,
        &[
            "InvokeGlobalInferenceGateway",
            "InvokeGlobalInferenceGatewayWithResponseStream",
        ],
    )],
};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    construction::reviewed("sagemaker-gateway-runtime", &[], &[DECISIONS])
}
