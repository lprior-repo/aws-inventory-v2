use std::io::{self, Write};

const LINE_CAP: usize = 64 * 1024;
const EMITTED_LINE_CAP: u64 = 16 * 1024 * 1024;

pub struct Stack<'a> {
    pub count: u64,
    pub leaf_first: Vec<(&'a str, &'a str)>,
}

fn safe_symbol(value: &str) -> String {
    let mut result = String::new();
    let mut separator = false;
    for ch in value.chars() {
        if ch.is_whitespace() || ch.is_ascii_control() {
            separator = !result.is_empty();
        } else {
            if separator {
                result.push(' ');
                separator = false;
            }
            result.push(ch);
        }
    }
    result
}

pub fn write_stacks(out: &mut impl Write, stacks: &[Stack<'_>]) -> io::Result<()> {
    let mut emitted_lines = 0_u64;
    let mut emitted_bytes = 0_u64;
    if stacks.len() > 256 * 1024 {
        return Err(io::Error::other("too many distinct offline stacks"));
    }
    let mut sanitized = Vec::with_capacity(stacks.len());
    for stack in stacks {
        if stack.count == 0 || stack.leaf_first.is_empty() || stack.leaf_first.len() > 4096 {
            return Err(io::Error::other("invalid offline stack shape"));
        }
        let depth = u64::try_from(stack.leaf_first.len()).map_err(io::Error::other)?;
        emitted_lines = (depth + 2)
            .checked_mul(stack.count)
            .and_then(|n| n.checked_add(emitted_lines))
            .filter(|n| *n <= EMITTED_LINE_CAP)
            .ok_or_else(|| io::Error::other("offline stack output too large"))?;
        let mut record_bytes = 10_u64;
        let frames = stack
            .leaf_first
            .iter()
            .map(|(sym, basename)| {
                if sym.len().saturating_add(basename.len()) > LINE_CAP - 32 {
                    return Err(io::Error::other("offline frame too large"));
                }
                let line_bytes =
                    u64::try_from(sym.len().saturating_add(basename.len()).saturating_add(32))
                        .map_err(io::Error::other)?;
                record_bytes = record_bytes
                    .checked_add(line_bytes)
                    .ok_or_else(|| io::Error::other("offline frame aggregate too large"))?;
                let symbol = safe_symbol(sym);
                let basename = safe_symbol(basename);
                if symbol.is_empty() || basename.is_empty() || basename.contains(['/', '\\']) {
                    return Err(io::Error::other("invalid offline frame"));
                }
                Ok((symbol, basename))
            })
            .collect::<io::Result<Vec<_>>>()?;
        emitted_bytes = record_bytes
            .checked_mul(stack.count)
            .and_then(|n| n.checked_add(emitted_bytes))
            .filter(|n| *n <= 256 * 1024 * 1024)
            .ok_or_else(|| io::Error::other("offline stack output exceeds byte budget"))?;
        sanitized.push((stack.count, frames));
    }
    for (count, frames) in sanitized {
        for _ in 0..count {
            writeln!(out, "sample:")?;
            for (i, (sym, basename)) in frames.iter().enumerate() {
                writeln!(out, "    {i:x} {sym} ({basename})")?;
            }
            writeln!(out)?;
        }
    }
    Ok(())
}

#[test]
fn writes_folded_samples_in_resolved_leaf_order() -> io::Result<()> {
    let mut output = Vec::new();
    write_stacks(
        &mut output,
        &[Stack {
            count: 2,
            leaf_first: vec![("leaf\n\t", "fixture"), ("root", "fixture")],
        }],
    )?;
    assert_eq!(output, b"sample:\n    0 leaf (fixture)\n    1 root (fixture)\n\nsample:\n    0 leaf (fixture)\n    1 root (fixture)\n\n");
    Ok(())
}

#[test]
fn rejects_invalid_or_oversized_stream_before_output() {
    let good = || Stack {
        count: 1,
        leaf_first: vec![("leaf", "fixture")],
    };
    for bad in [
        Stack {
            count: 1,
            leaf_first: vec![("a", "/private/file")],
        },
        Stack {
            count: u64::MAX,
            leaf_first: vec![("a", "fixture")],
        },
    ] {
        let mut output = Vec::new();
        assert!(write_stacks(&mut output, &[good(), bad]).is_err());
        assert!(output.is_empty());
    }
}
