fn spec_host(host: &[u8]) -> bool {
    if host.is_empty() || host.len() > 253 {
        return false;
    }
    let mut start = 0;
    for (index, byte) in host.iter().enumerate() {
        if *byte == b'.' {
            if index == start || host[index - 1] == b'-' {
                return false;
            }
            start = index + 1;
        } else if index - start >= 63
            || !(byte.is_ascii_alphanumeric() || (*byte == b'-' && index != start))
        {
            return false;
        }
    }
    start < host.len() && host.last() != Some(&b'-')
}

pub(super) fn spec_port(port: &[u8]) -> bool {
    !port.is_empty()
        && port.len() <= 5
        && port.iter().all(u8::is_ascii_digit)
        && port.first() != Some(&b'0')
        && port
            .iter()
            .fold(0u32, |acc, b| acc * 10 + u32::from(*b - b'0'))
            <= 65535
}

pub(super) fn spec_authority(authority: &[u8]) -> bool {
    match authority.iter().position(|b| *b == b':') {
        None => spec_host(authority),
        Some(index) => {
            let host = authority.get(..index).unwrap_or(&[]);
            let port = authority.get(index + 1..).unwrap_or(&[]);
            spec_host(host) && spec_port(port)
        }
    }
}
