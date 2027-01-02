use super::{
    Currency, IndexedRate, OfferListError, PriceInstant, RateKey, RateKeys, TierRange, decision,
    reserve,
};

#[cfg(inventory_verus)]
use vstd::prelude::*;

mod ordering {
    include!("intervals/ordering.rs");

    #[cfg(inventory_verus)]
    use super::sorted_begins;
    use super::tier_rank;

    #[cfg(inventory_verus)]
    verus! {
        pub(super) closed spec fn rebased_index(index: Option<usize>, base: usize) -> Option<usize> {
            match index {
                Some(k) => if base <= k { Some((k as int - base as int) as usize) } else { None },
                None => None,
            }
        }

        spec fn same_input_row(before: DatedTier, after: DatedTier, base: usize) -> bool {
            before.tier == after.tier && after.index == rebased_index(before.index, base)
                && before.starts_on.parts() == after.starts_on.parts() && date(before) == date(after)
        }

        pub(super) closed spec fn preserves_input_rows(before: Seq<DatedTier>, after: Seq<DatedTier>, base: usize) -> bool {
            before.len() == after.len() && forall|i: int| 0 <= i < before.len()
                ==> same_input_row(before[i], #[trigger] after[i], base)
        }

        pub(super) closed spec fn source_interval(
            source: Seq<DatedTier>, rates: Seq<IndexedRate>, base: usize, i: int,
        ) -> bool {
            let index = rebased_index(source[i].index, base);
            let k = index.unwrap();
            &&& index.is_some() && k < rates.len()
            &&& start_at(rates, k).parts() == source[i].starts_on.parts()
            &&& match end_at(rates, k) {
                None => clear_through(source, i, source.len() as int),
                Some(end) => exists|j: int| #[trigger] first_cutover(source, i, j, source.len() as int)
                    && end.parts() == source[j].starts_on.parts(),
            }
        }

        proof fn retain_source_intervals(source: Seq<DatedTier>, group: Seq<DatedTier>, rates: Seq<IndexedRate>, base: usize)
            requires
                preserves_input_rows(source, group, base), index_layout(group, rates, true),
                dates_exact(group, rates, group.len() as int, 0),
            ensures
                forall|i: int| 0 <= i < source.len() ==> #[trigger] source_interval(source, rates, base, i),
        {
            assert forall|i: int| 0 <= i < source.len() implies #[trigger] source_interval(source, rates, base, i) by {
                reveal(clear_through);
                let row = group[i];
                assert(same_input_row(source[i], row, base));
                let k = row.index.unwrap();
                assert(row.index.is_some() && k < rates.len() && start_at(rates, k) == row.starts_on);
                let end = end_at(rates, k);
                assert(exact_end(group, i, group.len() as int, end));
                let stop = if end.is_some() {
                    choose|j: int| #[trigger] first_cutover(group, i, j, group.len() as int)
                        && group[j].starts_on == end.unwrap()
                } else { group.len() as int };
                assert(clear_through(group, i, stop));
                assert forall|j: int| i < j < stop implies !(#[trigger] overlap(source, i, j)) by {
                    assert(same_input_row(source[j], group[j], base));
                    assert(!overlap(group, i, j));
                }
                assert(clear_through(source, i, stop));
                if end.is_some() {
                    assert(same_input_row(source[stop], group[stop], base));
                    assert(overlap(source, i, stop) == overlap(group, i, stop));
                    assert(first_cutover(source, i, stop, source.len() as int));
                    assert(end.unwrap().parts() == source[stop].starts_on.parts());
                }
            }
        }

        pub(super) closed spec fn claims_extend(before: Seq<bool>, after: Seq<bool>) -> bool {
            before.len() == after.len() && forall|k: int| 0 <= k < before.len() && before[k]
                ==> #[trigger] after[k]
        }

        pub(super) closed spec fn new_claims_have_rows(before: Seq<bool>, after: Seq<bool>, group: Seq<DatedTier>, next: int) -> bool {
            forall|k: int| 0 <= k < before.len() && !before[k] && #[trigger] after[k]
                ==> exists|i: int| 0 <= i < next && (#[trigger] group[i]).index == Some(k as usize)
        }

        spec fn prepared_prefix(
            group: Seq<DatedTier>, begins: Seq<i128>, rates: Seq<IndexedRate>,
            claimed: Seq<bool>, indexed: bool, next: int,
        ) -> bool {
            &&& (forall|i: int| 0 <= i < next ==> {
                let row = #[trigger] group[i];
                row.rank < begins.len() && begins[row.rank as int] == row.tier.begin
                    && range_valid(row.tier)
            })
            &&& (forall|i: int, j: int| 0 <= i < j < next
                ==> date(#[trigger] group[i]) <= date(#[trigger] group[j]))
            &&& (indexed ==> (
                (forall|i: int| 0 <= i < next ==> {
                    let row = #[trigger] group[i];
                    let k = row.index.unwrap();
                    row.index.is_some() && k < rates.len() && k < claimed.len()
                        && claimed[k as int] && start_at(rates, k) == row.starts_on
                        && end_at(rates, k).is_none()
                }) && (forall|i: int, j: int| 0 <= i < j < next
                    ==> (#[trigger] group[i]).index != (#[trigger] group[j]).index)
            ))
        }
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(valid => ensures
        valid ==> slots.len() == begins.len() && sorted_begins(begins@),
        valid ==> forall|r: int| 0 <= r < slots.len()
            ==> (#[trigger] slots@[r]).row.is_none() && slots@[r].extent == 0,
    ))]
    fn admit_slots(begins: &[i128], slots: &[TierSlot]) -> bool {
        if slots.len() != begins.len() {
            return false;
        }
        let mut i = 0usize;
        let mut prior = 0_i128;
        #[cfg_attr(inventory_verus, verus_spec(
            invariant
                i <= slots.len() == begins.len(),
                i > 0 ==> prior == begins@[i as int - 1],
                forall|a: int, b: int| 0 <= a < b < i
                    ==> (#[trigger] begins@[a]) < (#[trigger] begins@[b]),
                forall|r: int| 0 <= r < i ==> (#[trigger] slots@[r]).row.is_none() && slots@[r].extent == 0,
            decreases slots.len() - i,
        ))]
        while i < slots.len() {
            let (Some(&begin), Some(slot)) = (begins.get(i), slots.get(i)) else {
                return false;
            };
            if (i != 0 && prior >= begin) || slot.row.is_some() || slot.extent != 0 {
                return false;
            }
            #[cfg(inventory_verus)]
            proof! {
                assert forall|a: int, b: int| 0 <= a < b <= i
                    implies (#[trigger] begins@[a]) < (#[trigger] begins@[b]) by {
                    if b == i && a < i - 1 { assert(begins@[a] < prior); }
                }
            }
            prior = begin;
            i = i.saturating_add(1);
        }
        true
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(start => ensures
        final(claimed)@.len() == old(claimed)@.len(),
        start.is_some() ==> {
            let k = index.unwrap();
            index.is_some() && k < rates.len() && k < old(claimed)@.len()
                && !old(claimed)@[k as int]
                && final(claimed)@ == old(claimed)@.update(k as int, true)
                && start.unwrap() == start_at(rates@, k) && end_at(rates@, k).is_none()
                && start.unwrap().parts() == expected.parts()
                && start.unwrap().ordered_key() == expected.ordered_key()
        },
    ))]
    fn claim_index(
        index: Option<usize>,
        expected: PriceInstant,
        rates: &[IndexedRate],
        claimed: &mut [bool],
    ) -> Option<PriceInstant> {
        let resolved_index = index?;
        let rate = rates.get(resolved_index)?;
        let mark = claimed.get_mut(resolved_index)?;
        let start = rate.effective.dates.starts_on();
        if *mark
            || rate.effective.dates.ends_before().is_some()
            || start.date.year() != expected.date.year()
            || start.date.month() != expected.date.month()
            || start.date.day() != expected.date.day()
            || start.second != expected.second
        {
            return None;
        }
        #[cfg(inventory_verus)]
        proof! {
            super::decision::same_instant(start, expected);
            assert(start.parts() == expected.parts());
            assert(start.ordered_key() == expected.ordered_key());
        }
        *mark = true;
        Some(start)
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(row => ensures row == (DatedTier { tier: *tier, starts_on: *starts_on, index, rank: 0 })))]
    pub(super) fn input_row(
        tier: &TierRange,
        starts_on: &PriceInstant,
        index: Option<usize>,
    ) -> DatedTier {
        DatedTier {
            tier: *tier,
            starts_on: *starts_on,
            index,
            rank: 0,
        }
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(local => ensures local == rebased_index(index, base)))]
    fn rebase_index(index: Option<usize>, base: usize) -> Option<usize> {
        match index {
            Some(present_index) => present_index.checked_sub(base),
            None => None,
        }
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == range_valid(*tier)))]
    fn valid_tier(tier: &TierRange) -> bool {
        match tier.end {
            Some(end) => tier.begin >= 0 && end >= 0 && end > tier.begin,
            None => tier.begin >= 0,
        }
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(valid => ensures
        valid ==> range_valid(row.tier),
        valid && indexed ==> {
            let k = rebased_index(row.index, base).unwrap();
            rebased_index(row.index, base).is_some() && k < rates.len() && k < old(claimed)@.len()
                && !old(claimed)@[k as int] && final(claimed)@ == old(claimed)@.update(k as int, true)
                && start_at(rates@, k).parts() == row.starts_on.parts()
                && end_at(rates@, k).is_none()
        },
    ))]
    pub(super) fn admit_singleton(
        row: &DatedTier,
        rates: &[IndexedRate],
        claimed: &mut [bool],
        indexed: bool,
        base: usize,
    ) -> bool {
        if !valid_tier(&row.tier) {
            return false;
        }
        !indexed
            || claim_index(rebase_index(row.index, base), row.starts_on, rates, claimed).is_some()
    }

    #[derive(Clone, Copy)]
    pub(super) struct AdmissionContext<'a> {
        pub(super) begins: &'a [i128],
        pub(super) indexed: bool,
        pub(super) base: usize,
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(key => ensures
        final(claimed)@.len() == old(claimed)@.len(),
        key.is_some() ==> {
            let original = *old(row);
            let row = *final(row);
            let k = row.index.unwrap();
            &&& same_input_row(original, row, admission.base)
            &&& row.rank < admission.begins.len() && admission.begins@[row.rank as int] == row.tier.begin && range_valid(row.tier)
            &&& key.unwrap() == date(row) && key.unwrap() == date(original)
            &&& admission.indexed ==> (row.index.is_some() && k < rates.len() && k < old(claimed)@.len()
                && !old(claimed)@[k as int]
                && final(claimed)@ == old(claimed)@.update(k as int, true)
                && start_at(rates@, k) == row.starts_on && end_at(rates@, k).is_none())
        },
    ))]
    fn admit_row(
        row: &mut DatedTier,
        rates: &[IndexedRate],
        claimed: &mut [bool],
        admission: AdmissionContext<'_>,
    ) -> Option<i128> {
        row.rank = tier_rank(admission.begins, row.tier.begin)?;
        row.index = rebase_index(row.index, admission.base);
        if !valid_tier(&row.tier) {
            return None;
        }
        if admission.indexed {
            row.starts_on = claim_index(row.index, row.starts_on, rates, claimed)?;
        }
        Some(i128::from(date_key(row.starts_on)))
    }

    #[cfg(inventory_verus)]
    verus! {
        proof fn extend_admission(
            before: Seq<DatedTier>, group: Seq<DatedTier>, begins: Seq<i128>, rates: Seq<IndexedRate>,
            before_claims: Seq<bool>, claimed: Seq<bool>, indexed: bool, next: int,
        )
            requires
                0 <= next < group.len() == before.len(),
                prepared_prefix(before, begins, rates, before_claims, indexed, next),
                forall|i: int| 0 <= i < next ==> (#[trigger] group[i]) == before[i],
                next > 0 ==> date(before[next - 1]) <= date(group[next]),
                group[next].rank < begins.len(),
                begins[group[next].rank as int] == group[next].tier.begin,
                range_valid(group[next].tier),
                indexed ==> {
                    let row = group[next];
                    let k = row.index.unwrap();
                    row.index.is_some() && k < rates.len() && k < before_claims.len()
                        && !before_claims[k as int] && claimed == before_claims.update(k as int, true)
                        && start_at(rates, k) == row.starts_on && end_at(rates, k).is_none()
                },
            ensures prepared_prefix(group, begins, rates, claimed, indexed, next + 1),
        {
            assert forall|i: int| 0 <= i <= next implies {
                let row = #[trigger] group[i];
                row.rank < begins.len() && begins[row.rank as int] == row.tier.begin
                    && range_valid(row.tier)
            } by {
                if i < next { assert(group[i] == before[i]); }
            }
            assert forall|i: int, j: int| 0 <= i < j <= next
                implies date(#[trigger] group[i]) <= date(#[trigger] group[j]) by {
                if j == next {
                    if i < next - 1 { assert(date(before[i]) <= date(before[next - 1])); }
                } else {
                    assert(group[i] == before[i] && group[j] == before[j]);
                }
            }
            if indexed {
                let k = group[next].index.unwrap();
                assert forall|i: int| 0 <= i <= next implies {
                    let row = #[trigger] group[i];
                    let old_k = row.index.unwrap();
                    row.index.is_some() && old_k < rates.len() && old_k < claimed.len()
                        && claimed[old_k as int] && start_at(rates, old_k) == row.starts_on
                        && end_at(rates, old_k).is_none() && (i < next ==> old_k != k)
                } by {
                    if i < next {
                        assert(group[i] == before[i]);
                        assert(before_claims[before[i].index.unwrap() as int]);
                    }
                }
                assert forall|i: int, j: int| 0 <= i < j <= next
                    implies (#[trigger] group[i]).index != (#[trigger] group[j]).index by {
                    if j == next {
                        assert(group[i].index.unwrap() != k);
                    } else {
                        assert(group[i] == before[i] && group[j] == before[j]);
                    }
                }
            }
        }
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(valid => ensures
        final(group)@.len() == old(group)@.len(),
        valid ==> preserves_input_rows(old(group)@, final(group)@, admission.base),
        valid ==> prepared_prefix(final(group)@, admission.begins@, rates@, final(claimed)@, admission.indexed, final(group)@.len() as int),
        valid && admission.indexed ==> claims_extend(old(claimed)@, final(claimed)@),
        valid && admission.indexed ==> new_claims_have_rows(old(claimed)@, final(claimed)@, final(group)@, final(group)@.len() as int),
        valid && admission.indexed ==> forall|i: int| 0 <= i < final(group)@.len()
            ==> !old(claimed)@[(#[trigger] final(group)@[i]).index.unwrap() as int],
    ))]
    fn admit_rows(
        group: &mut [DatedTier],
        rates: &[IndexedRate],
        claimed: &mut [bool],
        admission: AdmissionContext<'_>,
    ) -> bool {
        let len = group.len();
        #[cfg(inventory_verus)]
        let input_rows: Ghost<Seq<DatedTier>> = verus_exec_expr!(Ghost(group@));
        #[cfg(inventory_verus)]
        let input_claims: Ghost<Seq<bool>> = verus_exec_expr!(Ghost(claimed@));
        let mut next = 0usize;
        let mut prior = 0_i128;
        #[cfg_attr(inventory_verus, verus_spec(
            invariant
                next <= len,
                group@.len() == len,
                group@.len() == input_rows@.len(),
            invariant_except_break
                next > 0 ==> prior == date(group@[next as int - 1]),
                forall|i: int| 0 <= i < next ==> same_input_row(input_rows@[i], #[trigger] group@[i], admission.base),
                forall|i: int| next <= i < len ==> (#[trigger] group@[i]) == input_rows@[i],
                prepared_prefix(group@, admission.begins@, rates@, claimed@, admission.indexed, next as int),
                admission.indexed ==> claims_extend(input_claims@, claimed@),
                admission.indexed ==> new_claims_have_rows(input_claims@, claimed@, group@, next as int),
                admission.indexed ==> forall|i: int| 0 <= i < next
                    ==> !input_claims@[(#[trigger] group@[i]).index.unwrap() as int],
            ensures
                next == len ==> preserves_input_rows(input_rows@, group@, admission.base),
                next == len ==> prepared_prefix(group@, admission.begins@, rates@, claimed@, admission.indexed, next as int),
                next == len && admission.indexed ==> claims_extend(input_claims@, claimed@),
                next == len && admission.indexed ==> new_claims_have_rows(input_claims@, claimed@, group@, next as int),
                next == len && admission.indexed ==> forall|i: int| 0 <= i < next
                    ==> !input_claims@[(#[trigger] group@[i]).index.unwrap() as int],
            decreases len - next,
        ))]
        while next < len {
            #[cfg(inventory_verus)]
            let before_rows: Ghost<Seq<DatedTier>> = verus_exec_expr!(Ghost(group@));
            #[cfg(inventory_verus)]
            let before_claims: Ghost<Seq<bool>> = verus_exec_expr!(Ghost(claimed@));
            let key = match group.get_mut(next) {
                Some(row) => admit_row(row, rates, claimed, admission),
                None => break,
            };
            #[cfg(inventory_verus)]
            proof! {
                assert(group@.len() == before_rows@.len());
                assert(group@.len() == input_rows@.len());
            }
            let Some(present_key) = key else {
                break;
            };
            if present_key < prior {
                break;
            }
            #[cfg(inventory_verus)]
            proof! {
                assert(group@ == before_rows@.update(next as int, group@[next as int]));
                assert forall|i: int| 0 <= i < next
                    implies (#[trigger] group@[i]) == before_rows@[i] by {
                    assert(i != next);
                }
                assert forall|i: int| 0 <= i <= next
                    implies same_input_row(input_rows@[i], #[trigger] group@[i], admission.base) by {
                    if i == next {
                        assert(before_rows@[i] == input_rows@[i]);
                    } else {
                        assert(group@[i] == before_rows@[i]);
                        assert(same_input_row(input_rows@[i], before_rows@[i], admission.base));
                    }
                }
                assert forall|i: int| next < i < len
                    implies (#[trigger] group@[i]) == input_rows@[i] by {
                    assert(group@[i] == before_rows@[i]);
                    assert(before_rows@[i] == input_rows@[i]);
                }
                assert(key == date(group@[next as int]));
                extend_admission(before_rows@, group@, admission.begins@, rates@,
                    before_claims@, claimed@, admission.indexed, next as int);
                if admission.indexed {
                    let k = group@[next as int].index.unwrap() as int;
                    assert(!before_claims@[k]);
                    assert(!input_claims@[k]) by {
                        if input_claims@[k] { assert(before_claims@[k]); }
                    }
                    assert forall|j: int| 0 <= j < input_claims@.len() && input_claims@[j]
                        implies #[trigger] claimed@[j] by {
                        assert(before_claims@[j]);
                    }
                    assert forall|j: int| 0 <= j < input_claims@.len() && !input_claims@[j] && #[trigger] claimed@[j]
                        implies exists|i: int| 0 <= i <= next && (#[trigger] group@[i]).index == Some(j as usize) by {
                        if j == k {
                            assert(group@[next as int].index == Some(j as usize));
                        } else {
                            assert(before_claims@[j]);
                            let i = choose|i: int| 0 <= i < next
                                && (#[trigger] before_rows@[i]).index == Some(j as usize);
                            assert(group@[i] == before_rows@[i]);
                            assert(group@[i].index == Some(j as usize));
                        }
                    }
                    assert forall|i: int| 0 <= i <= next
                        implies !input_claims@[(#[trigger] group@[i]).index.unwrap() as int] by {
                        if i < next {
                            assert(group@[i] == before_rows@[i]);
                            assert(!input_claims@[before_rows@[i].index.unwrap() as int]);
                        }
                    }
                }
            }
            prior = present_key;
            next = next.saturating_add(1);
        }
        next == len
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result != Cutover::InvalidDate,
        final(group)@.len() == old(group)@.len(),
        result == Cutover::Malformed ==> final(rates)@ == old(rates)@,
        result != Cutover::Malformed ==> preserves_input_rows(old(group)@, final(group)@, admission.base),
        result != Cutover::Malformed ==> ordered_rows(final(group)@, admission.begins.len() as int),
        result != Cutover::Malformed ==> forall|i: int| 0 <= i < final(group)@.len() ==> {
            let row = #[trigger] final(group)@[i];
            row.rank < admission.begins.len() && admission.begins@[row.rank as int] == row.tier.begin
        },
        result != Cutover::Malformed ==> index_layout(final(group)@, final(rates)@, admission.indexed),
        result != Cutover::Malformed && admission.indexed ==> claims_extend(old(claimed)@, final(claimed)@),
        result != Cutover::Malformed && admission.indexed
            ==> new_claims_have_rows(old(claimed)@, final(claimed)@, final(group)@, final(group)@.len() as int),
        result != Cutover::Malformed && admission.indexed ==> forall|i: int| 0 <= i < final(group)@.len() ==> {
            let k = (#[trigger] final(group)@[i]).index.unwrap() as int;
            0 <= k < final(claimed)@.len() && !old(claimed)@[k] && final(claimed)@[k]
        },
        frame(old(rates)@, final(rates)@, final(group)@, admission.indexed),
        final(rates)@.len() == old(rates)@.len(),
        forall|k: usize| k < old(rates)@.len() ==> start_at(final(rates)@, k) == start_at(old(rates)@, k),
        result == Cutover::Duplicate ==> exists|j: int| 0 <= j < final(group)@.len()
            && #[trigger] same_date_conflict(final(group)@, j, true),
        result == Cutover::Conflict ==> exists|j: int| 0 <= j < final(group)@.len()
            && #[trigger] same_date_conflict(final(group)@, j, false),
        result == Cutover::Done ==> disjoint_on_same_date(final(group)@, final(group)@.len() as int),
        result == Cutover::Done && admission.indexed
            ==> dates_exact(final(group)@, final(rates)@, final(group)@.len() as int, 0),
        result == Cutover::Done && admission.indexed ==> forall|i: int| 0 <= i < old(group)@.len()
            ==> #[trigger] source_interval(old(group)@, final(rates)@, admission.base, i),
        result == Cutover::Done && admission.indexed && final(group)@.len() > 0 ==> {
            let latest = date(final(group)@[final(group)@.len() - 1]);
            forall|i: int| 0 <= i < final(group)@.len() ==> {
                let row = #[trigger] final(group)@[i];
                date(row) <= latest && (date(row) == latest
                    ==> end_at(final(rates)@, row.index.unwrap()).is_none())
            }
        },
    ))]
    pub(super) fn admit_and_sweep(
        group: &mut [DatedTier],
        slots: &mut [TierSlot],
        rates: &mut [IndexedRate],
        claimed: &mut [bool],
        admission: AdmissionContext<'_>,
    ) -> Cutover {
        #[cfg(inventory_verus)]
        let input_group: Ghost<Seq<DatedTier>> = verus_exec_expr!(Ghost(group@));
        #[cfg(inventory_verus)]
        let input_rates: Ghost<Seq<IndexedRate>> = verus_exec_expr!(Ghost(rates@));
        if slots.len() > group.len()
            || !admit_slots(admission.begins, slots)
            || !admit_rows(group, rates, claimed, admission)
        {
            #[cfg(inventory_verus)]
            proof! { assert(frame(input_rates@, rates@, group@, admission.indexed)); }
            return Cutover::Malformed;
        }
        #[cfg(inventory_verus)]
        proof! {
            assert forall|i: int, j: int| 0 <= i < group.len() && 0 <= j < group.len()
                && (#[trigger] group@[i]).rank <= (#[trigger] group@[j]).rank
                implies group@[i].tier.begin <= group@[j].tier.begin by {
                let a = group@[i].rank as int;
                let b = group@[j].rank as int;
                if a < b { assert(admission.begins@[a] < admission.begins@[b]); }
            }
            assert(ordered_rows(group@, slots.len() as int));
            assert(rates@ == input_rates@);
            assert(index_layout(group@, input_rates@, admission.indexed));
            if admission.indexed {
                assert forall|i: int| 0 <= i < group.len() implies {
                    let row = #[trigger] group@[i];
                    end_at(rates@, row.index.unwrap()).is_none()
                } by {
                    assert(prepared_prefix(group@, admission.begins@, rates@, claimed@, admission.indexed, group.len() as int));
                }
                assert(dates_exact(group@, rates@, 0, 0));
            }
        }
        let result = sweep(group, slots, rates, admission.indexed);
        #[cfg(inventory_verus)]
        proof! {
            if admission.indexed && result == Cutover::Done {
                retain_source_intervals(input_group@, group@, rates@, admission.base);
            }
            assert forall|k: usize| k < input_rates@.len()
                implies #[trigger] start_at(rates@, k) == start_at(input_rates@, k) by {
                if admission.indexed && (exists|i: int| 0 <= i < group@.len()
                    && (#[trigger] group@[i]).index == Some(k))
                {
                    let i = choose|i: int| 0 <= i < group@.len()
                        && (#[trigger] group@[i]).index == Some(k);
                    assert(start_at(input_rates@, k) == group@[i].starts_on);
                    assert(start_at(rates@, k) == group@[i].starts_on);
                } else {
                    assert(rates@[k as int] == input_rates@[k as int]);
                }
            }
        }
        result
    }
}
use ordering::{Cutover, DatedTier, TierSlot};

#[cfg(test)]
mod tests;

#[cfg_attr(inventory_verus, verus_verify)]
struct FamilyRow<'a> {
    term_type: &'a str,
    identity: &'a str,
    unit: &'a str,
    currency: Currency,
    attributes: (usize, usize),
    applies_to: (usize, usize),
    tier: TierRange,
    starts_on: PriceInstant,
    index: Option<usize>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(projected => ensures
        projected.term_type@ == row.term_type@,
        projected.identity@ == row.identity@,
        projected.unit@ == row.unit@,
        projected.currency == row.currency,
        projected.attributes == (row.attributes.start, row.attributes.end),
        projected.applies_to == (row.applies_to.start, row.applies_to.end),
        projected.tier == row.tier,
        projected.starts_on.parts() == row.starts_on.parts(),
        projected.index == row.index,
    ))]
fn family_row<'a>(row: &RateKey<'a>) -> FamilyRow<'a> {
    FamilyRow {
        term_type: row.term_type,
        identity: row.identity,
        unit: row.unit,
        currency: row.currency,
        attributes: (row.attributes.start, row.attributes.end),
        applies_to: (row.applies_to.start, row.applies_to.end),
        tier: row.tier,
        starts_on: row.starts_on,
        index: row.index,
    }
}

#[cfg(inventory_verus)]
verus! {
    spec fn interval_input(row: &FamilyRow<'_>) -> DatedTier {
        DatedTier { tier: row.tier, starts_on: row.starts_on, index: row.index, rank: 0 }
    }

    spec fn canonical_unit(unit: &str) -> Seq<char> {
        if unit@ == "Hours"@ || unit@ == "hours"@ { "Hrs"@ } else { unit@ }
    }

    spec fn same_family(
        head: &FamilyRow<'_>, row: &FamilyRow<'_>, attributes: Seq<(&str, &str)>,
        applies_to: Seq<&str>,
    ) -> bool {
        head.term_type@ == row.term_type@
            && head.identity@ == row.identity@
            && canonical_unit(head.unit) == canonical_unit(row.unit)
            && head.currency == row.currency
            && matching_attributes(attributes, head.attributes, row.attributes)
            && matching_texts(applies_to, head.applies_to, row.applies_to)
    }

    spec fn valid_span(len: nat, span: (usize, usize)) -> bool {
        span.0 <= span.1 <= len
    }

    spec fn attribute_eq(left: (&str, &str), right: (&str, &str)) -> bool {
        left.0@ == right.0@ && left.1@ == right.1@
    }

    spec fn matching_attributes(items: Seq<(&str, &str)>, left: (usize, usize), right: (usize, usize)) -> bool {
        if valid_span(items.len(), left) && valid_span(items.len(), right) {
            left.1 - left.0 == right.1 - right.0
                && forall|i: int| 0 <= i < left.1 - left.0 ==> attribute_eq(
                    #[trigger] items[left.0 + i], #[trigger] items[right.0 + i],
                )
        } else {
            !valid_span(items.len(), left) && !valid_span(items.len(), right)
        }
    }

    spec fn matching_texts(items: Seq<&str>, left: (usize, usize), right: (usize, usize)) -> bool {
        if valid_span(items.len(), left) && valid_span(items.len(), right) {
            left.1 - left.0 == right.1 - right.0
                && forall|i: int| 0 <= i < left.1 - left.0
                    ==> #[trigger] items[left.0 + i]@ == #[trigger] items[right.0 + i]@
        } else {
            !valid_span(items.len(), left) && !valid_span(items.len(), right)
        }
    }

    proof fn matching_attributes_transitive(
        items: Seq<(&str, &str)>,
        left: (usize, usize),
        middle: (usize, usize),
        right: (usize, usize),
    )
        requires
            matching_attributes(items, left, middle),
            matching_attributes(items, middle, right),
        ensures matching_attributes(items, left, right),
    {
        if valid_span(items.len(), left) {
            assert(valid_span(items.len(), middle));
            assert(valid_span(items.len(), right));
            assert(left.1 - left.0 == middle.1 - middle.0);
            assert(middle.1 - middle.0 == right.1 - right.0);
            assert forall|i: int| 0 <= i < left.1 - left.0
                implies attribute_eq(#[trigger] items[left.0 + i], #[trigger] items[right.0 + i]) by {
                assert(attribute_eq(items[left.0 + i], items[middle.0 + i]));
                assert(attribute_eq(items[middle.0 + i], items[right.0 + i]));
            }
        } else {
            assert(!valid_span(items.len(), middle));
            assert(!valid_span(items.len(), right));
        }
    }

    proof fn matching_texts_transitive(
        items: Seq<&str>,
        left: (usize, usize),
        middle: (usize, usize),
        right: (usize, usize),
    )
        requires
            matching_texts(items, left, middle),
            matching_texts(items, middle, right),
        ensures matching_texts(items, left, right),
    {
        if valid_span(items.len(), left) {
            assert(valid_span(items.len(), middle));
            assert(valid_span(items.len(), right));
            assert(left.1 - left.0 == middle.1 - middle.0);
            assert(middle.1 - middle.0 == right.1 - right.0);
            assert forall|i: int| 0 <= i < left.1 - left.0
                implies #[trigger] items[left.0 + i]@ == #[trigger] items[right.0 + i]@ by {
                assert(items[left.0 + i]@ == items[middle.0 + i]@);
                assert(items[middle.0 + i]@ == items[right.0 + i]@);
            }
        } else {
            assert(!valid_span(items.len(), middle));
            assert(!valid_span(items.len(), right));
        }
    }

    proof fn same_family_transitive(
        head: &FamilyRow<'_>,
        middle: &FamilyRow<'_>,
        row: &FamilyRow<'_>,
        attributes: Seq<(&str, &str)>,
        applies_to: Seq<&str>,
    )
        requires
            same_family(head, middle, attributes, applies_to),
            same_family(middle, row, attributes, applies_to),
        ensures same_family(head, row, attributes, applies_to),
    {
        assert(head.term_type@ == row.term_type@);
        assert(head.identity@ == row.identity@);
        assert(canonical_unit(head.unit) == canonical_unit(row.unit));
        assert(head.currency == row.currency);
        matching_attributes_transitive(attributes, head.attributes, middle.attributes, row.attributes);
        matching_texts_transitive(applies_to, head.applies_to, middle.applies_to, row.applies_to);
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(equal => ensures
    equal == matching_attributes(items@, left, right),
))]
fn equal_attributes(items: &[(&str, &str)], left: (usize, usize), right: (usize, usize)) -> bool {
    if left.0 == right.0 && left.1 == right.1 {
        return true;
    }
    if left.0 > left.1 || left.1 > items.len() {
        return right.0 > right.1 || right.1 > items.len();
    }
    let len = left.1.saturating_sub(left.0);
    if right.0 > right.1 || right.1 > items.len() || right.1.saturating_sub(right.0) != len {
        return false;
    }
    let mut i = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            valid_span(items@.len(), left), valid_span(items@.len(), right),
            i <= len == left.1 - left.0 == right.1 - right.0,
            forall|j: int| 0 <= j < i ==> attribute_eq(
                #[trigger] items@[left.0 + j], #[trigger] items@[right.0 + j],
            ),
        decreases len - i,
    ))]
    while i < len {
        let (Some(&a), Some(&b)) = (
            items.get(left.0.saturating_add(i)),
            items.get(right.0.saturating_add(i)),
        ) else {
            return false;
        };
        if a.0 != b.0 || a.1 != b.1 {
            #[cfg(inventory_verus)]
            proof! {
                assert(!attribute_eq(items@[left.0 + i as int], items@[right.0 + i as int]));
                assert(!matching_attributes(items@, left, right));
            }
            return false;
        }
        #[cfg(inventory_verus)]
        proof! {
            assert forall|j: int| 0 <= j <= i implies attribute_eq(
                #[trigger] items@[left.0 + j], #[trigger] items@[right.0 + j],
            ) by {
                if j == i { assert(attribute_eq(a, b)); }
            }
        }
        i = i.saturating_add(1);
    }
    true
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(equal => ensures
    equal == matching_texts(items@, left, right),
))]
fn equal_texts(items: &[&str], left: (usize, usize), right: (usize, usize)) -> bool {
    if left.0 == right.0 && left.1 == right.1 {
        return true;
    }
    if left.0 > left.1 || left.1 > items.len() {
        return right.0 > right.1 || right.1 > items.len();
    }
    let len = left.1.saturating_sub(left.0);
    if right.0 > right.1 || right.1 > items.len() || right.1.saturating_sub(right.0) != len {
        return false;
    }
    let mut i = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            valid_span(items@.len(), left), valid_span(items@.len(), right),
            i <= len == left.1 - left.0 == right.1 - right.0,
            forall|j: int| 0 <= j < i
                ==> #[trigger] items@[left.0 + j]@ == #[trigger] items@[right.0 + j]@,
        decreases len - i,
    ))]
    while i < len {
        let (Some(a), Some(b)) = (
            items.get(left.0.saturating_add(i)),
            items.get(right.0.saturating_add(i)),
        ) else {
            return false;
        };
        if a != b {
            #[cfg(inventory_verus)]
            proof! {
                assert(items@[left.0 + i as int]@ != items@[right.0 + i as int]@);
                assert(!matching_texts(items@, left, right));
            }
            return false;
        }
        #[cfg(inventory_verus)]
        proof! {
            assert forall|j: int| 0 <= j <= i
                implies #[trigger] items@[left.0 + j]@ == #[trigger] items@[right.0 + j]@ by {
                if j == i { assert(a@ == b@); }
            }
        }
        i = i.saturating_add(1);
    }
    true
}

