#![forbid(unsafe_code)]
use std::collections::HashMap;

#[derive(Clone, Copy)]
pub enum Frame<'a> {
    Skipped,
    JavaScript(&'a str),
    Native {
        symbol: Option<&'a str>,
        basename: &'a str,
    },
}

pub struct Thread<'a> {
    pub sample_length: usize,
    pub stack_length: usize,
    pub frame_length: usize,
    pub sample_stack: &'a [Option<i64>],
    pub parent: &'a [Option<i64>],
    pub frame_index: &'a [Option<i64>],
    pub frames: &'a [Frame<'a>],
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Shape(&'static str),
    Limit(&'static str),
}

#[derive(Debug, PartialEq, Eq, Hash)]
pub struct Name {
    pub symbol: String,
    pub dso: String,
}
#[derive(Debug, PartialEq, Eq)]
pub struct Stack {
    pub leaf_first: Vec<usize>,
    pub count: usize,
}
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Grouped {
    pub names: Vec<Name>,
    pub stacks: Vec<Stack>,
    pub input_samples: usize,
    pub emitted_samples: usize,
    pub skipped_samples: usize,
    pub skipped_frames: usize,
    pub symbolized_frames: usize,
    pub unknown_frames: usize,
    pub max_depth: usize,
}

const MAX_THREADS: usize = 16_384;
const MAX_ROWS: usize = 4_194_304;
const MAX_DEPTH: usize = 4096;
const MAX_VISITS: usize = 67_108_864;
const MAX_UNIQUE_CHAINS: usize = 262_144;
const MAX_TOTAL_CHAIN_IDS: usize = 4_194_304;
const MAX_NAME_BYTES: usize = 32 * 1024 * 1024;
const MAX_FIELD_BYTES: usize = 64 * 1024;

fn bounded(
    counter: &mut usize,
    delta: usize,
    limit: usize,
    label: &'static str,
) -> Result<(), Error> {
    *counter = counter
        .checked_add(delta)
        .filter(|n| *n <= limit)
        .ok_or(Error::Limit(label))?;
    Ok(())
}

fn index(raw: Option<i64>, length: usize) -> Option<usize> {
    usize::try_from(raw?).ok().filter(|v| *v < length)
}

fn safe(value: &str) -> Result<String, Error> {
    if value.len() > MAX_FIELD_BYTES {
        return Err(Error::Limit("frame field bytes"));
    }
    let mut result = String::with_capacity(value.len());
    let mut blank = false;
    for c in value.chars() {
        if c.is_ascii_control() || c.is_whitespace() {
            blank = !result.is_empty();
        } else {
            if blank {
                result.push(' ');
            }
            result.push(c);
            blank = false;
        }
    }
    Ok(result)
}

enum Classified {
    Skip,
    JavaScript(Name),
    Native(Name, bool),
}

fn name(frame: Frame<'_>) -> Result<Classified, Error> {
    match frame {
        Frame::Skipped => Ok(Classified::Skip),
        Frame::JavaScript(value) => {
            let mut symbol = safe(value)?;
            if symbol.is_empty() {
                return Ok(Classified::Skip);
            }
            if symbol.contains(['/', '\\']) {
                symbol = "[javascript]".into();
            }
            Ok(Classified::JavaScript(Name {
                symbol,
                dso: "javascript".into(),
            }))
        }
        Frame::Native { symbol, basename } => {
            let dso = safe(basename)?;
            if dso.is_empty() || dso.contains(['/', '\\']) {
                return Ok(Classified::Skip);
            }
            let mut symbol = safe(symbol.unwrap_or_default())?;
            let resolved = !symbol.is_empty() && symbol != "??";
            if !resolved {
                symbol = "[unknown]".into();
            }
            Ok(Classified::Native(Name { symbol, dso }, resolved))
        }
    }
}

pub fn group(threads: &[Thread<'_>]) -> Result<Grouped, Error> {
    if threads.len() > MAX_THREADS {
        return Err(Error::Limit("threads"));
    }
    let mut rows = 0;
    for t in threads {
        if t.sample_length != t.sample_stack.len() {
            return Err(Error::Shape("samples.stack"));
        }
        if t.stack_length != t.parent.len() || t.stack_length != t.frame_index.len() {
            return Err(Error::Shape("stackTable"));
        }
        if t.frame_length != t.frames.len() {
            return Err(Error::Shape("frameTable"));
        }
        for length in [t.sample_length, t.stack_length, t.frame_length] {
            bounded(&mut rows, length, MAX_ROWS, "table rows")?;
        }
    }
    let mut result = Grouped::default();
    let mut names = HashMap::new();
    let mut stack_ids = HashMap::new();
    let (mut name_bytes, mut chain_ids, mut visits) = (0, 0, 0);
    for t in threads {
        let frame_ids = t
            .frames
            .iter()
            .copied()
            .map(|f| {
                let name = match name(f)? {
                    Classified::Skip => {
                        result.skipped_frames += 1;
                        return Ok(None);
                    }
                    Classified::JavaScript(value) => value,
                    Classified::Native(value, true) => {
                        result.symbolized_frames += 1;
                        value
                    }
                    Classified::Native(value, false) => {
                        result.unknown_frames += 1;
                        value
                    }
                };
                if let Some(id) = names.get(&name) {
                    return Ok(Some(*id));
                }
                bounded(
                    &mut name_bytes,
                    name.symbol.len() + name.dso.len(),
                    MAX_NAME_BYTES,
                    "distinct name bytes",
                )?;
                if names.len() >= MAX_UNIQUE_CHAINS {
                    return Err(Error::Limit("distinct names"));
                }
                let id = names.len();
                names.insert(name, id);
                Ok(Some(id))
            })
            .collect::<Result<Vec<_>, Error>>()?;
        result.input_samples += t.sample_length;
        let mut seen = vec![0usize; t.stack_length];
        for (sample, leaf) in t.sample_stack.iter().copied().enumerate() {
            let mut chain = Vec::new();
            let mut current = index(leaf, t.stack_length);
            let mut depth = 0;
            let stamp = sample + 1;
            while let Some(stack_id) = current {
                if seen[stack_id] == stamp {
                    break;
                }
                seen[stack_id] = stamp;
                bounded(&mut depth, 1, MAX_DEPTH, "stack depth")?;
                bounded(&mut visits, 1, MAX_VISITS, "stack traversal work")?;
                if let Some(id) =
                    index(t.frame_index[stack_id], t.frame_length).and_then(|i| frame_ids[i])
                {
                    chain.push(id);
                }
                current = index(t.parent[stack_id], t.stack_length);
            }
            if chain.is_empty() {
                result.skipped_samples += 1;
                continue;
            }
            result.emitted_samples += 1;
            result.max_depth = result.max_depth.max(chain.len());
            if let Some(i) = stack_ids.get(&chain).copied() {
                let stack: &mut Stack = &mut result.stacks[i];
                stack.count += 1;
            } else {
                bounded(
                    &mut chain_ids,
                    chain.len(),
                    MAX_TOTAL_CHAIN_IDS,
                    "distinct stack frames",
                )?;
                if result.stacks.len() >= MAX_UNIQUE_CHAINS {
                    return Err(Error::Limit("distinct stacks"));
                }
                stack_ids.insert(chain.clone(), result.stacks.len());
                result.stacks.push(Stack {
                    leaf_first: chain,
                    count: 1,
                });
            }
        }
    }
    let mut ordered: Vec<_> = names.into_iter().collect();
    ordered.sort_unstable_by_key(|(_, id)| *id);
    result.names = ordered.into_iter().map(|(name, _)| name).collect();
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    const FRAMES: &[Frame<'static>] = &[
        Frame::Native {
            symbol: None,
            basename: "lib.so",
        },
        Frame::Skipped,
        Frame::JavaScript("file://private/path"),
        Frame::Native {
            symbol: Some("root\ncallee"),
            basename: "exe",
        },
    ];
    fn thread() -> Thread<'static> {
        Thread {
            sample_length: 5,
            stack_length: 4,
            frame_length: 4,
            sample_stack: &[Some(2), Some(0), Some(2), Some(-1), Some(3)],
            parent: &[Some(1), Some(0), Some(0), Some(99)],
            frame_index: &[Some(0), Some(1), Some(2), Some(3)],
            frames: FRAMES,
        }
    }

    #[test]
    fn grouped_leaf_first_unknown_cycle_and_counts() -> Result<(), Error> {
        let g = group(&[thread(), thread()])?;
        assert_eq!(
            (
                g.input_samples,
                g.emitted_samples,
                g.skipped_samples,
                g.max_depth
            ),
            (10, 8, 2, 2)
        );
        assert_eq!(
            (g.skipped_frames, g.symbolized_frames, g.unknown_frames),
            (2, 2, 2)
        );
        assert_eq!(
            g.stacks,
            [
                Stack {
                    leaf_first: vec![1, 0],
                    count: 4
                },
                Stack {
                    leaf_first: vec![0],
                    count: 2
                },
                Stack {
                    leaf_first: vec![2],
                    count: 2
                }
            ]
        );
        assert_eq!(
            g.names
                .iter()
                .map(|name| name.symbol.as_str())
                .collect::<Vec<_>>(),
            ["[unknown]", "[javascript]", "root callee"]
        );
        assert_eq!(g.names[0].dso, "lib.so");
        Ok(())
    }

    #[test]
    fn table_mismatches_fail_before_indexing() {
        for (t, expected) in [
            (
                Thread {
                    sample_length: 4,
                    ..thread()
                },
                "samples.stack",
            ),
            (
                Thread {
                    parent: &[],
                    ..thread()
                },
                "stackTable",
            ),
            (
                Thread {
                    frame_index: &[],
                    ..thread()
                },
                "stackTable",
            ),
            (
                Thread {
                    frame_length: 3,
                    ..thread()
                },
                "frameTable",
            ),
        ] {
            assert_eq!(group(&[t]), Err(Error::Shape(expected)));
        }
    }

    #[test]
    fn too_deep_does_not_count_as_success_or_empty() {
        let len = MAX_DEPTH + 1;
        let parents: Vec<_> = (1..=i64::try_from(len).unwrap_or_default())
            .map(Some)
            .collect();
        let ids = vec![Some(0); len];
        let t = Thread {
            sample_length: 1,
            stack_length: len,
            frame_length: 4,
            sample_stack: &[Some(0)],
            parent: &parents,
            frame_index: &ids,
            frames: FRAMES,
        };
        assert_eq!(group(&[t]), Err(Error::Limit("stack depth")));
    }
}
