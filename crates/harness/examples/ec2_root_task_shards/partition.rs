pub const MIN_SHARDS: usize = 2;
pub const MAX_SHARDS: usize = 16;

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