#[cfg_attr(inventory_verus, verus_verify)]
struct FamilyMember<'h, 'a> {
    head: &'h FamilyRow<'a>,
    row: &'h FamilyRow<'a>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(member => ensures
    member == if same_family(head, row, attributes@, applies_to@) {
        Some(FamilyMember { head, row })
    } else { None },
))]
fn family_member<'h, 'a>(
    head: &'h FamilyRow<'a>,
    row: &'h FamilyRow<'a>,
    attributes: &[(&str, &str)],
    applies_to: &[&str],
) -> Option<FamilyMember<'h, 'a>> {
    if !(head.term_type == row.term_type
        && head.identity == row.identity
        && family_unit(head.unit) == family_unit(row.unit)
        && head.currency.same_code(row.currency))
    {
        #[cfg(inventory_verus)]
        proof! {
            assert(!same_family(head, row, attributes@, applies_to@));
        }
        return None;
    }
    let same_attributes = equal_attributes(attributes, head.attributes, row.attributes);
    let same_applicability = equal_texts(applies_to, head.applies_to, row.applies_to);
    #[cfg(inventory_verus)]
    proof! {
        assert(same_attributes == matching_attributes(attributes@, head.attributes, row.attributes));
        assert(same_applicability == matching_texts(applies_to@, head.applies_to, row.applies_to));
    }
    if same_attributes && same_applicability {
        Some(FamilyMember { head, row })
    } else {
        None
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(_ =>
    requires same_family(member.head, member.row, _attributes@, _applies_to@),
    ensures final(rows)@ == (if old(rows)@.len() == 0 {
        old(rows)@.push(interval_input(member.head))
    } else {
        old(rows)@
    }).push(interval_input(member.row)),
))]
fn append_family_member(
    rows: &mut Vec<DatedTier>,
    member: FamilyMember<'_, '_>,
    _attributes: &[(&str, &str)],
    _applies_to: &[&str],
) {
    if rows.is_empty() {
        let head = member.head;
        decision::append_exact(
            rows,
            ordering::input_row(&head.tier, &head.starts_on, head.index),
        );
    }
    let row = member.row;
    decision::append_exact(
        rows,
        ordering::input_row(&row.tier, &row.starts_on, row.index),
    );
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(key => ensures key@ == canonical_unit(unit)))]
fn family_unit(unit: &str) -> &str {
    if unit == "Hours" || unit == "hours" {
        "Hrs"
    } else {
        unit
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
fn compare_text(left: &str, right: &str) -> std::cmp::Ordering {
    let left_bytes = left.as_bytes();
    let right_bytes = right.as_bytes();
    let common = left_bytes.len().min(right_bytes.len());
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant index <= common,
        decreases common - index,
    ))]
    while index < common {
        let order = match (left_bytes.get(index), right_bytes.get(index)) {
            (Some(present_left), Some(present_right)) => present_left.cmp(present_right),
            _ => break,
        };
        if order != std::cmp::Ordering::Equal {
            return order;
        }
        index = index.saturating_add(1);
    }
    left_bytes.len().cmp(&right_bytes.len())
}

