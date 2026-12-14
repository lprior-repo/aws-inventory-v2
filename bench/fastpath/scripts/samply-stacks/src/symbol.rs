#![forbid(unsafe_code)]
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, Read},
    process::{Command, Stdio},
    time::Instant,
};

pub const BATCH: usize = 512;
const MAX_ADDRS: usize = 256 * 1024;
const OUT_CAP: u64 = 4 * 1024 * 1024;
const NAME_CAP: usize = 64 * 1024;

fn safe(raw: &str) -> Option<String> {
    if raw.len() > NAME_CAP {
        return None;
    }
    let s = raw
        .split(|c: char| c.is_whitespace() || c.is_ascii_control())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    (!s.is_empty() && s != "??").then_some(s)
}

fn decode(addresses: &[u64], tool_output: &[u8], success: bool) -> BTreeMap<u64, String> {
    if !success || u64::try_from(tool_output.len()).map_or(true, |len| len > OUT_CAP) {
        return BTreeMap::new();
    }
    let Ok(text) = std::str::from_utf8(tool_output) else {
        return BTreeMap::new();
    };
    let lines = text.lines();
    if addresses.len().checked_mul(2) != Some(lines.clone().count()) {
        return BTreeMap::new();
    }
    addresses
        .iter()
        .zip(lines.step_by(2))
        .filter_map(|(a, s)| safe(s).map(|s| (*a, s)))
        .collect()
}

pub fn resolve(
    object: &crate::allow::Object,
    addresses: &BTreeSet<u64>,
    deadline: Instant,
    batches_left: &mut usize,
) -> io::Result<BTreeMap<u64, String>> {
    if addresses.len() > MAX_ADDRS {
        return Err(io::Error::other("profile object address limit exceeded"));
    }
    let ordered = addresses.iter().copied().collect::<Vec<_>>();
    let mut resolved = BTreeMap::new();
    let mut symbol_bytes = 0usize;
    for batch in ordered.chunks(BATCH) {
        *batches_left = batches_left
            .checked_sub(1)
            .ok_or_else(|| io::Error::other("profile symbol batch budget exceeded"))?;
        let remain = deadline
            .checked_duration_since(Instant::now())
            .filter(|left| !left.is_zero())
            .ok_or_else(|| io::Error::other("profile symbol deadline exceeded"))?;
        let ms = remain.as_millis().clamp(1, 30_000);
        let timeout = format!("{}.{:03}s", ms / 1000, ms % 1000);
        let mut child = match Command::new("timeout")
            .args(["--kill-after=1s", &timeout, "addr2line", "-f", "-C", "-e"])
            .arg(&object.canonical)
            .args(batch.iter().map(|a| format!("0x{a:x}")))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(child) => child,
            Err(_) => continue,
        };
        let mut bytes = Vec::new();
        let read = child
            .stdout
            .take()
            .map(|stream| stream.take(OUT_CAP + 1).read_to_end(&mut bytes));
        let ok = child.wait().is_ok_and(|status| status.success());
        if read.is_some_and(|r| r.is_ok()) {
            for (address, sym) in decode(batch, &bytes, ok) {
                symbol_bytes = symbol_bytes
                    .checked_add(sym.len())
                    .filter(|n| *n <= 32 * 1024 * 1024)
                    .ok_or_else(|| io::Error::other("profile symbol byte budget exceeded"))?;
                resolved.insert(address, sym);
            }
        }
    }
    Ok(resolved)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn malformed_success_response_never_assigns_a_partial_batch() {
        for output in [
            "first\nloc\n",
            "first\nloc\nsecond\n",
            "first\nloc\nsecond\nloc\nextra\n",
            "first\nloc\nsecond\nloc\nextra\nloc\n",
        ] {
            assert!(decode(&[7, 8], output.as_bytes(), true).is_empty());
        }
    }

    #[test]
    fn only_symbol_rows_survive() {
        let out =
            b"some::symbol\n/private synthetic file:7\n??\nsecret:3\n  spaced\t name  \nmore:0\n";
        let actual = decode(&[7, 8, 9], out, true);
        assert_eq!(
            actual,
            [
                (7, "some::symbol".to_owned()),
                (9, "spaced name".to_owned())
            ]
            .into()
        );
        assert!(decode(&[7], out, false).is_empty());
        assert!(decode(&[7], b"\xff\nraw\n", true).is_empty());
    }
}
