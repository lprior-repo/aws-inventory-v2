#![forbid(unsafe_code)]
mod allow;
mod emit;
mod group;
mod input;
mod schema;
mod symbol;

use group::{Frame, Thread};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{self, BufWriter, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const INPUT_CAP: usize = 32 * 1024 * 1024;

enum FrameInput<'a> {
    Skip,
    Js(&'a str),
    Native(&'a allow::Object, u64),
}

fn index(column: &[Option<i64>], at: usize) -> Option<usize> {
    usize::try_from(column.get(at).copied().flatten()?).ok()
}

fn classify<'a>(
    column: &'a schema::Columns<'a>,
    frame: usize,
    objects: &'a [Option<allow::Object>],
) -> Option<FrameInput<'a>> {
    let function = index(column.frame_functions, frame)?;
    if *column.function_is_js.get(function)? {
        return Some(FrameInput::Js(
            column
                .strings
                .get(index(column.function_names, function)?)?,
        ));
    }
    let resource = index(column.function_resources, function)?;
    let lib = index(column.resource_libraries, resource)?;
    let object = objects.get(lib)?.as_ref()?;
    let address = column.frame_addresses?.get(frame).copied().flatten()?;
    Some(FrameInput::Native(object, address))
}

fn cli(profile: &Path, binary: &Path, out: &mut impl Write) -> io::Result<()> {
    if !fs::metadata(profile).is_ok_and(|meta| meta.is_file()) {
        return Err(io::Error::other("profile must be a regular file"));
    }
    let file = File::open(profile).map_err(|_| io::Error::other("cannot read profile"))?;
    let text = input::read_capture(file, INPUT_CAP as u64, INPUT_CAP)?;
    let top = input::top_level(&text)?;
    let raw = schema::Profile {
        libs: serde_json::from_str(top.libs.get())
            .map_err(|_| io::Error::other("invalid library table"))?,
        threads: serde_json::from_str(top.threads.get())
            .map_err(|_| io::Error::other("invalid threads"))?,
    };
    let validated = raw
        .validate()
        .map_err(|_| io::Error::other("invalid sampled table shape or limit"))?;
    let rules = allow::Rules::new(binary)?;
    let (objects, skipped_libraries) =
        rules.classify(validated.libraries.iter().map(schema::LibraryRow::path))?;
    let mut requested: BTreeMap<&Path, (&allow::Object, BTreeSet<u64>)> = BTreeMap::new();
    let mut requests = 0usize;
    let frames: Vec<Vec<FrameInput<'_>>> = validated
        .threads
        .iter()
        .map(|column| {
            (0..column.frame_functions.len())
                .map(|i| {
                    let frame = classify(column, i, &objects).unwrap_or(FrameInput::Skip);
                    if let FrameInput::Native(obj, addr) = &frame {
                        let added = requested
                            .entry(&obj.canonical)
                            .or_insert_with(|| (obj, BTreeSet::new()))
                            .1
                            .insert(*addr);
                        if added {
                            requests += 1;
                            if requests > 32 * 1024 {
                                return Err(io::Error::other(
                                    "profile total address limit exceeded",
                                ));
                            }
                        }
                    }
                    Ok(frame)
                })
                .collect::<io::Result<Vec<_>>>()
        })
        .collect::<io::Result<_>>()?;
    let deadline = Instant::now() + Duration::from_secs(90);
    let mut batches = 128usize;
    let mut resolved = BTreeMap::new();
    let mut symbol_bytes = 0usize;
    for (path, (object, addrs)) in &requested {
        let by_addr = symbol::resolve(object, addrs, deadline, &mut batches)?;
        for value in by_addr.values() {
            symbol_bytes = symbol_bytes
                .checked_add(value.len())
                .filter(|count| *count <= 32 * 1024 * 1024)
                .ok_or_else(|| io::Error::other("profile aggregate symbol limit exceeded"))?;
        }
        resolved.insert(*path, by_addr);
    }
    let grouped_frames: Vec<Vec<Frame<'_>>> = frames
        .iter()
        .map(|frames| {
            frames
                .iter()
                .map(|item| match item {
                    FrameInput::Skip => Frame::Skipped,
                    FrameInput::Js(name) => Frame::JavaScript(name),
                    FrameInput::Native(object, addr) => Frame::Native {
                        symbol: resolved
                            .get(object.canonical.as_path())
                            .and_then(|found| found.get(addr))
                            .map(String::as_str),
                        basename: &object.basename,
                    },
                })
                .collect()
        })
        .collect();
    let threads: Vec<_> = validated
        .threads
        .iter()
        .zip(&grouped_frames)
        .map(|(c, frames)| Thread {
            sample_length: c.samples.len(),
            stack_length: c.parents.len(),
            frame_length: frames.len(),
            sample_stack: c.samples,
            parent: c.parents,
            frame_index: c.frame_indices,
            frames,
        })
        .collect();
    let grouped =
        group::group(&threads).map_err(|_| io::Error::other("invalid stack shape or limit"))?;
    let stacks = grouped
        .stacks
        .iter()
        .map(|stack| {
            let leaf_first = stack
                .leaf_first
                .iter()
                .map(|i| {
                    let name = grouped
                        .names
                        .get(*i)
                        .ok_or_else(|| io::Error::other("invalid grouped name"))?;
                    Ok((name.symbol.as_str(), name.dso.as_str()))
                })
                .collect::<io::Result<_>>()?;
            Ok(emit::Stack {
                count: u64::try_from(stack.count).map_err(io::Error::other)?,
                leaf_first,
            })
        })
        .collect::<io::Result<Vec<_>>>()?;
    emit::write_stacks(out, &stacks)?;
    out.flush()?;
    eprintln!(
        "{}",
        serde_json::json!({
            "input_samples":grouped.input_samples,"emitted_samples":grouped.emitted_samples,
            "distinct_stacks":grouped.stacks.len(),"max_depth":grouped.max_depth,
            "skipped_samples":grouped.skipped_samples,"skipped_frames":grouped.skipped_frames,
            "symbolized_frames":grouped.symbolized_frames,"unknown_frames":grouped.unknown_frames,
            "allowlisted_objects":requested.len(),"skipped_libraries":skipped_libraries
        })
    );
    Ok(())
}

fn run() -> io::Result<()> {
    let mut args = std::env::args_os().skip(1);
    match (args.next(), args.next(), args.next(), args.next()) {
        (Some(profile), Some(flag), Some(binary), None) if flag == "--binary" => cli(
            &PathBuf::from(profile),
            &PathBuf::from(binary),
            &mut BufWriter::new(io::stdout().lock()),
        ),
        _ => Err(io::Error::other(
            "usage: samply-stacks CAPTURE.json.gz --binary LOCAL_BINARY",
        )),
    }
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            std::process::ExitCode::FAILURE
        }
    }
}
