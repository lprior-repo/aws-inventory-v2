use super::existing::*;
use serde_json::json;

pub const DECIMAL_SCALE: i128 = 10_000_000_000;
pub const ABOVE_THRESHOLD: i128 = 2_000_000_000;

/// A real AWS offer with both NAT hourly and NAT variable-byte dimensions.
pub fn nat_index(fixtures: &Fixtures) -> FixtureResult<PriceIndex> {
    let dimensions = json!({
        "NAT-SKU.T1.SharedRate": {
            "rateCode": "NAT-SKU.T1.SharedRate",
            "description": "NAT gateway hour",
            "unit": "Hrs",
            "beginRange": "0",
            "endRange": "Inf",
            "appliesTo": [],
            "pricePerUnit": {"USD": "0.045"}
        },
        "NAT-SKU.T1.Bytes": {
            "rateCode": "NAT-SKU.T1.Bytes",
            "description": "NAT processed bytes",
            "unit": "Bytes",
            "beginRange": "0",
            "endRange": "Inf",
            "appliesTo": [],
            "pricePerUnit": {"USD": "0.009"}
        }
    });
    let offer = json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-03-01T00:00:00Z",
        "products": {
            "NAT-SKU": {
                "sku": "NAT-SKU",
                "attributes": {"regionCode": REGION, "servicecode": "AmazonNAT"}
            }
        },
        "terms": {"OnDemand": {
            "NAT-SKU": {
                "NAT-SKU.T1": {
                    "sku": "NAT-SKU",
                    "offerTermCode": "T1",
                    "effectiveDate": EFFECTIVE,
                    "termAttributes": {},
                    "priceDimensions": dimensions
                }
            }
        }}
    });
    Ok(ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION)?,
        &serde_json::to_vec(&offer)?,
    )?)
}

pub fn nat_bytes_spec() -> BytesRateSpec<'static> {
    BytesRateSpec {
        sku: "NAT-SKU",
        service_code: "AmazonNAT",
        dimensions: &NAT_DIMS,
        dimension_code: "NAT-SKU.T1.Bytes",
        term_type: "OnDemand",
        term_attributes: &[],
        applicable_to: &[],
    }
}

/// Owns complete resolver input so tests cannot accidentally join a relabeled output.
pub struct NatInput {
    resources: [NetworkingResource<'static>; 1],
    components: [ComponentRateSpec<'static>; 4],
    bytes_spec: BytesRateSpec<'static>,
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
            bytes_spec: nat_bytes_spec(),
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
            Some(self.bytes_spec),
            scaled,
            fixtures.instant(),
        ))
    }
}
