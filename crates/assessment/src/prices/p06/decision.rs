#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub(crate) open spec fn traffic_evidence_spec(bytes: Option<i128>) -> TrafficEvidence {
        match bytes {
            Some(bytes) => TrafficEvidence::Bytes(bytes),
            None => TrafficEvidence::Unknown,
        }
    }

    pub open spec fn one_hour_scaled() -> int {
        10_000_000_000
    }
    pub(crate) open spec fn traffic_evidence_is_absent() -> bool {
        traffic_evidence_spec(None) == TrafficEvidence::Unknown
    }

    pub(crate) open spec fn traffic_evidence_is_zero() -> bool {
        traffic_evidence_spec(Some(0)) == TrafficEvidence::Bytes(0)
    }

    pub open spec fn billed_max_is(claims: Seq<int>, amount: int) -> bool {
        amount >= 0
            && forall|index: int| 0 <= index < claims.len() ==> claims[index] <= amount
            && (amount == 0
                || exists|index: int| 0 <= index < claims.len() && claims[index] == amount)
    }

    pub open spec fn sum_nonneg_from(claims: Seq<int>, index: int) -> int
        recommends 0 <= index <= claims.len()
        decreases claims.len() - index
    {
        if index >= claims.len() {
            0
        } else if claims[index] > 0 {
            claims[index] + sum_nonneg_from(claims, index + 1)
        } else {
            sum_nonneg_from(claims, index + 1)
        }
    }

    pub open spec fn sum_nonneg(claims: Seq<int>) -> int {
        sum_nonneg_from(claims, 0)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TrafficEvidence {
    Unknown,
    Bytes(i128),
}

#[cfg_attr(inventory_verus, verifier::when_used_as_spec(traffic_evidence_spec))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == traffic_evidence_spec(bytes),
))]
pub(crate) fn traffic_evidence(bytes: Option<i128>) -> TrafficEvidence {
    match bytes {
        Some(present_bytes) => TrafficEvidence::Bytes(present_bytes),
        None => TrafficEvidence::Unknown,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GroupOverflow {
    Overflow,
}

#[cfg(inventory_verus)]
verus! {
    pub(crate) open spec fn checked_total_spec(left: i128, right: i128) -> Result<i128, GroupOverflow> {
        if i128::MIN as int <= left as int + right as int <= i128::MAX as int {
            Ok((left as int + right as int) as i128)
        } else {
            Err(GroupOverflow::Overflow)
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    billed_max_is(claims@.map(|index: int, claim: i128| claim as int), result as int),
))]
pub(crate) fn billed_max(claims: &[i128]) -> i128 {
    let mut current = 0_i128;
    let len = claims.len();
    let mut index = 0_usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            len == claims.len(),
            len as int == claims@.len(),
            index <= len,
            (index as int) <= claims@.len(),
            index < len ==> (index as int) < claims@.len(),
            current >= 0,
            forall|prior: int| 0 <= prior < index as int ==> claims@[prior] as int <= current as int,
            current == 0 || exists|prior: int| 0 <= prior < index as int && claims@[prior] as int == current as int,
        decreases len - index,
    ))]
    while index < len {
        let claim = match claims.get(index) {
            Some(claim) => *claim,
            None => return current,
        };
        let previous = current;
        if claim > previous {
            current = claim;
            #[cfg(inventory_verus)]
            proof! {
                assert forall|prior: int| 0 <= prior < index as int + 1
                    implies claims@[prior] as int <= current as int by {
                    if prior < index as int {
                        assert(claims@[prior] as int <= previous as int);
                        assert((previous as int) < (current as int));
                    } else {
                        assert(prior == index as int);
                        assert(claim as int == claims@[prior] as int);
                        assert(claim as int == current as int);
                    }
                }
                assert(current > 0);
                assert(claim as int == claims@[index as int] as int);
                assert(exists|prior: int| 0 <= prior < index as int + 1
                    && claims@[prior] as int == current as int);
            }
        } else {
            #[cfg(inventory_verus)]
            proof! {
                assert(previous == current);
                assert(claim <= current);
                assert forall|prior: int| 0 <= prior < index as int + 1
                    implies claims@[prior] as int <= current as int by {
                    if prior < index as int {
                        assert(claims@[prior] as int <= previous as int);
                    } else {
                        assert(prior == index as int);
                        assert(claim as int == claims@[prior] as int);
                        assert(claim as int <= current as int);
                    }
                }
                if current != 0 {
                    assert(exists|prior: int| 0 <= prior < index as int
                        && claims@[prior] as int == previous as int);
                }
            }
        }
        let Some(next_index) = index.checked_add(1) else {
            return current;
        };
        index = next_index;
    }
    #[cfg(inventory_verus)]
    proof! {
        assert(index == len);
        assert(index as int == claims@.len());
        assert forall|prior: int| 0 <= prior < claims@.len()
            implies claims@[prior] as int <= current as int by {
            assert(prior < index as int);
        }
        assert(current >= 0);
        assert(current == 0 || exists|prior: int| 0 <= prior < claims@.len()
            && claims@[prior] as int == current as int);
        let units = claims@.map(|position: int, claim: i128| claim as int);
        assert forall|prior: int| 0 <= prior < units.len()
            implies units[prior] <= current as int by {
            assert(units[prior] == claims@[prior] as int);
            assert(claims@[prior] as int <= current as int);
        }
        if current != 0 {
            let witness = choose|prior: int| 0 <= prior < claims@.len()
                && claims@[prior] as int == current as int;
            assert(units[witness] == claims@[witness] as int);
        }
        assert(billed_max_is(units, current as int)) by { reveal(billed_max_is); }
    }
    current
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(checked_total_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == checked_total_spec(left, right),
))]
pub(crate) fn checked_total(left: i128, right: i128) -> Result<i128, GroupOverflow> {
    match left.checked_add(right) {
        Some(total) => Ok(total),
        None => Err(GroupOverflow::Overflow),
    }
}

