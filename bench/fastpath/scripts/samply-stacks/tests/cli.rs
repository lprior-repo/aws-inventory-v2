#![forbid(unsafe_code)]

use flate2::{Compression, write::GzEncoder};
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

struct FixtureDir(PathBuf);

impl FixtureDir {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "samply-stacks-cli-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for FixtureDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn write_capture(file: &Path, profile: &Value) {
    let mut gz = GzEncoder::new(File::create(file).unwrap(), Compression::fast());
    serde_json::to_writer(&mut gz, profile).unwrap();
    gz.finish().unwrap();
}

fn convert(capture: &Path, binary: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_samply-stacks"))
        .arg(capture)
        .arg("--binary")
        .arg(binary)
        .output()
        .unwrap()
}

fn make_profile(binary: &Path, address: u64) -> Value {
    json!({
        "libs":[{"path":binary}],
        "threads":[{
            "samples":{"length":2,"stack":[1,1]},
            "stackTable":{"length":2,"frame":[0,1],"prefix":[null,0]},
            "frameTable":{"length":2,"func":[0,1],"address":[0,address]},
            "funcTable":{"length":2,"isJS":[false,false],"resource":[0,0],"name":[null,null]},
            "resourceTable":{"length":1,"lib":[0]}
        }]
    })
}

#[cfg(target_os = "linux")]
#[test]
fn native_symbol_and_unknown_are_emitted_leaf_first_without_path() {
    let dir = FixtureDir::new();
    let binary = dir.0.join("fixture");
    let source = dir.0.join("fixture.rs");
    fs::write(
        &source,
        "#[inline(never)] fn perf_fixture_marker(x: u64) -> u64 {std::hint::black_box(x)+1}\nfn main(){println!(\"{}\",perf_fixture_marker(2));}",
    )
    .unwrap();

    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let built = Command::new(rustc)
        .args(["-C", "debuginfo=1", "-C", "relocation-model=static"])
        .arg(source)
        .arg("-o")
        .arg(&binary)
        .output()
        .unwrap();
    assert!(built.status.success(), "{:?}", built);
    let nm = Command::new("nm")
        .args(["-C", "--defined-only"])
        .arg(&binary)
        .output()
        .unwrap();
    assert!(nm.status.success());
    let matches: Vec<_> = std::str::from_utf8(&nm.stdout)
        .unwrap()
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let addr = fields.next()?;
            fields.next()?;
            (fields.next() == Some("fixture::perf_fixture_marker"))
                .then(|| u64::from_str_radix(addr, 16).unwrap())
        })
        .collect();
    let [address] = matches.as_slice() else {
        panic!("fixture symbol must be unique");
    };

    let capture = dir.0.join("trace.json.gz");
    write_capture(&capture, &make_profile(&binary, *address));
    let output = convert(&capture, &binary);
    assert!(output.status.success(), "{:?}", output);
    let sample =
        "sample:\n    0 fixture::perf_fixture_marker (fixture)\n    1 [unknown] (fixture)\n\n";
    assert_eq!(output.stdout, sample.repeat(2).as_bytes());
    let expected = json!({
        "allowlisted_objects":1,"distinct_stacks":1,"emitted_samples":2,"input_samples":2,
        "max_depth":2,"skipped_frames":0,"skipped_libraries":0,"skipped_samples":0,
        "symbolized_frames":1,"unknown_frames":1
    });
    assert_eq!(
        serde_json::from_slice::<Value>(&output.stderr).unwrap(),
        expected
    );
}

#[test]
fn malformed_sample_table_fails_without_paths_or_partial_output() {
    let dir = FixtureDir::new();
    let capture = dir.0.join("private-capture-name.json.gz");
    let binary = dir.0.join("private-binary-name");
    let mut profile = make_profile(&binary, 1);
    profile["threads"][0]["samples"]["length"] = json!(3);
    write_capture(&capture, &profile);
    let output = convert(&capture, &binary);
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert_eq!(output.stderr, b"invalid sampled table shape or limit\n");
}

#[test]
fn gzip_expansion_ceiling_fails_before_json_or_symbolization() {
    let dir = FixtureDir::new();
    let capture = dir.0.join("private-oversized.json.gz");
    let mut gz = GzEncoder::new(File::create(&capture).unwrap(), Compression::fast());
    let chunk = [b' '; 8192];
    for _ in 0..4097 {
        gz.write_all(&chunk).unwrap();
    }
    gz.finish().unwrap();
    let output = convert(&capture, &dir.0.join("unused"));
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    let error = std::str::from_utf8(&output.stderr).unwrap();
    assert!(
        error.contains("decoded profile exceeds byte limit"),
        "{error}"
    );
    assert!(!error.contains("private-oversized"), "{error}");
}