#[cfg_attr(inventory_verus, verus_verify)]
fn compare_attribute_ranges(
    items: &[(&str, &str)],
    left: std::ops::Range<usize>,
    right: std::ops::Range<usize>,
) -> std::cmp::Ordering {
    let (inner_left, inner_right) = match (items.get(left), items.get(right)) {
        (None, None) => return std::cmp::Ordering::Equal,
        (None, Some(_)) => return std::cmp::Ordering::Less,
        (Some(_), None) => return std::cmp::Ordering::Greater,
        (Some(present_left), Some(present_right)) => (present_left, present_right),
    };
    let common = inner_left.len().min(inner_right.len());
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant index <= common,
        decreases common - index,
    ))]
    while index < common {
        let (Some((left_key, left_value)), Some((right_key, right_value))) =
            (inner_left.get(index), inner_right.get(index))
        else {
            break;
        };
        let order = compare_text(left_key, right_key);
        if order != std::cmp::Ordering::Equal {
            return order;
        }
        let next_order = compare_text(left_value, right_value);
        if next_order != std::cmp::Ordering::Equal {
            return next_order;
        }
        index = index.saturating_add(1);
    }
    inner_left.len().cmp(&inner_right.len())
}

#[cfg_attr(inventory_verus, verus_verify)]
fn compare_text_ranges(
    items: &[&str],
    left: std::ops::Range<usize>,
    right: std::ops::Range<usize>,
) -> std::cmp::Ordering {
    let (inner_left, inner_right) = match (items.get(left), items.get(right)) {
        (None, None) => return std::cmp::Ordering::Equal,
        (None, Some(_)) => return std::cmp::Ordering::Less,
        (Some(_), None) => return std::cmp::Ordering::Greater,
        (Some(present_left), Some(present_right)) => (present_left, present_right),
    };
    let common = inner_left.len().min(inner_right.len());
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant index <= common,
        decreases common - index,
    ))]
    while index < common {
        let (Some(present_left), Some(present_right)) =
            (inner_left.get(index), inner_right.get(index))
        else {
            break;
        };
        if present_left != present_right {
            return compare_text(present_left, present_right);
        }
        index = index.saturating_add(1);
    }
    inner_left.len().cmp(&inner_right.len())
}