#[cfg(kani)]
mod proofs {
    use super::{billed_max, checked_total};
    use crate::prices::p01::{Currency, DecimalScaled};
    use crate::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
    use crate::prices::p06::{
        ComponentRateSpec, NetworkingComponent, NetworkingFixedQuery, NetworkingResource,
        price_networking_fixed,
    };
    use inventory_core::inventory::Region;
    use inventory_fleet_core::Partition;

    const OFFER: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2026-03-01T00:00:00Z","products":{"NAT-SKU":{"sku":"NAT-SKU","attributes":{"regionCode":"us-east-1","servicecode":"AmazonNAT"}}},"terms":{"OnDemand":{"NAT-SKU":{"NAT-SKU.T1":{"sku":"NAT-SKU","offerTermCode":"T1","effectiveDate":"2025-01-01T00:00:00Z","termAttributes":{},"priceDimensions":{"NAT-SKU.T1.SharedRate":{"rateCode":"NAT-SKU.T1.SharedRate","description":"nat hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.045"}}}}}}}}"#;

    fn index() -> PriceIndex {
        ingest_offer_file(Partition::Aws, Region::parse("us-east-1").unwrap(), OFFER).unwrap()
    }

    fn spec<'a>(
        component: NetworkingComponent,
        sku: &'a str,
        service_code: &'a str,
        dimensions: &'a [(&'a str, &'a str)],
        dimension_code: &'a str,
    ) -> ComponentRateSpec<'a> {
        ComponentRateSpec {
            component,
            sku,
            service_code,
            dimensions,
            dimension_code,
            term_type: "OnDemand",
            term_attributes: &[],
            applicable_to: &[],
        }
    }

    #[kani::proof]
    #[kani::unwind(32)]
    fn shared_address_billed_once_with_adjacent_and_invalid_claims() {
        let case: u8 = kani::any();
        let claims: Vec<i128> = match case {
            0 => vec![],
            1 => vec![0],
            2 => vec![1],
            3 => vec![0, i128::MAX],
            4 => vec![i128::MAX, i128::MAX],
            5 => vec![-1, 5],
            6 => vec![5, -1],
            _ => vec![i128::MIN, i128::MAX],
        };
        let billed = billed_max(&claims);
        match case {
            0 => {
                assert_eq!(billed, 0);
                kani::cover!(case == 0, "empty claims bill zero hours");
            }
            1 => {
                assert_eq!(billed, 0);
                kani::cover!(case == 1, "zero claim bills zero");
            }
            2 => {
                assert_eq!(billed, 1);
                kani::cover!(case == 2, "single positive claim bills itself");
            }
            3 | 4 => {
                assert_eq!(billed, i128::MAX);
                kani::cover!(case == 3, "adjacent max claim dominates");
                kani::cover!(case == 4, "duplicate max claims bill once");
            }
            5 | 6 => {
                assert_eq!(billed, 5);
                kani::cover!(case == 5, "invalid negative claim never billed");
                kani::cover!(case == 6, "invalid negative claim after valid one");
            }
            _ => {
                assert_eq!(billed, i128::MAX);
                kani::cover!(case == 7, "extreme adjacent claims resolve to max");
            }
        }
        let total = checked_total(billed, billed);
        if case == 3 || case == 4 || case >= 7 {
            assert!(total.is_err());
        } else {
            assert!(total.is_ok());
        }
    }

    #[kani::proof]
    #[kani::unwind(64)]
    fn nat_one_hour_fixed_fee_boundary() {
        let index = index();
        let region = Region::parse("us-east-1").unwrap();
        let dimensions = [("regionCode", "us-east-1"), ("servicecode", "AmazonNAT")];
        let at = PriceInstant::parse("2025-06-01T00:00:00Z").unwrap();
        let specs = [
            spec(
                NetworkingComponent::PublicIpv4,
                "MISSING",
                "AmazonEC2",
                &dimensions,
                "MISSING.T1.SharedRate",
            ),
            spec(
                NetworkingComponent::NatGateway,
                "NAT-SKU",
                "AmazonNAT",
                &dimensions,
                "NAT-SKU.T1.SharedRate",
            ),
            spec(
                NetworkingComponent::VpcEndpoint,
                "MISSING",
                "AmazonVPC",
                &dimensions,
                "MISSING.T1.SharedRate",
            ),
            spec(
                NetworkingComponent::LoadBalancer,
                "MISSING",
                "AWSAppELB",
                &dimensions,
                "MISSING.T1.SharedRate",
            ),
        ];
        let query = NetworkingFixedQuery {
            partition: Partition::Aws,
            region: &region,
            currency: Currency::USD,
            at,
            components: specs,
        };
        let hour_case: u8 = kani::any();
        let hours = match hour_case {
            0 => DecimalScaled::from_scaled(0),
            1 => DecimalScaled::from_scaled(10_000_000_000),
            2 => DecimalScaled::from_scaled(20_000_000_000),
            3 => DecimalScaled::from_scaled(10_000_000_001),
            4 => DecimalScaled::from_scaled(-1),
            _ => DecimalScaled::from_scaled(i128::MAX),
        };
        let resources = [NetworkingResource {
            component: NetworkingComponent::NatGateway,
            hours,
            shared_address: Some("eipalloc-shared"),
        }];
        let priced = price_networking_fixed(&index, query, &resources, None, None);
        match hour_case {
            0 => {
                let price = priced.unwrap();
                assert_eq!(price.fixed_total().scaled_units(), 0);
                kani::cover!(hour_case == 0, "zero hours bill zero fee");
            }
            1 => {
                let price = priced.unwrap();
                assert_eq!(price.fixed_total().scaled_units(), 450_000_000);
                kani::cover!(hour_case == 1, "one nat hour bills the fixed fee");
            }
            2 => {
                let price = priced.unwrap();
                assert_eq!(price.fixed_total().scaled_units(), 900_000_000);
                kani::cover!(hour_case == 2, "two nat hours bill twice the fee");
            }
            3 => {
                assert!(priced.is_err());
                kani::cover!(hour_case == 3, "sub-scale hour remainder is inexact");
            }
            4 => {
                assert!(priced.is_err());
                kani::cover!(hour_case == 4, "negative hours are rejected");
            }
            _ => {
                assert!(priced.is_err());
                kani::cover!(hour_case == 5, "overflowing hours are rejected");
            }
        }
    }
}
