use super::decision;
use super::{CollectionMode, KindDelta, Presence};

fn presence_from(tag: u8, count: u32) -> Option<Presence> {
    match tag % 6 {
        0 => None,
        1 => Some(Presence::Absent),
        2 => Some(Presence::Present(count)),
        3 => Some(Presence::Unsupported),
        4 => Some(Presence::Truncated(count)),
        _ => Some(Presence::Present(0)),
    }
}

#[kani::proof]
fn count_fits_matches_declared_presence() {
    let present: bool = kani::any();
    let expected: u32 = kani::any();
    let observed: u32 = kani::any();
    let fits = decision::count_fits(present, expected, observed);
    let spec = if present {
        observed == expected
    } else {
        observed == 0
    };
    assert!(fits == spec);
    kani::cover!(present && fits, "present kind with matching count");
    kani::cover!(!present && fits, "absent kind with zero count");
    kani::cover!(present && !fits, "present kind with mismatched count");
}

#[kani::proof]
fn count_delta_is_exact_signed_difference() {
    let base: u32 = kani::any();
    let head: u32 = kani::any();
    let change = i64::from(head) - i64::from(base);
    assert!(decision::count_delta(base, head) == Some(change));
    assert!(decision::count_delta(head, base) == Some(-change));
    kani::cover!(change > 0, "growth");
    kani::cover!(change < 0, "shrink");
    kani::cover!(change == 0, "unchanged");
    kani::cover!(base == u32::MAX && head == 0, "full-range shrink");
}

#[kani::proof]
fn checked_count_is_exact_below_u32_max() {
    let len: usize = kani::any();
    let counted = decision::checked_count(len);
    let fits = len <= u32::MAX as usize;
    assert!(counted.is_some() == fits);
    if let Some(value) = counted {
        assert!(value as usize == len);
    }
    kani::cover!(len == 0, "empty");
    kani::cover!(len == u32::MAX as usize, "exact upper bound");
    kani::cover!(len > u32::MAX as usize, "overflow boundary");
}

#[kani::proof]
fn checked_sum_is_exact_below_u32_max() {
    let total: u32 = kani::any();
    let add: usize = kani::any();
    let sum = decision::checked_sum(total, add);
    let exact = total as u128 + add as u128;
    assert!(sum.is_some() == (exact <= u32::MAX as u128));
    if let Some(value) = sum {
        assert!(value as u128 == exact);
    }
    kani::cover!(sum.is_some() && add == 0, "zero addend");
    kani::cover!(
        sum.is_none() && total == u32::MAX,
        "saturating total rejected"
    );
}

#[kani::proof]
fn comparable_requires_every_side_known() {
    let scope_base: bool = kani::any();
    let scope_head: bool = kani::any();
    let kind_base: bool = kani::any();
    let kind_head: bool = kani::any();
    let comparable = decision::comparable(scope_base, scope_head, kind_base, kind_head);
    assert!(comparable == (scope_base && scope_head && kind_base && kind_head));
    kani::cover!(comparable, "all four sides known");
    kani::cover!(
        !scope_base && kind_base && kind_head && scope_head,
        "base scope incomplete"
    );
    kani::cover!(
        scope_base && scope_head && !kind_base && kind_head,
        "base kind unknown"
    );
}

#[kani::proof]
fn reproduction_modes_match_only_equal_modes() {
    let base_full: bool = kani::any();
    let head_full: bool = kani::any();
    let base = if base_full {
        CollectionMode::Full
    } else {
        CollectionMode::Sampled
    };
    let head = if head_full {
        CollectionMode::Full
    } else {
        CollectionMode::Sampled
    };
    let matches = decision::reproduction_modes_match(base, head);
    assert!(matches == (base == head));
    assert!(matches == (base_full == head_full));
    kani::cover!(matches && base_full, "both full");
    kani::cover!(matches && !base_full, "both sampled");
    kani::cover!(!matches, "mismatched modes rejected");
}

#[kani::proof]
fn kind_delta_separates_unsupported_from_absence() {
    let base_tag: u8 = kani::any();
    let head_tag: u8 = kani::any();
    let base_count: u32 = kani::any();
    let head_count: u32 = kani::any();
    let proven: bool = kani::any();
    let base = presence_from(base_tag, base_count);
    let head = presence_from(head_tag, head_count);
    let Some(delta) = decision::kind_delta(proven, base, head) else {
        assert!(false, "widened u32 difference cannot overflow i64");
        return;
    };

    match (base, head) {
        (None, _) | (_, None) => assert!(delta == KindDelta::Unobserved),
        (Some(Presence::Unsupported), _) | (_, Some(Presence::Unsupported)) => {
            assert!(delta == KindDelta::Unsupported);
        }
        (Some(Presence::Truncated(_)), _) | (_, Some(Presence::Truncated(_))) => {
            assert!(delta == KindDelta::LimitReached);
        }
        (Some(_), Some(_)) if !proven => assert!(delta == KindDelta::Unproven),
        (Some(base), Some(head)) => {
            let base_n = match base {
                Presence::Present(n) => n,
                _ => 0,
            };
            let head_n = match head {
                Presence::Present(n) => n,
                _ => 0,
            };
            assert!(matches!(
                delta,
                KindDelta::Unchanged | KindDelta::Changed(_)
            ));
            match delta {
                KindDelta::Changed(change) => {
                    assert!(change == i64::from(head_n) - i64::from(base_n));
                    assert!(change != 0);
                }
                _ => assert!(base_n == head_n),
            }
        }
    }

    kani::cover!(
        base == Some(Presence::Absent) && head == Some(Presence::Unsupported),
        "absent then unsupported is not a zero change"
    );
    kani::cover!(
        base == Some(Presence::Present(0)) && head == Some(Presence::Absent),
        "adjacent zero counts are unchanged"
    );
    kani::cover!(
        matches!(delta, KindDelta::LimitReached),
        "limit reached is not a count"
    );
    kani::cover!(matches!(delta, KindDelta::Changed(_)), "exact change");
    kani::cover!(
        matches!(delta, KindDelta::Unproven),
        "unproven kind is not a count"
    );
}
