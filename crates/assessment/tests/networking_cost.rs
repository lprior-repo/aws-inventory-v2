use inventory_assessment::ops::networking_cost::{
    AddressOwnership, NetworkingCostError, NetworkingEvidence, resolve_networking_price,
};
use inventory_assessment::prices::p01::{Currency, DecimalScaled, Money};
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::prices::p06::{
    BytesRateSpec, ComponentCharge, ComponentRateSpec, NetworkingComponent, NetworkingResource,
    VariableTraffic,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;
use serde_json::{Map, json};

type FixtureResult<T> = Result<T, Box<dyn std::error::Error>>;

const REGION: &str = "us-east-1";
const AT: &str = "2025-06-01T00:00:00Z";
const EFFECTIVE: &str = "2025-01-01T00:00:00Z";
const HOUR_SCALE: i128 = 10_000_000_000;

/// Fallible replacement for `assert!`: a failed check becomes a typed error
/// propagated through `?`, so no panicking call ever runs inside a
/// `Result`-returning test.
fn ensure(condition: bool, message: &'static str) -> FixtureResult<()> {
    if condition {
        Ok(())
    } else {
        Err(message.into())
    }
}

/// Fallible replacement for `assert_eq!` on values that are `Debug`.
fn ensure_eq<T: std::fmt::Debug + PartialEq>(
    left: T,
    right: T,
    message: &'static str,
) -> FixtureResult<()> {
    ensure(left == right, message)
}

/// Context that every fallible fixture helper threads through so a fixture
/// failure surfaces as a meaningful error return instead of a panic.
struct Fixtures {
    region: Region,
    instant: PriceInstant,
}

impl Fixtures {
    fn new() -> FixtureResult<Fixtures> {
        Ok(Fixtures {
            region: Region::parse(REGION)?,
            instant: PriceInstant::parse(AT)?,
        })
    }

    fn region(&self) -> Region {
        self.region.clone()
    }

    fn instant(&self) -> PriceInstant {
        self.instant
    }

    fn resource(&self, kind: &str) -> FixtureResult<ResourceKey> {
        Ok(ResourceKey {
            account: AccountId::parse("123456789012")?,
            region: self.region(),
            kind: Kind::parse(kind)?,
            id: ResourceId::parse("net-prod")?,
        })
    }

    fn index(&self) -> FixtureResult<PriceIndex> {
        Ok(ingest_offer_file(
            Partition::Aws,
            self.region(),
            &offer_bytes()?,
        )?)
    }
}

fn offer_bytes() -> FixtureResult<Vec<u8>> {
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
                "regionCode": REGION,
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

fn hours(value: &str) -> FixtureResult<DecimalScaled> {
    Ok(DecimalScaled::parse(value)?)
}

fn spec<'a>(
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

fn bytes_spec<'a>(dimensions: &'a [(&'a str, &'a str)]) -> BytesRateSpec<'a> {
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

const NAT_DIMS: [(&str, &str); 2] = [("regionCode", REGION), ("servicecode", "AmazonNAT")];
const EIP_DIMS: [(&str, &str); 2] = [("regionCode", REGION), ("servicecode", "AmazonEC2")];
const EP_DIMS: [(&str, &str); 2] = [("regionCode", REGION), ("servicecode", "AmazonVPC")];
const LB_DIMS: [(&str, &str); 2] = [("regionCode", REGION), ("servicecode", "AWSAppELB")];
const LB_BYTES_DIMS: [(&str, &str); 2] = [("regionCode", REGION), ("servicecode", "AWSAppELB")];

fn all_specs<'a>() -> [ComponentRateSpec<'a>; 4] {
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

fn evidence<'a>(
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

fn evidence_with_owned<'a>(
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
fn charge_for<'index>(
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
fn ensure_err(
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

#[test]
fn caller_prices_one_nat_hour_through_inventory_boundary() -> FixtureResult<()> {
    let fixtures = Fixtures::new()?;
    let index = fixtures.index()?;
    let resource = fixtures.resource("AWS::EC2::NatGateway")?;
    let resources = [NetworkingResource {
        component: NetworkingComponent::NatGateway,
        hours: hours("1")?,
        shared_address: None,
    }];
    let specs = all_specs();
    let price = resolve_networking_price(
        &index,
        evidence(
            &resource,
            &resources,
            &specs,
            None,
            None,
            fixtures.instant(),
        ),
    )?;
    ensure(price.is_fixed_complete(), "fixed subtotal must be complete")?;
    ensure(
        !price.is_complete(),
        "unknown variable traffic cannot be complete",
    )?;
    ensure_eq(
        price.fixed_total(),
        Money::new(450_000_000, Currency::USD),
        "one NAT hour must total 0.045 USD",
    )?;
    let ComponentCharge::Priced(nat) = charge_for(&price, NetworkingComponent::NatGateway)? else {
        return Err("NAT gateway must be priced through the caller".into());
    };
    ensure_eq(
        nat.amount(),
        Money::new(450_000_000, Currency::USD),
        "one NAT hour must price at 0.045 USD",
    )?;
    ensure_eq(
        nat.billed_hours().scaled_units(),
        HOUR_SCALE,
        "one NAT hour must bill at its full scaled hours",
    )?;
    ensure_eq(nat.rate().unit(), "Hrs", "NAT rate must bill in hours")?;
    Ok(())
}

#[test]
fn caller_deduplicates_shared_public_addresses() -> FixtureResult<()> {
    let fixtures = Fixtures::new()?;
    let index = fixtures.index()?;
    let resource = fixtures.resource("AWS::EC2::EIP")?;
    let resources = [
        NetworkingResource {
            component: NetworkingComponent::PublicIpv4,
            hours: hours("2")?,
            shared_address: Some("eipalloc-shared"),
        },
        NetworkingResource {
            component: NetworkingComponent::PublicIpv4,
            hours: hours("1")?,
            shared_address: Some("eipalloc-shared"),
        },
        NetworkingResource {
            component: NetworkingComponent::PublicIpv4,
            hours: hours("1")?,
            shared_address: Some("eipalloc-other"),
        },
    ];
    let specs = all_specs();
    let price = resolve_networking_price(
        &index,
        evidence(
            &resource,
            &resources,
            &specs,
            None,
            None,
            fixtures.instant(),
        ),
    )?;
    let ComponentCharge::Priced(eip) = charge_for(&price, NetworkingComponent::PublicIpv4)? else {
        return Err("public ipv4 must be priced through the caller".into());
    };
    ensure_eq(
        eip.distinct_addresses(),
        2,
        "shared addresses must deduplicate to two distinct identities",
    )?;
    ensure_eq(
        eip.billed_hours().scaled_units(),
        3 * HOUR_SCALE,
        "two hours plus one hour share one address, so billed once at their max",
    )?;
    ensure_eq(
        eip.amount(),
        Money::new(3 * 50_000_000, Currency::USD),
        "three distinct billed address-hours must price at 0.005 each",
    )?;
    Ok(())
}

#[test]
fn caller_zero_bytes_completes_then_unknown_then_known_fresh() -> FixtureResult<()> {
    let fixtures = Fixtures::new()?;
    let index = fixtures.index()?;
    let resource = fixtures.resource("AWS::ElasticLoadBalancingV2::LoadBalancer")?;
    let resources = [NetworkingResource {
        component: NetworkingComponent::LoadBalancer,
        hours: hours("1")?,
        shared_address: None,
    }];
    let specs = all_specs();
    let bytes = bytes_spec(&LB_BYTES_DIMS);

    let zero = resolve_networking_price(
        &index,
        evidence(
            &resource,
            &resources,
            &specs,
            Some(bytes),
            Some(0),
            fixtures.instant(),
        ),
    )?;
    ensure(
        zero.is_fixed_complete(),
        "zero bytes leaves the fixed subtotal complete",
    )?;
    ensure(
        zero.is_complete(),
        "explicit zero bytes must complete the whole bill",
    )?;
    let VariableTraffic::Bytes { quantity, priced } = zero.variable() else {
        return Err("explicit zero bytes must be classified, not unknown".into());
    };
    ensure_eq(
        quantity.amount().scaled_units(),
        0,
        "explicit zero bytes must classify zero quantity",
    )?;
    ensure_eq(
        priced.amount(),
        Money::new(0, Currency::USD),
        "zero bytes must price at zero",
    )?;
    ensure_eq(
        zero.fixed_total(),
        Money::new(250_000_000, Currency::USD),
        "one load-balancer hour must total 0.025 USD",
    )?;

    let unknown = resolve_networking_price(
        &index,
        evidence(
            &resource,
            &resources,
            &specs,
            Some(bytes),
            None,
            fixtures.instant(),
        ),
    )?;
    ensure(
        unknown.is_fixed_complete(),
        "unknown variable leaves fixed complete",
    )?;
    ensure(
        !unknown.is_complete(),
        "unknown variable traffic cannot complete the whole bill",
    )?;
    ensure(
        unknown.variable().is_unknown(),
        "absent bytes must classify as unknown, not zero",
    )?;
    ensure_eq(
        unknown.fixed_total(),
        Money::new(250_000_000, Currency::USD),
        "unknown variable bytes must not change the fixed subtotal",
    )?;

    let known = resolve_networking_price(
        &index,
        evidence(
            &resource,
            &resources,
            &specs,
            Some(bytes),
            Some(HOUR_SCALE),
            fixtures.instant(),
        ),
    )?;
    ensure(
        known.is_complete(),
        "known fresh bytes must complete the bill",
    )?;
    let VariableTraffic::Bytes { priced, .. } = known.variable() else {
        return Err("known fresh bytes must be classified".into());
    };
    ensure_eq(
        priced.amount(),
        Money::new(90_000_000, Currency::USD),
        "one scaled hour of bytes must price at 0.009 USD",
    )?;
    ensure_eq(
        known.fixed_total(),
        Money::new(250_000_000, Currency::USD),
        "variable bytes never enter the fixed subtotal",
    )?;
    Ok(())
}

#[test]
fn caller_rejects_unsupported_and_invalid_evidence() -> FixtureResult<()> {
    let fixtures = Fixtures::new()?;
    let index = fixtures.index()?;
    let specs = all_specs();
    let nat_hour = [NetworkingResource {
        component: NetworkingComponent::NatGateway,
        hours: hours("1")?,
        shared_address: None,
    }];

    let unsupported = fixtures.resource("AWS::RDS::DBInstance")?;
    ensure_err(
        resolve_networking_price(
            &index,
            evidence(
                &unsupported,
                &nat_hour,
                &specs,
                None,
                None,
                fixtures.instant(),
            ),
        )
        .err(),
        NetworkingCostError::UnsupportedResourceKind,
        "unsupported kinds must be rejected at the boundary",
    )?;

    let resource = fixtures.resource("AWS::EC2::NatGateway")?;
    let negative = [NetworkingResource {
        component: NetworkingComponent::NatGateway,
        hours: DecimalScaled::from_scaled(-1),
        shared_address: None,
    }];
    ensure_err(
        resolve_networking_price(
            &index,
            evidence(&resource, &negative, &specs, None, None, fixtures.instant()),
        )
        .err(),
        NetworkingCostError::NegativeHours,
        "negativity must surface as boundary rejection, not a downstream price error",
    )?;

    let empty_address = [
        NetworkingResource {
            component: NetworkingComponent::NatGateway,
            hours: hours("1")?,
            shared_address: None,
        },
        NetworkingResource {
            component: NetworkingComponent::PublicIpv4,
            hours: hours("1")?,
            shared_address: Some(""),
        },
    ];
    ensure_err(
        resolve_networking_price(
            &index,
            evidence(
                &resource,
                &empty_address,
                &specs,
                None,
                None,
                fixtures.instant(),
            ),
        )
        .err(),
        NetworkingCostError::InvalidAddress,
        "empty address identity must be rejected",
    )?;

    ensure_err(
        resolve_networking_price(
            &index,
            evidence(
                &resource,
                &nat_hour,
                &specs,
                None,
                Some(-1),
                fixtures.instant(),
            ),
        )
        .err(),
        NetworkingCostError::NegativeBytes,
        "negative variable bytes must be rejected",
    )?;

    let empty: [NetworkingResource<'_>; 0] = [];
    ensure_err(
        resolve_networking_price(
            &index,
            evidence(&resource, &empty, &specs, None, None, fixtures.instant()),
        )
        .err(),
        NetworkingCostError::EmptyEvidence,
        "empty evidence slices must be rejected",
    )?;
    Ok(())
}

#[test]
fn caller_rejects_foreign_resource_claims() -> FixtureResult<()> {
    let fixtures = Fixtures::new()?;
    let index = fixtures.index()?;
    let specs = all_specs();
    let nat = fixtures.resource("AWS::EC2::NatGateway")?;

    // A NAT gateway key must not price a genuinely foreign public-address
    // claim: the inventory reports ownership completely and the address is
    // not among the owned set, so the address is proven foreign — not merely
    // unverified. An explicitly empty owned set proves foreignness just as
    // firmly as a non-empty one that omits the address.
    let eip_only = [NetworkingResource {
        component: NetworkingComponent::PublicIpv4,
        hours: hours("1")?,
        shared_address: Some("eipalloc-elswhere"),
    }];
    ensure_err(
        resolve_networking_price(
            &index,
            evidence_with_owned(&nat, &eip_only, &specs, &[], fixtures.instant()),
        )
        .err(),
        NetworkingCostError::ForeignResourceClaim,
        "complete inventory omitting the address proves the claim foreign",
    )?;

    // The same evidence under an unattested inventory is a different error:
    // nothing is proven foreign, but an unattributable shared claim still
    // cannot price.
    ensure_err(
        resolve_networking_price(
            &index,
            evidence(&nat, &eip_only, &specs, None, None, fixtures.instant()),
        )
        .err(),
        NetworkingCostError::UnverifiedOwnership,
        "an unattested inventory cannot prove a claim foreign, but it also cannot price it",
    )?;

    // The same rule holds in the other direction: an EIP key must not price a
    // NAT gateway hour.
    let eip = fixtures.resource("AWS::EC2::EIP")?;
    let nat_hour = [NetworkingResource {
        component: NetworkingComponent::NatGateway,
        hours: hours("1")?,
        shared_address: None,
    }];
    ensure_err(
        resolve_networking_price(
            &index,
            evidence(&eip, &nat_hour, &specs, None, None, fixtures.instant()),
        )
        .err(),
        NetworkingCostError::ForeignResourceClaim,
        "PublicIpv4 is not a permitted component for an EIP kind at all",
    )?;

    // A load balancer key must not absorb VPC endpoint hours.
    let balancer = fixtures.resource("AWS::ElasticLoadBalancingV2::LoadBalancer")?;
    let endpoint = [NetworkingResource {
        component: NetworkingComponent::VpcEndpoint,
        hours: hours("1")?,
        shared_address: None,
    }];
    ensure_err(
        resolve_networking_price(
            &index,
            evidence(&balancer, &endpoint, &specs, None, None, fixtures.instant()),
        )
        .err(),
        NetworkingCostError::ForeignResourceClaim,
        "a load balancer key must not absorb VPC endpoint hours",
    )?;

    // Evidence for a supported kind must still carry that kind's primary
    // component; a bare secondary claim cannot complete a resource.
    let nat_public_only = [NetworkingResource {
        component: NetworkingComponent::PublicIpv4,
        hours: hours("1")?,
        shared_address: Some("eipalloc-unidentified"),
    }];
    ensure_err(
        resolve_networking_price(
            &index,
            evidence(
                &nat,
                &nat_public_only,
                &specs,
                None,
                None,
                fixtures.instant(),
            ),
        )
        .err(),
        NetworkingCostError::UnverifiedOwnership,
        "an unattested inventory cannot prove a claim foreign, but it also cannot price it",
    )?;

    // A shared address the inventory proves is foreign makes the secondary
    // claim a true foreign resource claim, and only because the inventory
    // reported ownership completely; address text alone is never inspected.
    let nat_foreign_address = [NetworkingResource {
        component: NetworkingComponent::PublicIpv4,
        hours: hours("1")?,
        shared_address: Some("eipalloc-elsewhere"),
    }];
    ensure_err(
        resolve_networking_price(
            &index,
            evidence_with_owned(
                &nat,
                &nat_foreign_address,
                &specs,
                &["eipalloc-nat-owned"],
                fixtures.instant(),
            ),
        )
        .err(),
        NetworkingCostError::ForeignResourceClaim,
        "complete inventory omitting the shared address proves it foreign",
    )?;
    Ok(())
}

#[test]
fn unattested_shared_claim_never_prices_in_multi_component_evidence() -> FixtureResult<()> {
    let fixtures = Fixtures::new()?;
    let index = fixtures.index()?;
    let specs = all_specs();
    let nat = fixtures.resource("AWS::EC2::NatGateway")?;

    // Primary plus an unattested shared address on the same key: the boundary
    // must refuse to price the address hours even though the primary claim
    // would succeed alone.
    let nat_with_unattested_address = [
        NetworkingResource {
            component: NetworkingComponent::NatGateway,
            hours: hours("1")?,
            shared_address: None,
        },
        NetworkingResource {
            component: NetworkingComponent::PublicIpv4,
            hours: hours("2")?,
            shared_address: Some("eipalloc-unattested"),
        },
    ];
    ensure_err(
        resolve_networking_price(
            &index,
            evidence(
                &nat,
                &nat_with_unattested_address,
                &specs,
                None,
                None,
                fixtures.instant(),
            ),
        )
        .err(),
        NetworkingCostError::UnverifiedOwnership,
        "an unattested shared address must be rejected even with a primary claim present",
    )?;

    // With complete inventory attesting the address, the same evidence prices.
    let priced = resolve_networking_price(
        &index,
        evidence_with_owned(
            &nat,
            &nat_with_unattested_address,
            &specs,
            &["eipalloc-unattested"],
            fixtures.instant(),
        ),
    )?;
    let ComponentCharge::Priced(address) = charge_for(&priced, NetworkingComponent::PublicIpv4)?
    else {
        return Err("a completely attested shared address must price".into());
    };
    ensure_eq(
        address.amount(),
        Money::new(100_000_000, Currency::USD),
        "two attested address hours must price at 0.005 each",
    )?;
    ensure_eq(
        priced.fixed_total(),
        Money::new(550_000_000, Currency::USD),
        "attested address hours must join the NAT hour in the fixed subtotal",
    )?;
    Ok(())
}

#[test]
fn caller_accepts_legitimate_shared_charges() -> FixtureResult<()> {
    let fixtures = Fixtures::new()?;
    let index = fixtures.index()?;
    let specs = all_specs();

    // A NAT gateway owns its public address charges, so both components on one
    // NAT key must still price.
    let nat = fixtures.resource("AWS::EC2::NatGateway")?;
    let nat_with_address = [
        NetworkingResource {
            component: NetworkingComponent::NatGateway,
            hours: hours("1")?,
            shared_address: None,
        },
        NetworkingResource {
            component: NetworkingComponent::PublicIpv4,
            hours: hours("1")?,
            shared_address: Some("eipalloc-nat"),
        },
    ];
    let price = resolve_networking_price(
        &index,
        evidence_with_owned(
            &nat,
            &nat_with_address,
            &specs,
            &["eipalloc-nat"],
            fixtures.instant(),
        ),
    )?;
    let ComponentCharge::Priced(nat_charge) = charge_for(&price, NetworkingComponent::NatGateway)?
    else {
        return Err("NAT gateway hour must stay priced".into());
    };
    let ComponentCharge::Priced(address) = charge_for(&price, NetworkingComponent::PublicIpv4)?
    else {
        return Err("the NAT gateway's own public address must stay priced".into());
    };
    ensure_eq(
        nat_charge.amount(),
        Money::new(450_000_000, Currency::USD),
        "the NAT gateway hour must stay priced at 0.045",
    )?;
    ensure_eq(
        address.amount(),
        Money::new(50_000_000, Currency::USD),
        "the NAT gateway's own public address must stay priced at 0.005",
    )?;
    ensure_eq(
        price.fixed_total(),
        Money::new(500_000_000, Currency::USD),
        "owned address hours must join the NAT hour in the fixed subtotal",
    )?;

    // A load balancer likewise owns its public address hours.
    let balancer = fixtures.resource("AWS::ElasticLoadBalancingV2::LoadBalancer")?;
    let balancer_with_address = [
        NetworkingResource {
            component: NetworkingComponent::LoadBalancer,
            hours: hours("1")?,
            shared_address: None,
        },
        NetworkingResource {
            component: NetworkingComponent::PublicIpv4,
            hours: hours("2")?,
            shared_address: Some("eipalloc-lb"),
        },
    ];
    let price = resolve_networking_price(
        &index,
        evidence_with_owned(
            &balancer,
            &balancer_with_address,
            &specs,
            &["eipalloc-lb"],
            fixtures.instant(),
        ),
    )?;
    ensure_eq(
        price.fixed_total(),
        Money::new(250_000_000 + 100_000_000, Currency::USD),
        "owned load-balancer address hours must join its own hour in the fixed subtotal",
    )?;
    Ok(())
}

#[test]
fn caller_surfaces_missing_sku_as_unpriced_not_error() -> FixtureResult<()> {
    let fixtures = Fixtures::new()?;
    let index = fixtures.index()?;
    let resource = fixtures.resource("AWS::EC2::NatGateway")?;
    let resources = [NetworkingResource {
        component: NetworkingComponent::NatGateway,
        hours: hours("1")?,
        shared_address: None,
    }];
    let mut specs = all_specs();
    specs[1] = spec(
        NetworkingComponent::NatGateway,
        "ABSENT-SKU",
        "AmazonNAT",
        &NAT_DIMS,
        "NAT-SKU.T1.SharedRate",
    );
    let price = resolve_networking_price(
        &index,
        evidence(
            &resource,
            &resources,
            &specs,
            None,
            None,
            fixtures.instant(),
        ),
    )?;
    ensure(
        !price.is_fixed_complete(),
        "a missing sku must leave the fixed subtotal incomplete",
    )?;
    ensure(
        !price.is_complete(),
        "a missing sku must leave the whole bill incomplete",
    )?;
    let ComponentCharge::Unpriced { component, reason } =
        charge_for(&price, NetworkingComponent::NatGateway)?
    else {
        return Err("absent sku must surface as unpriced through the caller".into());
    };
    ensure_eq(
        component,
        NetworkingComponent::NatGateway,
        "the absent sku must surface on its own component",
    )?;
    ensure_eq(
        reason,
        inventory_assessment::prices::quote::UnpricedReason::SkuAbsent,
        "the absent sku must surface with the SkuAbsent reason",
    )?;
    ensure_eq(
        price.fixed_total(),
        Money::new(0, Currency::USD),
        "nothing must be billed while the sku is absent",
    )?;
    Ok(())
}
