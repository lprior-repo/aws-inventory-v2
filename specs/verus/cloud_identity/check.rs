#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "../../../crates/assessment/src/cloud/m01/decision.rs"]
mod cloud_decision;

#[cfg(inventory_verus)]
verus! {
    use cloud_decision::{CloudKeyError, CloudProvider};

    pub fn admission_accepts_the_typed_provider() -> Result<(), CloudKeyError>
        ensures result == Ok(())
    {
        let result = cloud_decision::admit_provider_pair(CloudProvider::Aws, CloudProvider::Aws);
        assert(result == Ok(()));
        result
    }

    pub fn admission_rejects_a_different_typed_provider() -> Result<(), CloudKeyError>
        ensures result == Err(CloudKeyError::UnknownProvider)
    {
        let result = cloud_decision::admit_provider_pair(CloudProvider::Aws, CloudProvider::Azure);
        assert(result == Err(CloudKeyError::UnknownProvider));
        result
    }

    pub fn missing_provider_is_rejected() -> Result<CloudProvider, CloudKeyError>
        ensures result == Err(CloudKeyError::MissingProvider)
    {
        let result = cloud_decision::decide_provider(None);
        assert(result == Err(CloudKeyError::MissingProvider));
        result
    }

    pub fn provider_names_are_exact()
        ensures result
    {
        let aws = cloud_decision::decide_provider(Some("aws"));
        let azure = cloud_decision::decide_provider(Some("azure"));
        let gcp = cloud_decision::decide_provider(Some("gcp"));
        let upper = cloud_decision::decide_provider(Some("AWS"));
        assert(aws == Ok(CloudProvider::Aws));
        assert(azure == Ok(CloudProvider::Azure));
        assert(gcp == Ok(CloudProvider::Gcp));
        assert(upper == Err(CloudKeyError::UnknownProvider));
        aws == Ok(CloudProvider::Aws)
            && azure == Ok(CloudProvider::Azure)
            && gcp == Ok(CloudProvider::Gcp)
            && upper == Err(CloudKeyError::UnknownProvider)
    }
}
