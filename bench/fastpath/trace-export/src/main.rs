mod output;
mod parser;

use std::{
    collections::BTreeMap,
    error::Error,
    ffi::OsString,
    fs::{DirBuilder, File, OpenOptions},
    io::{self, BufWriter, Read},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::Path,
    process::ExitCode,
};

use output::{COLUMNS, Cell, Row};
use parser::Event;

const MAX_TRACE_BYTES: u64 = 256 * 1024 * 1024;
const TEMPLATE: &str = include_str!("call_trace.html");

fn row<'a>(event: &Event<'a>) -> Result<Row<'a>, Box<dyn Error>> {
    let mut cells = [Cell::Missing; COLUMNS.len()];
    for (slot, name) in cells.iter_mut().zip(COLUMNS) {
        *slot = match name {
            "start_us" => match event.start_us {
                Some(value) => Cell::Number(value),
                None => Cell::Missing,
            },
            "elapsed_us" => match event.elapsed_us {
                Some(value) => Cell::Number(value),
                None => Cell::Missing,
            },
            "kind" => Cell::Text(event.kind),
            "ok" => match event.ok {
                Some(true) => Cell::Text("true"),
                Some(false) => Cell::Text("false"),
                None => Cell::Missing,
            },
            "trace_id" | "attempt" | "attempts" | "generation" | "prepare_us"
            | "cache_check_us" | "rows" => match event.fields.get(name) {
                Some(value) => Cell::Number(value.parse()?),
                None => Cell::Missing,
            },
            "dropped" if event.kind == "attempt" => {
                Cell::Text(event.fields.get(name).copied().unwrap_or("false"))
            }
            _ => event
                .fields
                .get(name)
                .map_or(Cell::Missing, |value| Cell::Text(value)),
        };
    }
    Ok(cells)
}

fn private_file(path: &Path) -> io::Result<BufWriter<File>> {
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    Ok(BufWriter::new(file))
}

fn report(input: &Path, output_dir: &Path) -> Result<(), Box<dyn Error>> {
    let mut trace_text = String::new();
    let byte_count = File::open(input)?
        .take(MAX_TRACE_BYTES + 1)
        .read_to_string(&mut trace_text)?;
    if u64::try_from(byte_count)? > MAX_TRACE_BYTES {
        return Err("trace exceeds the 256 MiB input limit".into());
    }
    let normalized = if trace_text.contains(char::from(27)) {
        parser::strip_ansi(&trace_text)
    } else {
        trace_text
    };
    let trace = parser::parse_trace(&normalized)?;
    let template = output::split_template(TEMPLATE)?;
    DirBuilder::new().mode(0o700).create(output_dir)?;
    output::csv(
        private_file(&output_dir.join("events.csv"))?,
        trace.events.iter().map(row),
    )?;
    output::html(
        private_file(&output_dir.join("timeline.html"))?,
        template,
        trace.events.iter().map(row),
    )?;
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for event in &trace.events {
        *counts.entry(event.kind).or_default() += 1;
    }
    let attempts = trace
        .metrics
        .get("api_attempts")
        .ok_or("missing verified attempt count")?;
    let commits = trace
        .metrics
        .get("store_commits")
        .ok_or("missing verified commit count")?;
    println!("attempts={attempts} commits={commits} {counts:?}");
    Ok(())
}

fn run(args: impl IntoIterator<Item = OsString>) -> Result<(), Box<dyn Error>> {
    let mut args = args.into_iter();
    match (args.next(), args.next(), args.next()) {
        (Some(input), Some(output), None) => report(Path::new(&input), Path::new(&output)),
        _ => Err("usage: inventory-call-trace LOG OUTPUT_DIRECTORY".into()),
    }
}

fn main() -> ExitCode {
    match run(std::env::args_os().skip(1)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("inventory-call-trace: {problem}");
            ExitCode::FAILURE
        }
    }
}
