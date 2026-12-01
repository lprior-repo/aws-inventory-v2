use super::{NameError, ServiceOverlay, construction};
use crate::classes::DenyReason;

const DECISIONS: &[(&str, construction::Decision)] = &[
    (
        "InvokeGlobalInferenceGateway",
        construction::Decision::Denied(DenyReason::Content),
    ),
    (
        "InvokeGlobalInferenceGatewayWithResponseStream",
        construction::Decision::Denied(DenyReason::Content),
    ),
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    construction::reviewed("sagemaker-gateway-runtime", &[], &[DECISIONS])
}
