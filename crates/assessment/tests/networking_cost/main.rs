mod regressions;
mod support;

use support::*;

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
