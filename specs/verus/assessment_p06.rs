#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/prices/p06/decision.rs"]
mod decision;
#[path = "../../crates/assessment/src/prices/p01/hourly.rs"]
mod p01_hourly;
use vstd::prelude::*;

verus! {

    fn empty_claims_bill_zero()
        ensures decision::billed_max_is(seq![], 0)
    {
        assert(decision::billed_max_is(seq![], 0));
    }

    fn single_claim_bills_itself(rate: i128)
        ensures rate >= 0 ==> decision::billed_max_is(seq![rate as int], rate as int),
                rate < 0 ==> decision::billed_max_is(seq![rate as int], 0)
    {
        if rate >= 0 {
            assert(decision::billed_max_is(seq![rate as int], rate as int));
        } else {
            assert(decision::billed_max_is(seq![rate as int], 0));
        }
    }

    fn duplicate_claims_bill_once(rate: i128)
        ensures rate >= 0 ==> decision::billed_max_is(seq![rate as int, rate as int], rate as int),
                rate < 0 ==> decision::billed_max_is(seq![rate as int, rate as int], 0)
    {
        if rate >= 0 {
            assert(decision::billed_max_is(seq![rate as int, rate as int], rate as int));
        } else {
            assert(decision::billed_max_is(seq![rate as int, rate as int], 0));
        }
    }

    fn invalid_claim_never_billed(rate: i128)
        ensures decision::billed_max_is(seq![-1int, rate as int], if rate >= 0 { rate as int } else { 0int })
    {
        if rate >= 0 {
            assert(decision::billed_max_is(seq![-1int, rate as int], rate as int));
        } else {
            assert(decision::billed_max_is(seq![-1int, rate as int], 0));
        }
    }

    fn billed_le_nonneg_sum_pair(a: int, b: int)
        ensures forall|amount: int| decision::billed_max_is(seq![a, b], amount)
            ==> amount <= decision::sum_nonneg(seq![a, b])
    {
        proof {
            reveal_with_fuel(decision::sum_nonneg_from, 3);
            let sum = decision::sum_nonneg(seq![a, b]);
            assert(sum == (if a > 0 { a } else { 0 }) + (if b > 0 { b } else { 0 }));
            assert(sum >= 0);
            assert forall|amount: int| decision::billed_max_is(seq![a, b], amount)
                implies amount <= sum by {
                if amount > 0 {
                    let index = choose|index: int| 0 <= index < 2 && seq![a, b][index] == amount;
                    if index == 0 {
                        assert(a == amount);
                        assert(a > 0);
                        assert(sum >= a);
                    } else {
                        assert(index == 1);
                        assert(b == amount);
                        assert(b > 0);
                        assert(sum >= b);
                    }
                }
            }
        }
    }

    fn absent_traffic_is_not_zero_bytes()
        ensures decision::traffic_evidence_is_absent(),
                decision::traffic_evidence_is_zero(),
                decision::traffic_evidence(None) != decision::traffic_evidence(Some(0))
    {
        reveal(decision::traffic_evidence_spec);
        assert(decision::traffic_evidence_spec(None) == decision::TrafficEvidence::Unknown);
        assert(decision::traffic_evidence_spec(Some(0)) == decision::TrafficEvidence::Bytes(0));
        assert(decision::traffic_evidence_spec(None) != decision::traffic_evidence_spec(Some(0)));
    }

    /// Production-linked bridge: the real exec `traffic_evidence` used by
    /// `price_variable` maps absent bytes to `Unknown` and never to zero-byte
    /// evidence, for every possible observed byte quantity. No bytes therefore
    /// cannot imply zero processing on the verified production core.
    fn production_absent_bytes_are_unknown_not_zero(bytes: i128)
        ensures decision::traffic_evidence(None) == decision::TrafficEvidence::Unknown,
                decision::traffic_evidence(Some(bytes)) == decision::TrafficEvidence::Bytes(bytes),
                decision::traffic_evidence(None) != decision::traffic_evidence(Some(bytes)),
    {
        reveal(decision::traffic_evidence_spec);
        assert(decision::traffic_evidence_spec(None) == decision::TrafficEvidence::Unknown);
        assert(decision::traffic_evidence_spec(Some(bytes))
            == decision::TrafficEvidence::Bytes(bytes));
        assert(decision::traffic_evidence(None) == decision::traffic_evidence_spec(None));
        assert(decision::traffic_evidence(Some(bytes)) == decision::traffic_evidence_spec(Some(bytes)));
        assert(decision::traffic_evidence(None) != decision::traffic_evidence(Some(bytes)));
    }

    /// Production-linked bridge: one NAT hour billed by `price_component`
    /// accumulates exactly the one-hour scaled quantity through the real exec
    /// `checked_total`, and the production hourly fee path bills the NAT fixed
    /// fee of 0.045 USD as 450_000_000 minor units.
    fn production_one_nat_hour_bills_fixed_fee()
        ensures decision::checked_total(0, 10_000_000_000) is Ok,
                decision::checked_total(0, 10_000_000_000)->Ok_0 == 10_000_000_000i128,
                p01_hourly::one_hour_amount(450_000_000, 10_000_000_000)
                    == Some(450_000_000i128),
    {
        let billed = decision::checked_total(0, 10_000_000_000);
        assert(billed == decision::checked_total_spec(0, 10_000_000_000));
        assert(billed is Ok);
        assert(decision::checked_total_spec(0, 10_000_000_000).is_ok());
        assert(decision::checked_total_spec(0, 10_000_000_000)->Ok_0 as int
            == decision::one_hour_scaled());
        assert(billed->Ok_0 == 10_000_000_000i128);
        assert(p01_hourly::one_hour_amount(450_000_000, 10_000_000_000)
            == p01_hourly::one_hour_amount_spec(450_000_000, 10_000_000_000));
        assert(p01_hourly::one_hour_amount_spec(450_000_000, 10_000_000_000)
            == Some(450_000_000i128));
    }

    fn one_nat_hour_fixed_fee_is_preserved()
        ensures decision::checked_total_spec(0, 10_000_000_000).is_ok(),
                decision::checked_total_spec(0, 10_000_000_000)->Ok_0 as int
                    == decision::one_hour_scaled(),
                decision::checked_total_spec(0, 10_000_000_000)->Ok_0 as int
                    <= i128::MAX as int,
                p01_hourly::one_hour_amount(450_000_000, 10_000_000_000)
                    == Some(450_000_000i128),
    {
        assert(decision::checked_total_spec(0, 10_000_000_000).is_ok());
        assert(decision::checked_total_spec(0, 10_000_000_000)->Ok_0 as int
            == decision::one_hour_scaled());
        assert(decision::checked_total_spec(0, 10_000_000_000)->Ok_0 as int
            <= i128::MAX as int);
        assert(p01_hourly::one_hour_amount(450_000_000, 10_000_000_000)
            == Some(450_000_000i128));
    }

    fn checked_total_zero_identity(x: i128)
        ensures x <= i128::MAX ==> decision::checked_total_spec(0, x).is_ok(),
                x <= i128::MAX ==> decision::checked_total_spec(0, x)->Ok_0 as int == x as int
    {
        if x <= i128::MAX {
            assert(decision::checked_total_spec(0, x).is_ok());
            assert(decision::checked_total_spec(0, x)->Ok_0 as int == x as int);
        }
    }

    fn main() {}
}
