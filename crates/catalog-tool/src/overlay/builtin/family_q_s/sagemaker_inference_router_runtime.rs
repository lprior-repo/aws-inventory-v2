use super::{NameError, ServiceOverlay, construction};
use crate::classes::DenyReason;

const DECISIONS: &[(&str, construction::Decision)] = &[
    (
        "InvokeInferenceRouter",
        construction::Decision::Denied(DenyReason::Content),
    ),
    (
        "InvokeInferenceRouterAsync",
        construction::Decision::Denied(DenyReason::Content),
    ),
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    construction::reviewed("sagemaker-inference-router-runtime", &[], &[DECISIONS])
}
