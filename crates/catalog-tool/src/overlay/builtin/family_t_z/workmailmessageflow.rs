use super::{Policy, reviewed};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "workmailmessageflow",
        Vec::new(),
        &[
            ("GetRawMessageContent", Policy::Content),
            ("PutRawMessageContent", Policy::Mutating),
        ],
    )
}
