#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_assessment::prices::p01::{Currency, DecimalScaled, Money, PriceError, Unit};
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::prices::p06::{
    BytesRateSpec, ComponentCharge, ComponentRateSpec, NetworkingComponent, NetworkingFixedQuery,
    NetworkingPriceError, NetworkingResource, VariableTraffic, price_networking_fixed,
};
use inventory_assessment::prices::quote::UnpricedReason;
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;
use serde_json::{Map, json};

const REGION: &str = "us-east-1";
const AT: &str = "2025-06-01T00:00:00Z";
const EFFECTIVE: &str = "2025-01-01T00:00:00Z";
const HOUR_SCALE: i128 = 10_000_000_000;

fn offer_bytes() -> Vec<u8> {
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
    serde_json::to_vec(&json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-03-01T00:00:00Z",
        "products": products,
        "terms": {"OnDemand": terms}
    }))
    .expect("fixture offer serializes")
}

fn index() -> PriceIndex {
    ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION).expect("fixture region is valid"),
        &offer_bytes(),
    )
    .expect("fixture offer indexes")
}

fn hours(value: &str) -> DecimalScaled {
    DecimalScaled::parse(value).expect("fixture hours parse")
}

fn instant() -> PriceInstant {
    PriceInstant::parse(AT).expect("fixture instant is valid")
}

fn region() -> Region {
    Region::parse(REGION).expect("fixture region is valid")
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

fn query<'a>(
    region: &'a Region,
    components: [ComponentRateSpec<'a>; 4],
) -> NetworkingFixedQuery<'a> {
    NetworkingFixedQuery {
        partition: Partition::Aws,
        region,
        currency: Currency::USD,
        at: instant(),
        components,
    }
}

const NAT_DIMS: [(&str, &str); 2] = [("regionCode", REGION), ("servicecode", "AmazonNAT")];
const EIP_DIMS: [(&str, &str); 2] = [("regionCode", REGION), ("servicecode", "AmazonEC2")];
const EP_DIMS: [(&str, &str); 2] = [("regionCode", REGION), ("servicecode", "AmazonVPC")];
const LB_DIMS: [(&str, &str); 2] = [("regionCode", REGION), ("servicecode", "AWSAppELB")];

fn all_specs<'a>(nat_sku: &'a str) -> [ComponentRateSpec<'a>; 4] {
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
            nat_sku,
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

fn charge_for<'index>(
    price: &'_ inventory_assessment::prices::p06::NetworkingFixedPrice<'index>,
    component: NetworkingComponent,
) -> ComponentCharge<'index> {
    *price
        .charges()
        .iter()
        .find(|charge| charge.component() == component)
        .expect("every component has a charge")
}

#[test]
fn one_nat_hour_bills_exactly_the_fixed_fee() {
    let index = index();
    let region = region();
    let price = price_networking_fixed(
        &index,
        query(&region, all_specs("NAT-SKU")),
        &[NetworkingResource {
            component: NetworkingComponent::NatGateway,
            hours: hours("1"),
            shared_address: None,
        }],
        None,
        None,
    )
    .expect("valid networking fixture prices");
    assert!(price.is_fixed_complete());
    assert_eq!(price.fixed_total(), Money::new(450_000_000, Currency::USD));
    assert!(price.variable().is_unknown());
    let ComponentCharge::Priced(nat) = charge_for(&price, NetworkingComponent::NatGateway) else {
        panic!("NAT gateway must be priced");
    };
    assert_eq!(nat.amount(), Money::new(450_000_000, Currency::USD));
    assert_eq!(nat.billed_hours().scaled_units(), HOUR_SCALE);
    assert_eq!(nat.distinct_addresses(), 0);
    assert_eq!(nat.rate().unit(), "Hrs");
}

