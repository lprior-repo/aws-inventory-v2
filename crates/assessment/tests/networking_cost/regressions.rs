use super::support::*;

fn ensure_unidentified_secondary_rejected(
    kind: &str,
    primary: NetworkingComponent,
) -> FixtureResult<()> {
    let fixtures = Fixtures::new()?;
    let index = fixtures.index()?;
    let resource = fixtures.resource(kind)?;
    let specs = all_specs();
    let resources = [
        NetworkingResource {
            component: primary,
            hours: hours("1")?,
            shared_address: None,
        },
        NetworkingResource {
            component: NetworkingComponent::PublicIpv4,
            hours: hours("1")?,
            shared_address: None,
        },
    ];

    ensure_err(
        resolve_networking_price(
            &index,
            evidence(
                &resource,
                &resources,
                &specs,
                None,
                None,
                fixtures.instant(),
            ),
        )
        .err(),
        NetworkingCostError::UnidentifiedAddress,
        "an unattested secondary address claim must identify its address",
    )?;
    ensure_err(
        resolve_networking_price(
            &index,
            evidence_with_owned(&resource, &resources, &specs, &[], fixtures.instant()),
        )
        .err(),
        NetworkingCostError::UnidentifiedAddress,
        "complete empty ownership cannot make an unidentified secondary claim attributable",
    )?;
    Ok(())
}

#[test]
fn caller_rejects_unidentified_nat_secondary_addresses() -> FixtureResult<()> {
    ensure_unidentified_secondary_rejected("AWS::EC2::NatGateway", NetworkingComponent::NatGateway)
}

#[test]
fn caller_rejects_unidentified_load_balancer_secondary_addresses() -> FixtureResult<()> {
    ensure_unidentified_secondary_rejected(
        "AWS::ElasticLoadBalancingV2::LoadBalancer",
        NetworkingComponent::LoadBalancer,
    )
}

#[test]
fn caller_preserves_standalone_primary_ipv4() -> FixtureResult<()> {
    let fixtures = Fixtures::new()?;
    let index = fixtures.index()?;
    let resource = fixtures.resource("AWS::EC2::EIP")?;
    let specs = all_specs();
    let resources = [NetworkingResource {
        component: NetworkingComponent::PublicIpv4,
        hours: hours("1")?,
        shared_address: None,
    }];

    let unattested = resolve_networking_price(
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
        unattested.is_fixed_complete(),
        "standalone primary IPv4 must not require secondary ownership evidence",
    )?;
    let ComponentCharge::Priced(unattested_charge) =
        charge_for(&unattested, NetworkingComponent::PublicIpv4)?
    else {
        return Err("standalone primary IPv4 must price while unattested".into());
    };
    ensure_eq(
        unattested_charge.amount(),
        Money::new(50_000_000, Currency::USD),
        "standalone primary IPv4 must retain its normal hourly price",
    )?;

    let complete = resolve_networking_price(
        &index,
        evidence_with_owned(&resource, &resources, &specs, &[], fixtures.instant()),
    )?;
    ensure(
        complete.is_fixed_complete(),
        "standalone primary IPv4 must not require owned secondary addresses",
    )?;
    Ok(())
}

#[test]
fn caller_still_requires_primary_after_owned_secondary() -> FixtureResult<()> {
    let fixtures = Fixtures::new()?;
    let index = fixtures.index()?;
    let resource = fixtures.resource("AWS::EC2::NatGateway")?;
    let specs = all_specs();
    let resources = [NetworkingResource {
        component: NetworkingComponent::PublicIpv4,
        hours: hours("1")?,
        shared_address: Some("eipalloc-nat"),
    }];

    ensure_err(
        resolve_networking_price(
            &index,
            evidence_with_owned(
                &resource,
                &resources,
                &specs,
                &["eipalloc-nat"],
                fixtures.instant(),
            ),
        )
        .err(),
        NetworkingCostError::MissingPrimaryComponent,
        "an owned secondary claim cannot replace the NAT primary component",
    )?;
    Ok(())
}