#[cfg_attr(inventory_verus, verus_verify)]
fn compare_family_rows(
    left: &RateKey<'_>,
    right: &RateKey<'_>,
    attributes: &[(&str, &str)],
    applies_to: &[&str],
) -> std::cmp::Ordering {
    let order = compare_text(left.term_type, right.term_type);
    if order != std::cmp::Ordering::Equal {
        return order;
    }
    let next_order = compare_text(left.identity, right.identity);
    if next_order != std::cmp::Ordering::Equal {
        return next_order;
    }
    let unit_order = compare_text(family_unit(left.unit), family_unit(right.unit));
    if unit_order != std::cmp::Ordering::Equal {
        return unit_order;
    }
    let pending_order = left.currency.code().cmp(&right.currency.code());
    if pending_order != std::cmp::Ordering::Equal {
        return pending_order;
    }
    let tiebreak_order = compare_attribute_ranges(
        attributes,
        left.attributes.clone(),
        right.attributes.clone(),
    );
    if tiebreak_order != std::cmp::Ordering::Equal {
        return tiebreak_order;
    }
    let comparison_order = compare_text_ranges(
        applies_to,
        left.applies_to.clone(),
        right.applies_to.clone(),
    );
    if comparison_order != std::cmp::Ordering::Equal {
        return comparison_order;
    }
    let cmp_decision = decision::date_key(left.starts_on).cmp(&decision::date_key(right.starts_on));
    if cmp_decision != std::cmp::Ordering::Equal {
        return cmp_decision;
    }
    left.tier.cmp(&right.tier)
}

