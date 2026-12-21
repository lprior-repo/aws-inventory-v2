use super::existing::*;

pub const ABOVE_THRESHOLD: i128 = 2_000_000_000;
const DECIMAL_SCALE: i128 = 10_000_000_000;

pub struct NatInput {
    resources: [NetworkingResource<'static>; 1],
    components: [ComponentRateSpec<'static>; 4],
    bytes: BytesRateSpec<'static>,
}

impl NatInput {
    pub fn new() -> FixtureResult<Self> {
        Ok(Self {
            resources: [NetworkingResource {
                component: NetworkingComponent::NatGateway,
                hours: hours("1")?,
                shared_address: None,
            }],
            components: all_specs(),
            bytes: BytesRateSpec {
                sku: "NAT-SKU",
                service_code: "AmazonNAT",
                dimensions: &NAT_DIMS,
                dimension_code: "NAT-SKU.T1.Bytes",
                term_type: "OnDemand",
                term_attributes: &[],
                applicable_to: &[],
            },
        })
    }

    pub fn evidence<'a>(
        &'a self,
        resource: &'a ResourceKey,
        fixtures: &Fixtures,
        variable_bytes: Option<i128>,
    ) -> FixtureResult<NetworkingEvidence<'a>> {
        let scaled = match variable_bytes {
            Some(bytes) => Some(
                bytes
                    .checked_mul(DECIMAL_SCALE)
                    .ok_or("fixture byte quantity overflows decimal scale")?,
            ),
            None => None,
        };
        Ok(super::existing::evidence(
            resource,
            &self.resources,
            &self.components,
            Some(self.bytes),
            scaled,
            fixtures.instant(),
        ))
    }
}
