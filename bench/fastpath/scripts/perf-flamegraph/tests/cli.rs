use std::fs::{self, DirBuilder};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

const COMPLETE: &[u8] = b"worker\n  01 leaf::h0123456789abcdef (/private/worker)\n  02 root (int) (/private/worker)\n\nworker\n  1 [unknown] (/private/libc.so)";
static NEXT: AtomicUsize = AtomicUsize::new(0);

struct Temp(PathBuf);
impl Temp {
    fn new() -> io::Result<Self> {
        for _ in 0..32 {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir()
                .join(format!("perf-flamegraph-test-{}-{id}", std::process::id()));
            match DirBuilder::new().mode(0o700).create(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
        Err(io::Error::other("cannot reserve test output"))
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn invoke(out: &Path, bytes: &[u8]) -> io::Result<Output> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_perf-flamegraph"))
        .arg(out)
        .arg("--require-complete")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut input = child
        .stdin
        .take()
        .ok_or_else(|| io::Error::other("missing child stdin"))?;
    let write = input.write_all(bytes);
    drop(input);
    let output = child.wait_with_output()?;
    if let Err(error) = write
        && error.kind() != io::ErrorKind::BrokenPipe
    {
        return Err(error);
    }
    Ok(output)
}

#[test]
fn renders_complete_profiles_without_disclosing_paths() -> io::Result<()> {
    let out = Temp::new()?;
    let result = invoke(&out.0, COMPLETE)?;
    assert!(result.status.success(), "{:?}", result.stderr);
    let json = fs::read_to_string(out.0.join("cpu.json"))?;
    let html = fs::read_to_string(out.0.join("cpu.html"))?;
    assert!(json.contains("\"samples\": 2"));
    assert!(json.contains("\"unresolved\": 1"));
    assert!(html.contains(r#""names":["root (int)","leaf","[unknown] libc.so"]"#));
    assert!(!html.contains("/private"));
    for name in ["cpu.json", "cpu.html"] {
        assert_eq!(
            fs::metadata(out.0.join(name))?.permissions().mode() & 0o777,
            0o600
        );
    }
    Ok(())
}

#[test]
fn incomplete_or_invalid_input_leaves_no_outputs() -> io::Result<()> {
    let mut incomplete = COMPLETE.to_vec();
    incomplete.extend_from_slice(b"\nworker\n  broken\n");
    for (bytes, message) in [
        (incomplete, "Only 2/3 CPU stacks parsed cleanly"),
        (vec![b'x'; 65_537], "profile line exceeds 64 KiB"),
        (b"private-sample-\xff\n".to_vec(), "Utf8Error"),
    ] {
        let out = Temp::new()?;
        let result = invoke(&out.0, &bytes)?;
        let error = String::from_utf8_lossy(&result.stderr);
        assert!(!result.status.success());
        assert!(error.contains(message), "{error}");
        assert!(!error.contains("private-sample") && !error.contains("bytes: ["));
        assert!(fs::read_dir(&out.0)?.next().is_none());
    }
    Ok(())
}

#[test]
fn existing_html_is_not_replaced_and_partial_json_is_removed() -> io::Result<()> {
    let out = Temp::new()?;
    fs::write(out.0.join("cpu.html"), "original")?;
    assert!(!invoke(&out.0, COMPLETE)?.status.success());
    assert_eq!(fs::read_to_string(out.0.join("cpu.html"))?, "original");
    assert_eq!(fs::read_dir(&out.0)?.count(), 1);
    Ok(())
}