#[cfg(inventory_verus)]
verus! {
    use vstd::multiset::Multiset;

    proof fn swapped_multiset_preserves_counts<'a>(original: Multiset<RateKey<'a>>, x: RateKey<'a>, y: RateKey<'a>)
        requires original.count(x) > 0,
        ensures original.insert(y).remove(x).insert(x).remove(y) =~= original,
    {
        let inserted_y = original.insert(y);
        let removed_x = inserted_y.remove(x);
        let inserted_x = removed_x.insert(x);
        let swapped = inserted_x.remove(y);
        broadcast use vstd::multiset::group_multiset_axioms;
        broadcast use vstd::multiset::group_multiset_properties;
        assert forall|value: RateKey<'a>|
            swapped.count(value) == original.count(value) by {
            if x == y {
                if value == x {
                    assert(inserted_y.count(value) == original.count(value) + 1);
                    assert(removed_x.count(value) == inserted_y.count(value) - 1);
                    assert(inserted_x.count(value) == removed_x.count(value) + 1);
                    assert(swapped.count(value) == inserted_x.count(value) - 1);
                } else {
                    assert(inserted_y.count(value) == original.count(value));
                    assert(removed_x.count(value) == inserted_y.count(value));
                    assert(inserted_x.count(value) == removed_x.count(value));
                    assert(swapped.count(value) == inserted_x.count(value));
                }
            } else if value == x {
                assert(inserted_y.count(value) == original.count(value));
                assert(removed_x.count(value) == inserted_y.count(value) - 1);
                assert(inserted_x.count(value) == removed_x.count(value) + 1);
                assert(swapped.count(value) == inserted_x.count(value));
            } else if value == y {
                assert(inserted_y.count(value) == original.count(value) + 1);
                assert(removed_x.count(value) == inserted_y.count(value));
                assert(inserted_x.count(value) == removed_x.count(value));
                assert(swapped.count(value) == inserted_x.count(value) - 1);
            } else {
                assert(inserted_y.count(value) == original.count(value));
                assert(removed_x.count(value) == inserted_y.count(value));
                assert(inserted_x.count(value) == removed_x.count(value));
                assert(swapped.count(value) == inserted_x.count(value));
            }
        }
    }

    proof fn swapped_rows_preserve_multiset<'a>(before: Seq<RateKey<'a>>, left: int, right: int)
        requires
            0 <= left < right < before.len(),
        ensures
            before.update(left, before[right]).update(right, before[left]).to_multiset()
                =~= before.to_multiset(),
    {
        let left_value = before[left];
        let right_value = before[right];
        let once = before.update(left, right_value);
        let twice = once.update(right, left_value);
        vstd::seq_lib::to_multiset_update(before, left, right_value);
        vstd::seq_lib::to_multiset_update(once, right, left_value);
        vstd::seq_lib::to_multiset_contains(before, left_value);
        assert(before.contains(left_value));
        assert(before.to_multiset().count(left_value) > 0);
        swapped_multiset_preserves_counts(before.to_multiset(), left_value, right_value);
        assert(twice.to_multiset() =~= before.to_multiset());
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(_ =>
    requires left < rows.len() && right < rows.len(),
    ensures
        final(rows)@.len() == old(rows)@.len(),
        final(rows)@[left as int] == old(rows)@[right as int],
        final(rows)@[right as int] == old(rows)@[left as int],
        forall|i: int| 0 <= i < old(rows)@.len() && i != left && i != right
            ==> final(rows)@[i] == old(rows)@[i],
        final(rows)@.to_multiset() =~= old(rows)@.to_multiset(),
))]
fn swap_family_rows(rows: &mut [RateKey<'_>], left: usize, right: usize) {
    if left < right {
        let (before_right, at_right) = rows.split_at_mut(right);
        #[cfg(inventory_verus)]
        proof! {
            let before = old(rows)@;
            assert(before_right@ == before.subrange(0, right as int));
            assert(at_right@ == before.subrange(right as int, before.len() as int));
        }
        let (Some(left_row), Some(right_row)) = (before_right.get_mut(left), at_right.get_mut(0))
        else {
            return;
        };
        std::mem::swap(left_row, right_row);
        #[cfg(inventory_verus)]
        proof! {
            let before = old(rows)@;
            let after = final(rows)@;
            let left_value = before[left as int];
            let right_value = before[right as int];
            assert(*final(left_row) == before[right as int]);
            assert(*final(right_row) == before[left as int]);
            assert(after =~= before.update(left as int, right_value).update(right as int, left_value));
            swapped_rows_preserve_multiset(before, left as int, right as int);
        }
    } else if right < left {
        let (before_left, at_left) = rows.split_at_mut(left);
        #[cfg(inventory_verus)]
        proof! {
            let before = old(rows)@;
            assert(before_left@ == before.subrange(0, left as int));
            assert(at_left@ == before.subrange(left as int, before.len() as int));
        }
        let (Some(right_row), Some(left_row)) = (before_left.get_mut(right), at_left.get_mut(0))
        else {
            return;
        };
        std::mem::swap(left_row, right_row);
        #[cfg(inventory_verus)]
        proof! {
            let before = old(rows)@;
            let after = final(rows)@;
            let left_value = before[left as int];
            let right_value = before[right as int];
            assert(*final(left_row) == before[right as int]);
            assert(*final(right_row) == before[left as int]);
            assert(after =~= before.update(right as int, left_value).update(left as int, right_value));
            assert(before.update(right as int, left_value).update(left as int, right_value)
                =~= before.update(left as int, right_value).update(right as int, left_value));
            swapped_rows_preserve_multiset(before, right as int, left as int);
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
fn larger_family_child(
    rows: &[RateKey<'_>],
    child: usize,
    right: usize,
    length: usize,
    attributes: &[(&str, &str)],
    applies_to: &[&str],
) -> Option<usize> {
    let left_row = rows.get(child)?;
    if right >= length {
        return Some(child);
    }
    let right_row = rows.get(right)?;
    Some(
        if compare_family_rows(left_row, right_row, attributes, applies_to)
            == std::cmp::Ordering::Less
        {
            right
        } else {
            child
        },
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(_ =>
    requires root < length && length <= rows.len(),
    ensures
        final(rows)@.len() == old(rows)@.len(),
        final(rows)@.to_multiset() =~= old(rows)@.to_multiset(),
))]
fn sift_family_rows(
    rows: &mut [RateKey<'_>],
    mut root: usize,
    length: usize,
    attributes: &[(&str, &str)],
    applies_to: &[&str],
) {
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            root < length,
            length <= rows.len(),
            rows@.len() == old(rows)@.len(),
            rows@.to_multiset() =~= old(rows)@.to_multiset(),
        decreases length - root,
    ))]
    while root < length / 2 {
        let child = root.saturating_mul(2).saturating_add(1);
        let right = child.saturating_add(1);
        let Some(larger_child) =
            larger_family_child(rows, child, right, length, attributes, applies_to)
        else {
            return;
        };
        let (Some(parent_row), Some(child_row)) = (rows.get(root), rows.get(larger_child)) else {
            return;
        };
        if compare_family_rows(parent_row, child_row, attributes, applies_to)
            != std::cmp::Ordering::Less
        {
            break;
        }
        swap_family_rows(rows, root, larger_child);
        root = larger_child;
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(_ =>
    ensures
        final(rows)@.len() == old(rows)@.len(),
        final(rows)@.to_multiset() =~= old(rows)@.to_multiset(),
))]
fn sort_family_rows(rows: &mut [RateKey<'_>], attributes: &[(&str, &str)], applies_to: &[&str]) {
    let len = rows.len();
    let mut root = len / 2;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            root <= rows.len() / 2,
            root == 0 || root < len,
            len == rows.len(),
            rows@.len() == old(rows)@.len(),
            rows@.to_multiset() =~= old(rows)@.to_multiset(),
        decreases root,
    ))]
    while root > 0 {
        root = root.saturating_sub(1);
        #[cfg(inventory_verus)]
        proof! { assert(root < len); }
        sift_family_rows(rows, root, len, attributes, applies_to);
    }
    let mut end = len;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            end <= rows.len(),
            rows@.len() == old(rows)@.len(),
            rows@.to_multiset() =~= old(rows)@.to_multiset(),

        decreases end,
    ))]
    while end > 1 {
        end = end.saturating_sub(1);
        swap_family_rows(rows, 0, end);
        sift_family_rows(rows, 0, end, attributes, applies_to);
    }
}

