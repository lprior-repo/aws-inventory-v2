use super::{NameError, ServiceOverlay, construction};
use crate::classes::DenyReason;

const DECISIONS: construction::Decisions = construction::Decisions {
    deferred: &[],
    denied: &[(
        DenyReason::Content,
        &["InvokeInferenceRouter", "InvokeInferenceRouterAsync"],
    )],
};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    construction::reviewed("sagemaker-inference-router-runtime", &[], &[DECISIONS])
}
