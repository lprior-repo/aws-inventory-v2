use vstd::prelude::*;

verus! {

pub const CHIP_SLOTS: usize = 12;

pub struct Window {
    pub start: usize,
    pub len: usize,
}

/// Number of chip pages for `total` services.
pub open spec fn pages(total: nat) -> nat {
    if total == 0 {
        0
    } else {
        ((total - 1) / 12 + 1) as nat
    }
}

/// Start of the window shown for `page`, clamped to the last page.
pub open spec fn start_of(total: nat, page: nat) -> nat {
    if total == 0 {
        0
    } else if page < pages(total) {
        page * 12
    } else {
        ((pages(total) - 1) * 12) as nat
    }
}

/// Length of the window that starts at `start`.
pub open spec fn len_of(total: nat, start: nat) -> nat {
    if total - start < 12 {
        (total - start) as nat
    } else {
        12
    }
}

fn page_count(total: usize) -> (count: usize)
    ensures
        count == pages(total as nat),
{
    if total == 0 {
        0
    } else {
        (total - 1) / CHIP_SLOTS + 1
    }
}

fn page_of(index: usize) -> (page: usize)
    ensures
        page == index / 12,
{
    index / CHIP_SLOTS
}

/// The services shown on chip page `page` out of `total`.
/// Mirrors `chip_window` in `crates/cmdb-ui/src/dag/estate`.
fn chip_window(total: usize, page: usize) -> (window: Window)
    ensures
        window.start + window.len <= total,
        window.len <= 12,
        total > 0 ==> window.len > 0,
        window.start == start_of(total as nat, page as nat),
        window.len == len_of(total as nat, window.start as nat),
{
    if total == 0 {
        return Window { start: 0, len: 0 };
    }
    let last = (total - 1) / CHIP_SLOTS;
    let shown = if page < last { page } else { last };
    let start = shown * CHIP_SLOTS;
    let rest = total - start;
    let len = if rest < CHIP_SLOTS { rest } else { CHIP_SLOTS };
    Window { start, len }
}

/// Every service is on the page `page_of` names for it.
proof fn every_service_has_a_page(total: nat, index: nat)
    requires
        index < total,
    ensures
        index / 12 < pages(total),
        start_of(total, index / 12) <= index,
        index < start_of(total, index / 12) + len_of(total, start_of(total, index / 12)),
{
}

/// Consecutive pages meet exactly: no service is skipped or shown twice.
proof fn pages_tile_the_list(total: nat, page: nat)
    requires
        page + 1 < pages(total),
    ensures
        start_of(total, page) + len_of(total, start_of(total, page)) == start_of(
            total,
            page + 1,
        ),
{
}

/// The last page ends exactly at the end of the list.
proof fn last_page_ends_the_list(total: nat)
    requires
        total > 0,
    ensures
        start_of(total, (pages(total) - 1) as nat) + len_of(
            total,
            start_of(total, (pages(total) - 1) as nat),
        ) == total,
{
}

fn main() {
    let window = chip_window(37, 3);
    assert(window.start + window.len <= 37);
    let _ = page_count(37);
    let _ = page_of(36);
}

} // verus!
