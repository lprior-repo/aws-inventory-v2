#![forbid(unsafe_code)]

mod flame;
mod render;

use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, BufRead, BufWriter, Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

const MAX_LINE: usize = 64 * 1024;

fn parse(mut input: impl BufRead) -> io::Result<(flame::Summary, flame::Profile)> {
    let mut failure = None;
    let lines = std::iter::from_fn(|| {
        let mut bytes = Vec::new();
        let read = (&mut input)
            .take((MAX_LINE + 2) as u64)
            .read_until(b'\n', &mut bytes);
        let next = read.and_then(|n| {
            if n == 0 {
                return Ok(None);
            }
            if bytes.last() == Some(&b'\n') {
                bytes.pop();
                if bytes.last() == Some(&b'\r') {
                    bytes.pop();
                }
            }
            if bytes.len() > MAX_LINE {
                return Err(io::Error::other("profile line exceeds 64 KiB"));
            }
            String::from_utf8(bytes)
                .map(Some)
                .map_err(|error| io::Error::other(error.utf8_error()))
        });
        match next {
            Ok(line) => line,
            Err(error) => {
                failure = Some(error);
                None
            }
        }
    });
    let result = flame::summarize(lines);
    if let Some(error) = failure {
        return Err(error);
    }
    result.map_err(profile_error)
}

fn profile_error(error: flame::Error) -> io::Error {
    match error {
        flame::Error::NoStacks => {
            io::Error::other("No CPU stacks parsed. Check the perf event and script format.")
        }
        flame::Error::Incomplete { samples, headers } => io::Error::other(format!(
            "Only {samples}/{headers} CPU stacks parsed cleanly"
        )),
        flame::Error::Limit(limit) => {
            io::Error::other(format!("CPU profile exceeds limit: {limit}"))
        }
    }
}

fn summary_json(out: &mut impl Write, s: &flame::Summary) -> io::Result<()> {
    writeln!(out, "{{")?;
    for (k, v) in [
        ("samples", s.samples),
        (
            "distinct",
            u64::try_from(s.distinct).map_err(io::Error::other)?,
        ),
        ("stacks_with_unknown", s.stacks_with_unknown),
        ("malformed_frames", s.malformed_frames),
        ("headers", s.headers),
        ("unresolved", s.unresolved),
    ] {
        writeln!(out, "  \"{k}\": {v},")?;
    }
    out.write_all(b"  \"top\": [")?;
    for (i, (s, count)) in s.top.iter().enumerate() {
        if i != 0 {
            out.write_all(b",")?;
        }
        out.write_all(b"[")?;
        render::quoted(out, s)?;
        write!(out, ",{count}]")?;
    }
    out.write_all(b"]\n}\n")
}

struct Stage(PathBuf);
impl Drop for Stage {
    fn drop(&mut self) {
        for name in ["cpu.json", "cpu.html"] {
            let _ = fs::remove_file(self.0.join(name));
        }
        let _ = fs::remove_dir(&self.0);
    }
}

fn exclusive(path: &Path) -> io::Result<BufWriter<fs::File>> {
    OpenOptions::new()
        .mode(0o600)
        .write(true)
        .create_new(true)
        .open(path)
        .map(BufWriter::new)
}

fn publish(dir: &Path, s: &flame::Summary, p: &flame::Profile) -> io::Result<()> {
    let stage_path = dir.join(format!(".flamegraph-{}", std::process::id()));
    DirBuilder::new().mode(0o700).create(&stage_path)?;
    let stage = Stage(stage_path);
    let json = stage.0.join("cpu.json");
    let html = stage.0.join("cpu.html");
    let mut json_out = exclusive(&json)?;
    summary_json(&mut json_out, s)?;
    json_out.flush()?;
    let mut html_out = exclusive(&html)?;
    render::render(
        &mut html_out,
        include_str!("../../flamegraph.html"),
        &p.names,
        &p.paths,
    )?;
    html_out.flush()?;
    fs::hard_link(json, dir.join("cpu.json"))?;
    if let Err(error) = fs::hard_link(html, dir.join("cpu.html")) {
        fs::remove_file(dir.join("cpu.json"))?;
        return Err(error);
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().ok_or_else(|| {
        io::Error::other("usage: perf-flamegraph OUTPUT_DIR [--require-complete]")
    })?);
    let strict = match args.next() {
        None => false,
        Some(flag) if flag == "--require-complete" && args.next().is_none() => true,
        _ => {
            return Err(io::Error::other(
                "usage: perf-flamegraph OUTPUT_DIR [--require-complete]",
            ));
        }
    };
    let (s, p) = parse(io::stdin().lock())?;
    if strict {
        s.require_complete().map_err(profile_error)?;
    }
    publish(&out, &s, &p)
}
