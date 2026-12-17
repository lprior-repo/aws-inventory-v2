use crate::iac::cdk_declarations::AssemblyCoverage;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(coverage: AssemblyCoverage[@failed]) -> bool[!failed]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (coverage is Complete),
    (coverage is Partial) == !result,
))]
pub(super) fn can_publish(coverage: AssemblyCoverage) -> bool {
    match coverage {
        AssemblyCoverage::Complete => true,
        AssemblyCoverage::Partial => false,
    }
}

#[cfg(kani)]
mod verification {
    use super::can_publish;
    use crate::iac::cdk_declarations::AssemblyCoverage;

    #[kani::proof]
    fn coverage_controls_publication() {
        let failed = kani::any::<bool>();
        let coverage = if failed {
            AssemblyCoverage::Partial
        } else {
            AssemblyCoverage::Complete
        };
        let publish = can_publish(coverage);
        assert_eq!(publish, !failed);
        kani::cover!(publish);
        kani::cover!(!publish);
    }
}
