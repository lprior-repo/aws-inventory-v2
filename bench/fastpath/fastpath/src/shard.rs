//! Shard partitions of resource IDs, for sharded pagination chains (see `OpMeta::shard`).
//!
//! New-format IDs are `<prefix>-` followed by 17 hex digits whose first digit is 0. Their
//! second digit picks the digit group a shard owns. Legacy IDs (8 hex digits) begin with
//! 1 to f, so one shard takes all of those. Every ID starts with `<prefix>-` and then a
//! hex digit, so the slices are exact: each ID matches exactly one of them.

/// Fewest and most shards a scope can be split into. Two is one digit group and one legacy shard.
pub const MIN_SHARDS: usize = 2;
pub const MAX_SHARDS: usize = 16;

/// The filter values of `count` shards for IDs `<prefix>-<hex digit>...`, one list per shard.
/// The first `count - 1` shards split the digits `0`, which all new-format IDs start with,
/// into contiguous groups (`<prefix>-0<d>*`). The last shard takes the legacy IDs
/// (`<prefix>-1*` to `<prefix>-f*`). `None` when `count` is out of range.
pub fn partition(prefix: &str, count: usize) -> Option<Vec<Vec<String>>> {
    if !(MIN_SHARDS..=MAX_SHARDS).contains(&count) {
        return None;
    }
    let groups = count - 1;
    let mut shards: Vec<Vec<String>> = vec![Vec::new(); count];
    for digit in 0..16_usize {
        // Digits map to groups in order, so each group is a contiguous run of digits.
        let group = digit * groups / 16;
        shards[group].push(format!("{prefix}-0{digit:x}*"));
    }
    shards[count - 1] = (1..16_usize)
        .map(|digit| format!("{prefix}-{digit:x}*"))
        .collect();
    Some(shards)
}
