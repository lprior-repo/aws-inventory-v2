use super::quota_value::QuotaQuantity;

#[cfg(inventory_verus)]
use vstd::prelude::*;

mod decision;
#[cfg(kani)]
mod proofs;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuotaTrendDirection {
    #[cfg_attr(flux, flux::variant(QuotaTrendDirection[0]))]
    Decrease,
    #[cfg_attr(flux, flux::variant(QuotaTrendDirection[1]))]
    Unchanged,
    #[cfg_attr(flux, flux::variant(QuotaTrendDirection[2]))]
    Increase,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(direction: int, whole: int, fractional: int, scale: int))]
#[cfg_attr(flux, flux::invariant(fractional < 1_000_000 && scale == 6))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuotaNetChange {
    #[cfg_attr(flux, flux::field(QuotaTrendDirection[direction]))]
    direction: QuotaTrendDirection,
    #[cfg_attr(flux, flux::field(u128[whole]))]
    whole: u128,
    #[cfg_attr(flux, flux::field(u32[fractional]))]
    fractional: u32,
    #[cfg_attr(flux, flux::field(u8[scale]))]
    scale: u8,
}

impl QuotaNetChange {
    pub const fn direction(&self) -> QuotaTrendDirection {
        self.direction
    }

    pub const fn whole(&self) -> u128 {
        self.whole
    }

    pub const fn fractional(&self) -> u32 {
        self.fractional
    }

