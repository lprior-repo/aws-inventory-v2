pub use inventory_assessment::ops::networking_cost::{
    AddressOwnership, NetworkingCostError, NetworkingEvidence, resolve_networking_price,
};
pub use inventory_assessment::prices::p01::{Currency, DecimalScaled, Money};
pub use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
pub use inventory_assessment::prices::p06::{
    BytesRateSpec, ComponentCharge, ComponentRateSpec, NetworkingComponent, NetworkingResource,
    VariableTraffic,
};
pub use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
pub use inventory_fleet_core::Partition;
use serde_json::{Map, json};

pub type FixtureResult<T> = Result<T, Box<dyn std::error::Error>>;

pub const REGION: &str = "us-east-1";
pub const AT: &str = "2025-06-01T00:00:00Z";
pub const EFFECTIVE: &str = "2025-01-01T00:00:00Z";
pub const HOUR_SCALE: i128 = 10_000_000_000;

/// Fallible replacement for `assert!`: a failed check becomes a typed error
/// propagated through `?`, so no panicking call ever runs inside a
/// `Result`-returning test.
pub fn ensure(condition: bool, message: &'static str) -> FixtureResult<()> {
    if condition {
        Ok(())
    } else {
        Err(message.into())
    }
}

/// Fallible replacement for `assert_eq!` on values that are `Debug`.
pub fn ensure_eq<T: std::fmt::Debug + PartialEq>(
    left: T,
    right: T,
    message: &'static str,
) -> FixtureResult<()> {
    ensure(left == right, message)
}

/// Context that every fallible fixture helper threads through so a fixture
/// failure surfaces as a meaningful error return instead of a panic.
pub struct Fixtures {
    partition: Partition,
    region: Region,
    instant: PriceInstant,
}

impl Fixtures {
    pub fn new() -> FixtureResult<Fixtures> {
        Self::for_scope(Partition::Aws, REGION)
    }

    pub fn for_scope(partition: Partition, region: &str) -> FixtureResult<Fixtures> {
        Ok(Fixtures {
            partition,
            region: Region::parse(region)?,
            instant: PriceInstant::parse(AT)?,
        })
    }

    fn region(&self) -> Region {
        self.region.clone()
    }

    pub fn instant(&self) -> PriceInstant {
        self.instant
    }

    pub fn resource(&self, kind: &str) -> FixtureResult<ResourceKey> {
        Ok(ResourceKey {
            account: AccountId::parse("123456789012")?,
            region: self.region(),
            kind: Kind::parse(kind)?,
            id: ResourceId::parse("net-prod")?,
        })
    }

    pub fn index(&self) -> FixtureResult<PriceIndex> {
        Ok(ingest_offer_file(
            self.partition,
            self.region(),
            &offer_bytes(self.region.as_str())?,
        )?)
    }
}

fn offer_bytes(region: &str) -> FixtureResult<Vec<u8>> {
    let mut products = Map::new();
    for (sku, service) in [
        ("NAT-SKU", "AmazonNAT"),
        ("EIP-SKU", "AmazonEC2"),
        ("EP-SKU", "AmazonVPC"),
        ("LB-SKU", "AWSAppELB"),
    ] {
        products.insert(
            sku.to_owned(),
            json!({"sku": sku, "attributes": {
                "regionCode": region,
                "servicecode": service
            }}),
        );
    }
    let mut terms = Map::new();
    for (sku, rate_code, unit, amount, extra) in [
        ("NAT-SKU", "NAT-SKU.T1.SharedRate", "Hrs", "0.045", None),
        ("EIP-SKU", "EIP-SKU.T1.SharedRate", "Hrs", "0.005", None),
        ("EP-SKU", "EP-SKU.T1.SharedRate", "Hrs", "0.010", None),
        (
            "LB-SKU",
            "LB-SKU.T1.SharedRate",
            "Hrs",
            "0.025",
            Some(("LB-SKU.T1.Bytes", "Bytes", "0.009")),
        ),
    ] {
        let mut dimensions = Map::new();
        dimensions.insert(
            rate_code.to_owned(),
            json!({
                "rateCode": rate_code,
                "description": "fixed hourly component",
                "unit": unit,
                "beginRange": "0",
                "endRange": "Inf",
                "appliesTo": [],
                "pricePerUnit": {"USD": amount}
            }),
        );
        if let Some((bytes_code, bytes_unit, bytes_amount)) = extra {
            dimensions.insert(
                bytes_code.to_owned(),
                json!({
                    "rateCode": bytes_code,
                    "description": "variable bytes component",
                    "unit": bytes_unit,
                    "beginRange": "0",
                    "endRange": "Inf",
                    "appliesTo": [],
                    "pricePerUnit": {"USD": bytes_amount}
                }),
            );
        }
        let mut offer_terms = Map::new();
        offer_terms.insert(
            format!("{sku}.T1"),
            json!({
                "sku": sku,
                "offerTermCode": "T1",
                "effectiveDate": EFFECTIVE,
                "termAttributes": {},
                "priceDimensions": dimensions
            }),
        );
        terms.insert(sku.to_owned(), json!(offer_terms));
    }
    Ok(serde_json::to_vec(&json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-03-01T00:00:00Z",
        "products": products,
        "terms": {"OnDemand": terms}
    }))?)
}