fn assign_singleton(
    row: &DatedTier,
    rates: Option<&[IndexedRate]>,
    claimed: &mut [bool],
    base: usize,
) -> Result<(), OfferListError> {
    let (inner_rates, indexed): (&[IndexedRate], bool) = match rates {
        Some(present_rates) => (present_rates, true),
        None => (&[], false),
    };
    ordering::admit_singleton(row, inner_rates, claimed, indexed, base)
        .then_some(())
        .ok_or(OfferListError::Malformed)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(complete => ensures
    complete == (forall|k: int| 0 <= k < claimed.len() ==> #[trigger] claimed@[k]),
))]
fn all_claimed(claimed: &[bool]) -> bool {
    let mut k = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant k <= claimed.len(), forall|i: int| 0 <= i < k ==> #[trigger] claimed@[i],
        decreases claimed.len() - k,
    ))]
    while k < claimed.len() {
        let Some(&seen) = claimed.get(k) else {
            return false;
        };
        if !seen {
            #[cfg(inventory_verus)]
            proof! { assert(!claimed@[k as int]); }
            return false;
        }
        k = k.saturating_add(1);
    }
    true
}

fn split_inner_rates(
    rates: Option<&mut [IndexedRate]>,
    rows_len: usize,
) -> Result<(Option<&mut [IndexedRate]>, usize), OfferListError> {
    let Some(present_rates) = rates else {
        return Ok((None, 0));
    };
    let base = present_rates
        .len()
        .checked_sub(rows_len)
        .ok_or(OfferListError::Malformed)?;
    let inner = present_rates
        .get_mut(base..)
        .ok_or(OfferListError::Malformed)?;
    Ok((Some(inner), base))
}

