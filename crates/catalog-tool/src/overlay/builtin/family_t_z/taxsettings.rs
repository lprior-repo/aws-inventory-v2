use super::{Policy, reviewed};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "taxsettings",
        Vec::new(),
        &[
            (
                "BatchDeleteTaxRegistration BatchPutTaxRegistration DeleteSupplementalTaxRegistration DeleteTaxRegistration PutSupplementalTaxRegistration PutTaxExemption PutTaxInheritance PutTaxRegistration",
                Policy::Mutating,
            ),
            (
                "BatchGetTaxExemptions GetTaxRegistration GetTaxRegistrationDocument ListSupplementalTaxRegistrations ListTaxExemptions ListTaxRegistrations",
                Policy::Content,
            ),
            ("GetTaxExemptionTypes", Policy::ReferenceData),
            (
                "GetTaxInheritance",
                Policy::Custom(
                    "Tax account configuration has no independently identifiable inventory resource; tax registration documents and financial records are excluded.",
                ),
            ),
        ],
    )
}