pub fn hours(value: &str) -> FixtureResult<DecimalScaled> {
    Ok(DecimalScaled::parse(value)?)
}

pub fn spec<'a>(
    component: NetworkingComponent,
    sku: &'a str,
    service_code: &'a str,
    dimensions: &'a [(&'a str, &'a str)],
    rate_code: &'a str,
) -> ComponentRateSpec<'a> {
    ComponentRateSpec {
        component,
        sku,
        service_code,
        dimensions,
        dimension_code: rate_code,
        term_type: "OnDemand",
        term_attributes: &[],
        applicable_to: &[],
    }
}

pub fn bytes_spec<'a>(dimensions: &'a [(&'a str, &'a str)]) -> BytesRateSpec<'a> {
    BytesRateSpec {
        sku: "LB-SKU",
        service_code: "AWSAppELB",
        dimensions,
        dimension_code: "LB-SKU.T1.Bytes",
        term_type: "OnDemand",
        term_attributes: &[],
        applicable_to: &[],
    }
}

pub const NAT_DIMS: [(&str, &str); 2] = [("regionCode", REGION), ("servicecode", "AmazonNAT")];
pub const EIP_DIMS: [(&str, &str); 2] = [("regionCode", REGION), ("servicecode", "AmazonEC2")];
pub const EP_DIMS: [(&str, &str); 2] = [("regionCode", REGION), ("servicecode", "AmazonVPC")];
pub const LB_DIMS: [(&str, &str); 2] = [("regionCode", REGION), ("servicecode", "AWSAppELB")];
pub const LB_BYTES_DIMS: [(&str, &str); 2] = [("regionCode", REGION), ("servicecode", "AWSAppELB")];

pub fn all_specs<'a>() -> [ComponentRateSpec<'a>; 4] {
    [
        spec(
            NetworkingComponent::PublicIpv4,
            "EIP-SKU",
            "AmazonEC2",
            &EIP_DIMS,
            "EIP-SKU.T1.SharedRate",
        ),
        spec(
            NetworkingComponent::NatGateway,
            "NAT-SKU",
            "AmazonNAT",
            &NAT_DIMS,
            "NAT-SKU.T1.SharedRate",
        ),
        spec(
            NetworkingComponent::VpcEndpoint,
            "EP-SKU",
            "AmazonVPC",
            &EP_DIMS,
            "EP-SKU.T1.SharedRate",
        ),
        spec(
            NetworkingComponent::LoadBalancer,
            "LB-SKU",
            "AWSAppELB",
            &LB_DIMS,
            "LB-SKU.T1.SharedRate",
        ),
    ]
}

pub fn evidence<'a>(
    resource: &'a ResourceKey,
    resources: &'a [NetworkingResource<'a>],
    components: &'a [ComponentRateSpec<'a>; 4],
    bytes_spec: Option<BytesRateSpec<'a>>,
    variable_bytes: Option<i128>,
    at: PriceInstant,
) -> NetworkingEvidence<'a> {
    NetworkingEvidence {
        resource,
        resources,
        components,
        bytes_spec,
        variable_bytes,
        ownership: AddressOwnership::Unattested,
        at,
    }
}

pub fn evidence_with_owned<'a>(
    resource: &'a ResourceKey,
    resources: &'a [NetworkingResource<'a>],
    components: &'a [ComponentRateSpec<'a>; 4],
    owned_addresses: &'a [&'a str],
    at: PriceInstant,
) -> NetworkingEvidence<'a> {
    NetworkingEvidence {
        resource,
        resources,
        components,
        bytes_spec: None,
        variable_bytes: None,
        ownership: AddressOwnership::Complete {
            owned: owned_addresses,
        },
        at,
    }
}

/// Every priced assertion below requires the component charge to exist, so a
/// missing charge is reported as a fallible fixture failure rather than a
/// panic inside a `Result`-returning test.
pub fn charge_for<'index>(
    price: &inventory_assessment::prices::p06::NetworkingFixedPrice<'index>,
    component: NetworkingComponent,
) -> FixtureResult<ComponentCharge<'index>> {
    price
        .charges()
        .iter()
        .find(|charge| charge.component() == component)
        .copied()
        .ok_or_else(|| format!("every component has a charge, but {component:?} was absent").into())
}

/// Fallible replacement for `assert!(matches!(..))` on an error result: the
/// expected variant must match exactly, else a typed error is propagated.
pub fn ensure_err(
    actual: Option<NetworkingCostError>,
    expected: NetworkingCostError,
    message: &'static str,
) -> FixtureResult<()> {
    match actual {
        Some(err) if err == expected => Ok(()),
        Some(err) => Err(format!("{message}: expected {expected:?}, got {err:?}").into()),
        None => Err(format!("{message}: expected {expected:?}, got Ok").into()),
    }
}