impl<'a> RateKeys<'a> {
    pub(super) fn assign_interval_ends(
        &mut self,
        rates: Option<&mut [IndexedRate]>,
    ) -> Result<(), OfferListError> {
        let (mut inner_rates, base) = split_inner_rates(rates, self.rows.len())?;
        match self.rows.as_slice() {
            [] => return Ok(()),
            [row] => {
                let inner_row = ordering::input_row(&row.tier, &row.starts_on, row.index);
                return assign_singleton(&inner_row, inner_rates.as_deref(), &mut [false], base);
            }
            _ => {}
        }
        let attributes = &self.attributes;
        sort_family_rows(&mut self.rows, attributes, &self.applies_to);
        let mut rows = self.rows.iter();
        let Some(first) = rows.next() else {
            return Ok(());
        };
        let mut head = family_row(first);
        let mut scratch = SweepScratch::default();
        if let Some(present_rates) = inner_rates.as_deref() {
            reserve(&mut scratch.claimed, present_rates.len())?;
            scratch.claimed.resize(present_rates.len(), false);
        }
        for row in rows {
            let inner_row = family_row(row);
            let Some(member) = family_member(&head, &inner_row, attributes, &self.applies_to)
            else {
                scratch.assign_group(&head, inner_rates.as_deref_mut(), base)?;
                head = inner_row;
                continue;
            };
            let count = if scratch.dated.is_empty() { 2 } else { 1 };
            reserve(&mut scratch.dated, count)?;
            append_family_member(&mut scratch.dated, member, attributes, &self.applies_to);
        }
        scratch.assign_group(&head, inner_rates, base)?;
        all_claimed(&scratch.claimed)
            .then_some(())
            .ok_or(OfferListError::Malformed)
    }
}

