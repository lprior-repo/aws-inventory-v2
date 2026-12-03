pub(super) const RESERVED_DESCRIPTORS: u64 = 256;
pub(super) const FALLBACK_CONNECTIONS: usize = 256;
pub(super) const FALLBACK_PORTS: usize = 28_232;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SoftLimit {
    Unlimited,
    Files(u64),
}

pub(super) fn parse_soft_open_files(limits: &str) -> Option<SoftLimit> {
    let rest = limits
        .lines()
        .find_map(|line| line.strip_prefix("Max open files"))?;
    match rest.split_whitespace().next()? {
        "unlimited" => Some(SoftLimit::Unlimited),
        files => files.parse().ok().map(SoftLimit::Files),
    }
}

pub(super) fn soft_open_files() -> Option<SoftLimit> {
    std::fs::read_to_string("/proc/self/limits")
        .ok()
        .as_deref()
        .and_then(parse_soft_open_files)
}

pub(super) fn parse_local_port_range(range: &str) -> Option<usize> {
    let mut ports = range.split_whitespace();
    let low = ports.next()?.parse::<u16>().ok()?;
    let high = ports.next()?.parse::<u16>().ok()?;
    if ports.next().is_some() || low == 0 || high < low {
        return None;
    }
    usize::from(high.checked_sub(low)?).checked_add(1)
}

pub(super) fn local_port_range() -> Option<usize> {
    std::fs::read_to_string("/proc/sys/net/ipv4/ip_local_port_range")
        .ok()
        .as_deref()
        .and_then(parse_local_port_range)
}

pub(super) fn machine_bound(limit: Option<SoftLimit>, local_ports: Option<usize>) -> usize {
    let descriptor_cap = match limit {
        None => FALLBACK_CONNECTIONS,
        Some(SoftLimit::Unlimited) => usize::MAX,
        Some(SoftLimit::Files(files)) => {
            let room = files.saturating_sub(RESERVED_DESCRIPTORS);
            match usize::try_from(room) {
                Ok(value) => value.max(1),
                Err(_) => usize::MAX,
            }
        }
    };
    local_ports
        .map_or(descriptor_cap.min(FALLBACK_PORTS), |ports| {
            descriptor_cap.min(ports)
        })
        .max(1)
}

#[cfg(test)]
#[path = "descriptors/tests.rs"]
mod tests;