#[test]
fn zero_bytes_do_not_zero_fixed_fee_and_unknown_is_not_zero() {
    let index = index();
    let region = region();
    let resources = [NetworkingResource {
        component: NetworkingComponent::NatGateway,
        hours: hours("1"),
        shared_address: None,
    }];
    let valid = price_networking_fixed(
        &index,
        query(&region, all_specs("NAT-SKU")),
        &resources,
        None,
        None,
    )
    .expect("valid case prices");
    assert_eq!(valid.fixed_total(), Money::new(450_000_000, Currency::USD));
    assert!(valid.variable().is_unknown());
    assert!(valid.is_fixed_complete());
    assert!(!valid.is_complete());

    let zero_bytes = price_networking_fixed(
        &index,
        query(&region, all_specs("NAT-SKU")),
        &resources,
        Some(bytes_spec(&[
            ("regionCode", REGION),
            ("servicecode", "AWSAppELB"),
        ])),
        Some(DecimalScaled::from_scaled(0)),
    )
    .expect("zero-bytes case prices immediately after the valid case");
    assert_eq!(
        zero_bytes.fixed_total(),
        Money::new(450_000_000, Currency::USD)
    );
    assert!(zero_bytes.is_fixed_complete());
    assert!(zero_bytes.is_complete());
    let VariableTraffic::Bytes { quantity, priced } = zero_bytes.variable() else {
        panic!("zero bytes must be explicit zero evidence, not unknown");
    };
    assert_eq!(quantity.unit(), Unit::Bytes);
    assert_eq!(quantity.amount().scaled_units(), 0);
    assert_eq!(priced.amount(), Money::new(0, Currency::USD));

    let unknown_again = price_networking_fixed(
        &index,
        query(&region, all_specs("NAT-SKU")),
        &resources,
        Some(bytes_spec(&[
            ("regionCode", REGION),
            ("servicecode", "AWSAppELB"),
        ])),
        None,
    )
    .expect("unknown case prices after zero bytes");
    assert!(unknown_again.variable().is_unknown());
    assert_eq!(
        unknown_again.fixed_total(),
        Money::new(450_000_000, Currency::USD)
    );
    assert!(unknown_again.is_fixed_complete());
    assert!(!unknown_again.is_complete());
}

#[test]
fn shared_address_is_counted_once() {
    let index = index();
    let region = region();
    let resources = [
        NetworkingResource {
            component: NetworkingComponent::PublicIpv4,
            hours: hours("2"),
            shared_address: Some("eipalloc-shared"),
        },
        NetworkingResource {
            component: NetworkingComponent::PublicIpv4,
            hours: hours("1"),
            shared_address: Some("eipalloc-shared"),
        },
        NetworkingResource {
            component: NetworkingComponent::PublicIpv4,
            hours: hours("1"),
            shared_address: Some("eipalloc-other"),
        },
    ];
    let price = price_networking_fixed(
        &index,
        query(&region, all_specs("NAT-SKU")),
        &resources,
        None,
        None,
    )
    .expect("shared address fixture prices");
    let ComponentCharge::Priced(eip) = charge_for(&price, NetworkingComponent::PublicIpv4) else {
        panic!("public ipv4 must be priced");
    };
    assert_eq!(eip.distinct_addresses(), 2);
    assert_eq!(
        eip.billed_hours().scaled_units(),
        2 * HOUR_SCALE + HOUR_SCALE
    );
    assert_eq!(eip.amount(), Money::new(3 * 50_000_000, Currency::USD));
    assert_eq!(
        price.fixed_total(),
        Money::new(3 * 50_000_000, Currency::USD)
    );
}

