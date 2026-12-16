#![forbid(unsafe_code)]
use std::collections::HashMap;

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    NoStacks,
    Incomplete { samples: u64, headers: u64 },
    Limit(&'static str),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Summary {
    pub samples: u64,
    pub distinct: usize,
    pub stacks_with_unknown: u64,
    pub malformed_frames: u64,
    pub headers: u64,
    pub unresolved: u64,
    pub top: Vec<(String, u64)>,
}

impl Summary {
    pub fn require_complete(&self) -> Result<(), Error> {
        if self.samples == self.headers && self.malformed_frames == 0 {
            Ok(())
        } else {
            Err(Error::Incomplete {
                samples: self.samples,
                headers: self.headers,
            })
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Profile {
    pub names: Vec<String>,
    pub paths: Vec<(u64, Vec<usize>)>,
}

const LINE_BYTES: usize = 64 * 1024;
const MAX_LINES: usize = 16 * 1024 * 1024;
const STACK_DEPTH: usize = 4096;
const DISTINCT_FRAMES: usize = 4 * 1024 * 1024;
const DISTINCT_STACKS: usize = 256 * 1024;
const SYMBOL_BYTES: usize = 32 * 1024 * 1024;

fn normalize_symbol(input: &str) -> String {
    let mut output = String::new();
    let mut rest = input;
    while let Some((prefix, candidate)) = rest.split_once("::h") {
        output.push_str(prefix);
        if let Some(hash) = candidate.get(..16) {
            let suffix = &candidate[16..];
            if hash
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                && !suffix
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_alphanumeric() || c == '_')
            {
                rest = suffix;
                continue;
            }
        }
        output.push_str("::h");
        rest = candidate;
    }
    output.push_str(rest);
    output
}

fn unknown_basename(dso: &str) -> &str {
    let dso = dso.trim_end_matches('/');
    dso.rsplit('/')
        .find(|segment| !segment.is_empty() && *segment != ".")
        .unwrap_or("")
}

fn frame(line: &str) -> Option<String> {
    let line = line.trim_start().trim_end();
    let boundary = line.find(char::is_whitespace)?;
    if !line[..boundary].bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let payload = line[boundary..].trim_start().strip_suffix(')')?;
    let delimiter = payload.match_indices('(').rev().find_map(|(index, _)| {
        let (prior_index, prior) = payload[..index].char_indices().next_back()?;
        (prior.is_whitespace() && prior_index != 0).then_some((prior_index, index))
    })?;
    let mut symbol = normalize_symbol(&payload[..delimiter.0]);
    if symbol == "[unknown]" {
        symbol.push(' ');
        symbol.push_str(unknown_basename(&payload[delimiter.1 + 1..]));
    }
    Some(symbol)
}

type Counts = HashMap<Vec<usize>, (usize, u64)>;

fn bump(count: &mut u64, value: u64) -> Result<(), Error> {
    *count = count
        .checked_add(value)
        .ok_or(Error::Limit("sample counter"))?;
    Ok(())
}

fn flush(
    frames: &mut Vec<usize>,
    counts: &mut Counts,
    samples: &mut u64,
    total: &mut usize,
) -> Result<(), Error> {
    if frames.is_empty() {
        return Ok(());
    }
    frames.reverse();
    bump(samples, 1)?;
    if let Some((_, count)) = counts.get_mut(frames) {
        bump(count, 1)?;
        frames.clear();
    } else {
        *total = total
            .checked_add(frames.len())
            .filter(|n| *n <= DISTINCT_FRAMES)
            .ok_or(Error::Limit("distinct stack frames"))?;
        if counts.len() >= DISTINCT_STACKS {
            return Err(Error::Limit("distinct stacks"));
        }
        counts.insert(std::mem::take(frames), (counts.len(), 1));
    }
    Ok(())
}

pub fn summarize(
    lines: impl IntoIterator<Item = impl AsRef<str>>,
) -> Result<(Summary, Profile), Error> {
    let mut frames = Vec::new();
    let mut symbols = HashMap::new();
    let mut total_symbol_bytes = 0usize;
    let mut total_stack_frames = 0usize;
    let mut counts = Counts::new();
    let mut names = Vec::new();
    let (mut samples, mut headers, mut malformed_frames) = (0, 0, 0);
    for (index, line) in lines.into_iter().enumerate() {
        let line = line.as_ref();
        if index >= MAX_LINES {
            return Err(Error::Limit("input lines"));
        }
        if line.len() > LINE_BYTES {
            return Err(Error::Limit("line bytes"));
        }
        if line.starts_with('#') {
            continue;
        }
        if line.trim().is_empty() {
            flush(
                &mut frames,
                &mut counts,
                &mut samples,
                &mut total_stack_frames,
            )?;
        } else if !line.starts_with(char::is_whitespace) {
            bump(&mut headers, 1)?;
            flush(
                &mut frames,
                &mut counts,
                &mut samples,
                &mut total_stack_frames,
            )?;
        } else if let Some(symbol) = frame(line) {
            if frames.len() >= STACK_DEPTH {
                return Err(Error::Limit("sample stack depth"));
            }
            let id = if let Some(id) = symbols.get(&symbol) {
                *id
            } else {
                total_symbol_bytes = total_symbol_bytes
                    .checked_add(symbol.len())
                    .filter(|n| *n <= SYMBOL_BYTES)
                    .ok_or(Error::Limit("symbol bytes"))?;
                if names.len() >= DISTINCT_STACKS {
                    return Err(Error::Limit("distinct symbols"));
                }
                let id = names.len();
                symbols.insert(symbol.clone(), id);
                names.push(symbol);
                id
            };
            frames.push(id);
        } else {
            bump(&mut malformed_frames, 1)?;
        }
    }
    flush(
        &mut frames,
        &mut counts,
        &mut samples,
        &mut total_stack_frames,
    )?;
    if counts.is_empty() {
        return Err(Error::NoStacks);
    }
    let distinct = counts.len();
    let mut ordered: Vec<_> = counts.into_iter().collect();
    ordered.sort_unstable_by_key(|(_, (order, count))| (std::cmp::Reverse(*count), *order));
    let mut leaves = HashMap::<usize, (usize, u64)>::new();
    let mut name_ids = HashMap::new();
    let mut profile = Profile {
        names: Vec::new(),
        paths: Vec::new(),
    };
    let mut stacks_with_unknown = 0;
    let mut unresolved = 0;
    for (stack, (_, count)) in ordered {
        let leaf = *stack.last().ok_or(Error::NoStacks)?;
        let next_leaf = leaves.len();
        bump(&mut leaves.entry(leaf).or_insert((next_leaf, 0)).1, count)?;
        if names[leaf].starts_with("[unknown]") {
            bump(&mut unresolved, count)?;
        }
        if stack.iter().any(|id| names[*id].starts_with("[unknown]")) {
            bump(&mut stacks_with_unknown, count)?;
        }
        let path = stack
            .into_iter()
            .map(|id| {
                *name_ids.entry(id).or_insert_with(|| {
                    let id_out = profile.names.len();
                    profile.names.push(names[id].clone());
                    id_out
                })
            })
            .collect();
        profile.paths.push((count, path));
    }
    let mut leaves: Vec<_> = leaves.into_iter().collect();
    leaves.sort_unstable_by_key(|(_, (order, count))| (std::cmp::Reverse(*count), *order));
    let top = leaves
        .into_iter()
        .take(40)
        .map(|(id, (_, count))| (std::mem::take(&mut names[id]), count))
        .collect();
    Ok((
        Summary {
            samples,
            distinct,
            stacks_with_unknown,
            malformed_frames,
            headers,
            unresolved,
            top,
        },
        profile,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordered_aggregates_preserve_ties_and_leaf_rank() -> Result<(), Error> {
        let input = [
            "# header",
            "c sample",
            "  1 leaf::h0123456789abcdef (/bin/x)",
            "  2 root (/bin/x)",
            "",
            "c sample",
            "  3 [unknown] (/first/nested/lib.so)",
            "  2 root (/bin/x)",
            "c sample",
            "  1 leaf::hdddddddddddddddd (/bin/x)",
            "  2 root (/bin/x)",
            "c sample",
            "  4 alt (/bin/x)",
            "  5 [unknown] (//another/lib.so/.)",
        ];
        let (s, p) = summarize(input)?;
        s.require_complete()?;
        assert_eq!(s.samples, 4);
        assert_eq!(s.distinct, 3);
        assert_eq!(s.stacks_with_unknown, 2);
        assert_eq!(s.unresolved, 1);
        assert_eq!(
            s.top,
            [
                ("leaf".into(), 2),
                ("[unknown] lib.so".into(), 1),
                ("alt".into(), 1)
            ]
        );
        assert_eq!(p.names, ["root", "leaf", "[unknown] lib.so", "alt"]);
        assert_eq!(p.paths, [(2, vec![0, 1]), (1, vec![0, 2]), (1, vec![2, 3])]);
        Ok(())
    }

    #[test]
    fn absent_incomplete_and_input_limit_are_distinct() -> Result<(), Error> {
        assert_eq!(summarize(["only header"]), Err(Error::NoStacks));
        let (s, _) = summarize([
            "header",
            "  1 symbol (dso)",
            "  not a frame",
            "another header",
        ])?;
        assert_eq!(s.malformed_frames, 1);
        assert_eq!(
            s.require_complete(),
            Err(Error::Incomplete {
                samples: 1,
                headers: 2
            })
        );
        assert_eq!(
            summarize([" ".repeat(LINE_BYTES + 1)]),
            Err(Error::Limit("line bytes"))
        );
        Ok(())
    }

    #[test]
    fn symbols_can_contain_spaces_and_parens_hash_obeys_boundary() {
        assert_eq!(
            frame("  A std::foo(int)::hdeadbeefdeadbeef (/p (test) file)"),
            Some("std::foo(int) (/p".into())
        );
        assert_eq!(
            frame("  1 f::h0123456789abcdefZ (dso)"),
            Some("f::h0123456789abcdefZ".into())
        );
        assert_eq!(frame("  g bad (dso)"), None);
    }
}