#[cfg(target_os = "linux")]
#[test]
fn negative_address_skips_only_that_frame() {
    let dir = FixtureDir::new();
    let capture = dir.0.join("negative-address.json.gz");
    let binary = std::env::current_exe().unwrap();
    let mut profile = make_profile(&binary, 0);
    profile["threads"][0]["frameTable"]["address"] = json!([-1, 0]);
    write_capture(&capture, &profile);
    let output = convert(&capture, &binary);
    assert!(output.status.success(), "{:?}", output);
    let stdout = std::str::from_utf8(&output.stdout).unwrap();
    assert_eq!(
        stdout.lines().filter(|l| l.contains("[unknown]")).count(),
        2
    );
    assert_eq!(stdout.lines().filter(|l| l.starts_with("    1")).count(), 0);
    let stats: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(stats["skipped_frames"], 1);
    assert_eq!(stats["emitted_samples"], 2);
}

#[cfg(target_os = "linux")]
#[test]
fn duplicate_native_root_leaf_round_trips_through_renderer()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = FixtureDir::new();
    let binary = dir.0.join("fixture");
    let source = dir.0.join("fixture.rs");
    fs::write(
        &source,
        "#[inline(never)] fn profile_leaf(x: u64) -> u64 { std::hint::black_box(x) + 1 }\n\
         #[inline(never)] fn profile_entry(x: u64) -> u64 { std::hint::black_box(profile_leaf(x)) }\n\
         fn main() { println!(\"{}\", profile_entry(2)); }\n",
    )?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let built = Command::new(rustc)
        .args(["-C", "debuginfo=1", "-C", "relocation-model=static"])
        .arg(source)
        .arg("-o")
        .arg(&binary)
        .output()?;
    assert!(built.status.success(), "{:?}", built.stderr);
    let nm = Command::new("nm")
        .args(["-C", "--defined-only"])
        .arg(&binary)
        .output()?;
    assert!(nm.status.success(), "{:?}", nm.stderr);
    let table = std::str::from_utf8(&nm.stdout)?;
    let address = |symbol| -> Result<u64, Box<dyn std::error::Error>> {
        let offset = table
            .lines()
            .find_map(|line| {
                let mut fields = line.split_whitespace();
                let offset = fields.next()?;
                fields.next()?;
                (fields.next()? == symbol).then_some(offset)
            })
            .ok_or("missing fixture symbol")?;
        Ok(u64::from_str_radix(offset, 16)?)
    };
    let (root, leaf) = (
        address("fixture::profile_entry")?,
        address("fixture::profile_leaf")?,
    );

    let foreign = dir.0.join("not-allowlisted.so");
    fs::write(&foreign, "offline fixture, not an object to inspect")?;
    let capture = dir.0.join("trace.json.gz");
    let mut profile = make_profile(&binary, leaf);
    profile["libs"] = json!([{"path": binary}, {"path": foreign}]);
    profile["threads"][0]["frameTable"]["address"] = json!([root, leaf]);
    write_capture(&capture, &profile);
    let converted = convert(&capture, &binary);
    assert!(converted.status.success(), "{:?}", converted.stderr);
    let diagnostics: Value = serde_json::from_slice(&converted.stderr)?;
    assert_eq!(diagnostics["allowlisted_objects"], 1);
    assert_eq!(diagnostics["skipped_libraries"], 1);
    assert_eq!(diagnostics["emitted_samples"], 2);
    assert_eq!(
        converted.stdout,
        concat!(
            "sample:\n    0 fixture::profile_leaf (fixture)\n",
            "    1 fixture::profile_entry (fixture)\n\n",
        )
        .repeat(2)
        .as_bytes()
    );

    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../perf-flamegraph/Cargo.toml");
    let renderer_target = dir.0.join("renderer-build");
    let renderer_build = Command::new(env!("CARGO"))
        .args(["build", "--offline", "--locked", "--manifest-path"])
        .arg(manifest)
        .arg("--target-dir")
        .arg(&renderer_target)
        .output()?;
    assert!(
        renderer_build.status.success(),
        "{:?}",
        renderer_build.stderr
    );
    let perf_script = dir.0.join("perf-script.txt");
    fs::write(&perf_script, converted.stdout)?;
    let rendered = Command::new(renderer_target.join("debug/perf-flamegraph"))
        .arg(&dir.0)
        .arg("--require-complete")
        .stdin(File::open(perf_script)?)
        .output()?;
    assert!(rendered.status.success(), "{:?}", rendered.stderr);
    let summary: Value = serde_json::from_reader(File::open(dir.0.join("cpu.json"))?)?;
    assert_eq!(
        summary,
        json!({
            "samples": 2, "distinct": 1, "stacks_with_unknown": 0,
            "malformed_frames": 0, "headers": 2, "unresolved": 0,
            "top": [["fixture::profile_leaf", 2]]
        })
    );
    let html = fs::read_to_string(dir.0.join("cpu.html"))?;
    assert!(html.contains(
        r#"{"names":["fixture::profile_entry","fixture::profile_leaf"],"paths":[[2,[0,1]]]}"#
    ));
    assert!(!html.contains("not-allowlisted.so"));
    assert!(!html.contains(&*dir.0.to_string_lossy()));
    Ok(())
}