#[derive(Default)]
struct SweepScratch {
    begins: Vec<i128>,
    dated: Vec<DatedTier>,
    slots: Vec<TierSlot>,
    claimed: Vec<bool>,
}

impl SweepScratch {
    fn assign_group(
        &mut self,
        head: &FamilyRow<'_>,
        rates: Option<&mut [IndexedRate]>,
        base: usize,
    ) -> Result<(), OfferListError> {
        if self.dated.is_empty() {
            let row = ordering::input_row(&head.tier, &head.starts_on, head.index);
            return assign_singleton(&row, rates.as_deref(), &mut self.claimed, base);
        }
        self.begins.clear();
        reserve(&mut self.begins, self.dated.len())?;
        self.begins
            .extend(self.dated.iter().map(|row| row.tier.begin));
        self.begins.sort_unstable();
        self.begins.dedup();
        self.slots.clear();
        reserve(&mut self.slots, self.begins.len())?;
        self.slots.resize(
            self.begins.len(),
            TierSlot {
                row: None,
                extent: 0,
            },
        );
        let (inner_rates, indexed): (&mut [IndexedRate], bool) = match rates {
            Some(present_rates) => (present_rates, true),
            None => (&mut [], false),
        };
        match ordering::admit_and_sweep(
            &mut self.dated,
            &mut self.slots,
            inner_rates,
            &mut self.claimed,
            ordering::AdmissionContext {
                begins: &self.begins,
                indexed,
                base,
            },
        ) {
            Cutover::Done => {
                self.dated.clear();
                Ok(())
            }
            Cutover::Duplicate => Err(OfferListError::DuplicateRate),
            Cutover::Conflict => Err(OfferListError::InvalidRange),
            Cutover::InvalidDate => Err(OfferListError::InvalidEffectiveDate),
            Cutover::Malformed => Err(OfferListError::Malformed),
        }
    }
}

#[cfg(inventory_verus)]
verus! {
    spec fn sorted_begins(begins: Seq<i128>) -> bool {
        forall|i: int, j: int| 0 <= i < j < begins.len() ==> (#[trigger] begins[i]) < (#[trigger] begins[j])
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(rank =>
    ensures
        rank.is_some() ==> rank.unwrap() < begins.len() && begins@[rank.unwrap() as int] == begin,
        sorted_begins(begins@) && rank.is_none() ==> forall|i: int| 0 <= i < begins.len()
            ==> (#[trigger] begins@[i]) != begin,
))]
fn tier_rank(begins: &[i128], begin: i128) -> Option<usize> {
    let mut low = 0usize;
    let mut high = begins.len();
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            low <= high <= begins.len(),
            sorted_begins(begins@) ==> forall|i: int| 0 <= i < begins.len() && (i < low || high <= i)
                ==> (#[trigger] begins@[i]) != begin,
        decreases high - low,
    ))]
    while low < high {
        let middle = ordering::middle(low, high);
        let &candidate = begins.get(middle)?;
        if candidate == begin {
            return Some(middle);
        }
        if candidate < begin {
            #[cfg(inventory_verus)]
            proof! {
                if sorted_begins(begins@) {
                    assert forall|i: int| low <= i <= middle implies (#[trigger] begins@[i]) != begin by {
                        if i < middle { assert(begins@[i] < candidate); }
                    }
                }
            }
            low = middle.saturating_add(1);
        } else {
            #[cfg(inventory_verus)]
            proof! {
                if sorted_begins(begins@) {
                    assert forall|i: int| middle <= i < high implies (#[trigger] begins@[i]) != begin by {
                        if middle < i { assert(candidate < begins@[i]); }
                    }
                }
            }
            high = middle;
        }
    }
    None
}