#[test]
fn invalid_inputs_are_rejected_not_zeroed() {
    let index = index();
    let region = region();
    let negative = price_networking_fixed(
        &index,
        query(&region, all_specs("NAT-SKU")),
        &[NetworkingResource {
            component: NetworkingComponent::NatGateway,
            hours: DecimalScaled::from_scaled(-1),
            shared_address: None,
        }],
        None,
        None,
    );
    assert_eq!(
        negative.err(),
        Some(NetworkingPriceError::Quantity(PriceError::NegativeQuantity))
    );

    let empty_address = price_networking_fixed(
        &index,
        query(&region, all_specs("NAT-SKU")),
        &[NetworkingResource {
            component: NetworkingComponent::PublicIpv4,
            hours: hours("1"),
            shared_address: Some(""),
        }],
        None,
        None,
    );
    assert_eq!(
        empty_address.err(),
        Some(NetworkingPriceError::InvalidAddress)
    );

    let mut duplicated = all_specs("NAT-SKU");
    duplicated[1] = duplicated[0];
    let bad_specs = price_networking_fixed(&index, query(&region, duplicated), &[], None, None);
    assert_eq!(
        bad_specs.err(),
        Some(NetworkingPriceError::InvalidComponentSpecs)
    );

    let missing = price_networking_fixed(
        &index,
        query(&region, all_specs("ABSENT-SKU")),
        &[NetworkingResource {
            component: NetworkingComponent::NatGateway,
            hours: hours("1"),
            shared_address: None,
        }],
        None,
        None,
    )
    .expect("missing sku surfaces as unpriced charge, not error");
    assert!(!missing.is_fixed_complete());
    assert!(!missing.is_complete());
    let ComponentCharge::Unpriced { component, reason } =
        charge_for(&missing, NetworkingComponent::NatGateway)
    else {
        panic!("absent sku must surface as unpriced");
    };
    assert_eq!(component, NetworkingComponent::NatGateway);
    assert_eq!(reason, UnpricedReason::SkuAbsent);
    assert_eq!(missing.fixed_total(), Money::new(0, Currency::USD));
}

#[test]
fn load_balancer_hours_are_separate_from_variable_bytes() {
    let index = index();
    let region = region();
    let price = price_networking_fixed(
        &index,
        query(&region, all_specs("NAT-SKU")),
        &[
            NetworkingResource {
                component: NetworkingComponent::LoadBalancer,
                hours: hours("1"),
                shared_address: None,
            },
            NetworkingResource {
                component: NetworkingComponent::NatGateway,
                hours: hours("1"),
                shared_address: None,
            },
            NetworkingResource {
                component: NetworkingComponent::VpcEndpoint,
                hours: hours("1"),
                shared_address: None,
            },
        ],
        Some(bytes_spec(&[
            ("regionCode", REGION),
            ("servicecode", "AWSAppELB"),
        ])),
        Some(hours("1")),
    )
    .expect("lb fixture prices");
    let ComponentCharge::Priced(lb) = charge_for(&price, NetworkingComponent::LoadBalancer) else {
        panic!("load balancer must be priced");
    };
    assert_eq!(lb.amount(), Money::new(250_000_000, Currency::USD));
    let ComponentCharge::Priced(endpoint) = charge_for(&price, NetworkingComponent::VpcEndpoint)
    else {
        panic!("VPC endpoint must be priced");
    };
    assert_eq!(endpoint.billed_hours().scaled_units(), HOUR_SCALE);
    assert_eq!(endpoint.amount(), Money::new(100_000_000, Currency::USD));
    let VariableTraffic::Bytes { priced, .. } = price.variable() else {
        panic!("variable bytes must be priced when supplied");
    };
    assert_eq!(priced.amount(), Money::new(90_000_000, Currency::USD));
    assert_eq!(
        price.fixed_total(),
        Money::new(250_000_000 + 450_000_000 + 100_000_000, Currency::USD)
    );
    assert_ne!(
        price.fixed_total(),
        Money::new(
            250_000_000 + 450_000_000 + 100_000_000 + 90_000_000,
            Currency::USD
        )
    );
}

#[test]
fn currency_mismatch_is_unpriced() {
    let index = index();
    let region = region();
    let mut eur_query = query(&region, all_specs("NAT-SKU"));
    eur_query.currency = Currency::parse("EUR").expect("fixture currency is valid");
    let priced = price_networking_fixed(
        &index,
        eur_query,
        &[NetworkingResource {
            component: NetworkingComponent::NatGateway,
            hours: hours("1"),
            shared_address: None,
        }],
        None,
        None,
    );
    let price = priced.expect("unsupported currency yields explicit unpriced evidence");
    let ComponentCharge::Unpriced { component, reason } =
        charge_for(&price, NetworkingComponent::NatGateway)
    else {
        panic!("a missing requested currency must not resolve to a priced charge");
    };
    assert_eq!(component, NetworkingComponent::NatGateway);
    assert_eq!(reason, UnpricedReason::CurrencyAbsent);
    assert!(!price.is_fixed_complete());
    assert!(!price.is_complete());
    assert_eq!(price.fixed_total(), Money::new(0, Currency::EUR));
}
