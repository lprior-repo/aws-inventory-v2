/// With two shards, one takes leading zeroes and the other takes nonzero digits.
pub const MIN_SHARDS: usize = 2;
pub const MAX_SHARDS: usize = 16;

/// The filter values of `count` shards for IDs `<prefix>-<hex digit>...`, one list per shard.
/// The first `count - 1` shards divide second digits into contiguous groups
/// (`<prefix>-0<d>*`). The last shard takes all nonzero initial digits
/// (`<prefix>-1*` to `<prefix>-f*`). `None` when `count` is out of range.
pub fn partition(prefix: &str, count: usize) -> Option<Vec<Vec<String>>> {
    if !(MIN_SHARDS..=MAX_SHARDS).contains(&count) {
        return None;
    }
    let groups = count.checked_sub(1)?;
    let mut shards: Vec<Vec<String>> = vec![Vec::new(); count];
    for digit in 0..16_usize {
        let group = digit.checked_mul(groups)? / 16;
        shards.get_mut(group)?.push(format!("{prefix}-0{digit:x}*"));
    }
    *shards.last_mut()? = (1..16_usize)
        .map(|digit| format!("{prefix}-{digit:x}*"))
        .collect();
    Some(shards)
}