    pub const fn scale(&self) -> u8 {
        self.scale
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuotaTrend {
    minimum: QuotaQuantity,
    maximum: QuotaQuantity,
    net_change: Option<QuotaNetChange>,
}

impl QuotaTrend {
    pub const fn minimum(&self) -> QuotaQuantity {
        self.minimum
    }

    pub const fn maximum(&self) -> QuotaQuantity {
        self.maximum
    }

    pub const fn net_change(&self) -> Option<QuotaNetChange> {
        self.net_change
    }
}

#[cfg(inventory_verus)]
verus! {
    spec fn value(q: QuotaQuantity) -> int {
        q.repr().0 as int * decision::fractional_multiplier(q.repr().1) as int
    }

    spec fn known(samples: Seq<Option<QuotaQuantity>>, n: nat) -> Seq<QuotaQuantity>
        decreases n,
    {
        if n == 0 { Seq::empty() } else {
            let prior = known(samples, (n - 1) as nat);
            match samples[n - 1] {
                None => prior,
                Some(q) => prior.push(q),
            }
        }
    }

    spec fn extrema(rows: Seq<QuotaQuantity>, low: QuotaQuantity, high: QuotaQuantity) -> bool {
        &&& rows.contains(low)
        &&& rows.contains(high)
        &&& forall|j: int| 0 <= j < rows.len() ==>
            value(low) <= value(#[trigger] rows[j]) <= value(high)
    }

    proof fn retain_member(rows: Seq<QuotaQuantity>, member: QuotaQuantity, next: QuotaQuantity)
        requires rows.contains(member) || member == next,
        ensures rows.push(next).contains(member),
    {
        if member == next {
            assert(rows.push(next)[rows.len() as int] == member);
        } else {
            let j = choose|i: int| 0 <= i < rows.len() && rows[i] == member;
            assert(rows.push(next)[j] == member);
        }
    }

    spec fn matches_parts(q: QuotaQuantity, p: decision::DecimalParts) -> bool {
        decision::valid(p) && decision::units(p) == value(q)
    }

    spec fn accumulated(
        rows: Seq<QuotaQuantity>,
        count: usize,
        endpoints: Option<(decision::DecimalParts, decision::DecimalParts)>,
        minimum: Option<(QuotaQuantity, decision::DecimalParts)>,
        maximum: Option<(QuotaQuantity, decision::DecimalParts)>,
    ) -> bool {
        &&& rows.len() == count
        &&& if count == 0 {
            endpoints is None && minimum is None && maximum is None
        } else {
            &&& endpoints is Some && minimum is Some && maximum is Some
            &&& matches_parts(rows[0], endpoints->Some_0.0)
            &&& matches_parts(rows.last(), endpoints->Some_0.1)
            &&& matches_parts(minimum->Some_0.0, minimum->Some_0.1)
            &&& matches_parts(maximum->Some_0.0, maximum->Some_0.1)
            &&& extrema(rows, minimum->Some_0.0, maximum->Some_0.0)
        }
    }

    pub closed spec fn valid_samples(samples: Seq<Option<QuotaQuantity>>) -> bool {
        forall|i: int| 0 <= i < samples.len() && #[trigger] samples[i] is Some
            ==> samples[i]->Some_0.repr().1 <= 6
    }

    pub closed spec fn summarizes(samples: Seq<Option<QuotaQuantity>>, result: Option<QuotaTrend>) -> bool {
        let rows = known(samples, samples.len());
        match result {
            None => rows.len() == 0,
            Some(trend) => {
                &&& rows.len() > 0
                &&& extrema(rows, trend.minimum, trend.maximum)
                &&& match trend.net_change {
                    None => rows.len() == 1,
                    Some(change) => {
                        let delta = value(rows.last()) - value(rows[0]);
                        let magnitude = change.whole as int * 1000000 + change.fractional as int;
                        &&& rows.len() >= 2
                        &&& change.scale == 6 && change.fractional < 1000000
                        &&& match change.direction {
                            QuotaTrendDirection::Increase => delta > 0 && magnitude == delta,
                            QuotaTrendDirection::Decrease => delta < 0 && magnitude == -delta,
                            QuotaTrendDirection::Unchanged => delta == 0 && magnitude == 0,
                        }
                    }
                }
            }
        }
    }
}

#[cfg_attr(inventory_verus, verus_spec(result => requires
    valid_samples(samples@),
    ensures summarizes(samples@, result),
))]
pub fn summarize_quota_trend(samples: &[Option<QuotaQuantity>]) -> Option<QuotaTrend> {
    let mut endpoints = None;
    let mut minimum = None;
    let mut maximum = None;
    let mut known_count = 0_usize;

    let mut index = 0_usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            valid_samples(samples@),
            index <= samples@.len(),
            known_count <= index,
            accumulated(known(samples@, index as nat), known_count, endpoints, minimum, maximum),
        decreases samples@.len() - index,
    ))]
    while index < samples.len() {
        let row = samples.get(index)?;
        #[cfg(inventory_verus)]
        proof_decl! { let ghost prior = known(samples@, index as nat); }
        index = index.checked_add(1)?;
        let Some(sample) = row else {
            #[cfg(inventory_verus)]
            proof! { assert(known(samples@, index as nat) == prior); }
            continue;
        };
        #[cfg(inventory_verus)]
        proof! {
            assert(samples@[index - 1] == Some(*sample));
            assert(known(samples@, index as nat) == prior.push(*sample));
        }
        #[cfg(inventory_verus)]
        proof_decl! { let ghost previous = (minimum, maximum); }
        let parts = decision::decimal_parts(sample.coefficient(), sample.scale())?;
        #[cfg(inventory_verus)]
        proof! { assert(matches_parts(*sample, parts)); }
        known_count = known_count.checked_add(1)?;
        endpoints = Some(decision::update_endpoints(endpoints, parts));
        if minimum.is_none() {
            minimum = Some((*sample, parts));
            maximum = Some((*sample, parts));
        } else {
            let (_, minimum_parts) = minimum?;
            let (_, maximum_parts) = maximum?;
            if let core::cmp::Ordering::Less = decision::compare(parts, minimum_parts) {
                minimum = Some((*sample, parts));
            }
            if let core::cmp::Ordering::Greater = decision::compare(parts, maximum_parts) {
                maximum = Some((*sample, parts));
            }
        }
        #[cfg(inventory_verus)]
        proof! {
            let rows = prior.push(*sample);
            let low = minimum->Some_0.0;
            let high = maximum->Some_0.0;
            let old_low = previous.0->Some_0.0;
            let old_high = previous.1->Some_0.0;
            if prior.len() > 0 {
                assert(extrema(prior, old_low, old_high));
                assert(value(low) <= value(old_low));
                assert(value(old_high) <= value(high));
            }
            retain_member(prior, low, *sample);
            retain_member(prior, high, *sample);
            assert(value(low) <= value(*sample) <= value(high));
            assert forall|j: int| 0 <= j < rows.len() implies
                value(low) <= value(#[trigger] rows[j]) <= value(high) by {
                if j < prior.len() {
                    assert(rows[j] == prior[j]);
                    assert(value(old_low) <= value(prior[j]) <= value(old_high));
                } else {
                    assert(rows[j] == *sample);
                }
            }
            assert(accumulated(rows, known_count, endpoints, minimum, maximum));
        }
    }

    if !decision::has_observation(known_count) {
        return None;
    }

    let net_change = if decision::has_net_change(known_count) {
        let (first, last) = endpoints?;
        let (direction, magnitude) = decision::net_change(first, last)?;
        let direction = match direction {
            core::cmp::Ordering::Less => QuotaTrendDirection::Increase,
            core::cmp::Ordering::Equal => QuotaTrendDirection::Unchanged,
            core::cmp::Ordering::Greater => QuotaTrendDirection::Decrease,
        };
        Some(QuotaNetChange {
            direction,
            whole: magnitude.whole,
            fractional: magnitude.fraction,
            scale: 6,
        })
    } else {
        None
    };

    Some(QuotaTrend {
        minimum: minimum?.0,
        maximum: maximum?.0,
        net_change,
    })
}
