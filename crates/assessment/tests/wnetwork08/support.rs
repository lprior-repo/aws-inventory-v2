use super::existing::*;

pub const ABOVE_THRESHOLD: i128 = 2_000_000_000;

/// Owns resolver input, but deliberately supplies no NAT byte-rate quote.
pub struct NatInput {
    resources: [NetworkingResource<'static>; 1],
    components: [ComponentRateSpec<'static>; 4],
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
            None,
            scaled,
            fixtures.instant(),
        ))
    }
}
