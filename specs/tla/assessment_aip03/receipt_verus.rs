#![feature(proc_macro_hygiene)]

// Link the actual AIP03 numeric implementation; this file does not define a
// second rate, currency, publication-date, dimension, or unit classifier.
#[path = "../../../crates/assessment/src/prices/p03/decision/numeric.rs"]
mod p03_numeric;
use vstd::prelude::*;

verus! {
    pub struct Receipt {
        published: bool,
        units: i128,
        currency: u8,
        source: u8,
        error: u8,
    }

    proof fn exact_weighted_amount(
        amount: Option<(i128, i128)>,
        expected_amount: i128,
        product: int,
    )
        requires
            amount is Some,
            amount->Some_0.0 as int * 10000000000int + amount->Some_0.1 as int == product,
            0 <= amount->Some_0.1 < 10000000000int,
            product == expected_amount as int * 10000000000int,
            expected_amount >= 0,
        ensures
            amount == Some((expected_amount, 0)),
    {
        let (actual_amount, actual_remainder) = match amount {
            Some(parts) => parts,
            None => (0, 0),
        };
        assert(actual_amount as int * 10000000000int + actual_remainder as int == product);
        assert(0 <= actual_remainder < 10000000000int);
        assert(actual_amount == expected_amount);
        assert(actual_remainder == 0);
        assert(amount == Some((expected_amount, 0)));
    }

    // Consuming boundary: an absent or inexact production result can never
    // publish a total or source.  Selection errors remain inputs to TLC; this
    // function only enforces the publication boundary.
    fn publish_amount(
        amount: Option<(i128, i128)>,
        currency: u8,
        source: u8,
    ) -> (r: Receipt)
        requires
            currency <= 1,
            source <= 1,
            amount is Some ==> (
                amount->Some_0.0 >= 0
                && 0 <= amount->Some_0.1
                && amount->Some_0.1 < 10000000000
            ),
        ensures
            r.published ==> (amount is Some && amount->Some_0.1 == 0),
            (amount is Some && amount->Some_0.1 == 0) ==> r.published,
            amount is None ==> !r.published,
            (amount is Some && amount->Some_0.1 != 0) ==> !r.published,
            r.published ==> (r.units == amount->Some_0.0 && r.currency == currency && r.source == source),
            !r.published ==> (r.units == 0 && r.currency == 2 && r.source == 2),
            r.published ==> r.error == 0,
            !r.published ==> r.error == 1,
    {
        match amount {
            Some((units, remainder)) => {
                if remainder == 0 {
                    Receipt { published: true, units, currency, source, error: 0 }
                } else {
                    Receipt { published: false, units: 0, currency: 2, source: 2, error: 1 }
                }
            }
            None => Receipt { published: false, units: 0, currency: 2, source: 2, error: 1 },
        }
    }

    // Verified production-linked exact path.
    fn exact_weighted_amount_is_publishable() {
        let amount = p03_numeric::weighted_amount(1_000_000_000i128, 10_000_000_000i128);
        assert(p03_numeric::weighted_amount_fits(1_000_000_000i128, 10_000_000_000i128)) by (compute);
        assert(amount is Some);
        proof {
            assert(amount->Some_0.0 as int * 10000000000int + amount->Some_0.1 as int
                == 1_000_000_000i128 as int * 10_000_000_000i128 as int);
            assert(0 <= amount->Some_0.1 < 10000000000int);
            exact_weighted_amount(
                amount,
                1_000_000_000,
                1_000_000_000i128 as int * 10_000_000_000i128 as int,
            );
        }
        assert(amount == Some((1_000_000_000i128, 0i128)));
        let receipt = publish_amount(amount, 0, 0);
        assert(receipt.published);
        assert(receipt.units == 1_000_000_000i128);
        assert(receipt.currency == 0);
        assert(receipt.source == 0);
    }

    // Verified production-linked fail-closed path.
    fn negative_weighted_amount_is_rejected() {
        let amount = p03_numeric::weighted_amount(-1i128, 1i128);
        assert(amount is None);
        let receipt = publish_amount(amount, 0, 0);
        assert(!receipt.published);
        assert(receipt.units == 0);
        assert(receipt.currency == 2);
        assert(receipt.source == 2);
    }
}

// Native-only output adapter, separate from the verified proof above; the
// verified functions have no calls into it. It executes the same production
// weighted_amount and the same verified publication boundary, so the runtime
// receipt cannot diverge from the proved decision.
fn main() {
    let cases = [
        ("exact-usd", 1_000_000_000i128, 10_000_000_000i128, 0u8, 0u8),
        ("exact-eur", 1_000_000_000i128, 10_000_000_000i128, 1u8, 0u8),
        ("inexact", 1_000_000_001i128, 1i128, 0u8, 0u8),
        ("negative", -1i128, 1i128, 0u8, 0u8),
        ("overflow", i128::MAX, 2i128, 0u8, 0u8),
    ];
    for (label, rate, quantity, currency, source) in cases {
        let amount = p03_numeric::weighted_amount(rate, quantity);
        let receipt = publish_amount(amount, currency, source);
        println!(
            "AIP03_RECEIPT={label},{},{},{},{},{}",
            receipt.published, receipt.units, receipt.currency, receipt.source, receipt.error
        );
    }
    let first = publish_amount(
        p03_numeric::weighted_amount(1_000_000_000i128, 10_000_000_000i128),
        0,
        0,
    );
    let rejected = publish_amount(None, 0, 0);
    let recovered = publish_amount(
        p03_numeric::weighted_amount(1_000_000_000i128, 10_000_000_000i128),
        1,
        0,
    );
    println!(
        "AIP03_REPLAY={},{},{},{},{},{},{},{}",
        first.published, rejected.published, rejected.currency, rejected.source,
        recovered.published, recovered.units, recovered.currency, recovered.source
    );
}
