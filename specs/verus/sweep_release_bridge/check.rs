use std::io::Write as _;
use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    error::Error,
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};
type Check<T = ()> = Result<T, Box<dyn Error>>;
fn emit(args: std::fmt::Arguments<'_>) {
    if let Err(error) = writeln!(std::io::stdout().lock(), "{args}") {
        panic!("failed printing to stdout: {error}");
    }
}
type Pair = (String, String);
type Edge = (String, String, String);
const SUITE: &str = "specs/verus/sweep_release_bridge";
const MODEL_DIR: &str = "specs/tla/sweep_release_receipt";
const MODEL: &str = "SweepReleaseReceipt";
const TLA_FILE: &str = "SweepReleaseReceipt.tla";
const SOURCE: &str = "crates/sweep/src/execution/draining/settlement.rs";
const API: &str = "inventory_engine::limiter::ApiError";

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Check<Self> {
        let root = env::temp_dir().canonicalize()?;
        let nonce = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        for i in 0..16 {
            let path = root.join(format!("sweep-release-{}-{nonce}-{i}", std::process::id()));
            match builder.create(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e.into()),
            }
        }
        Err("could not reserve sweep-release scratch directory".into())
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.0) {
            let _ = writeln!(
                std::io::stderr().lock(),
                "could not clean {}: {e}",
                self.0.display()
            );
        }
    }
}
struct Gate {
    scratch: Scratch,
    repo: PathBuf,
    jar: PathBuf,
    verus: PathBuf,
    verus_home: PathBuf,
}

fn timed(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut command = Command::new("timeout");
    command.args(["--kill-after=5s", "120s"]).arg(program);
    command
}
fn env_path(name: &str) -> Check<PathBuf> {
    let value = env::var_os(name).ok_or_else(|| format!("set {name}"))?;
    Ok(PathBuf::from(value).canonicalize()?)
}
fn replace(source: &str, old: &str, new: &str) -> Check<String> {
    if source.matches(old).count() != 1 {
        return Err(format!("expected one source marker {old:?}").into());
    }
    Ok(source.replacen(old, new, 1))
}
fn capture<'a>(source: &'a str, start: &str, end: &str) -> Check<&'a str> {
    if source.matches(start).count() != 1 {
        return Err(format!("expected one production fragment {start:?}").into());
    }
    let (_, rest) = source
        .split_once(start)
        .ok_or("missing production fragment")?;
    Ok(rest
        .split_once(end)
        .ok_or("production fragment ending drift")?
        .0)
}
impl Gate {
    fn new() -> Check<Self> {
        let gate = Self {
            scratch: Scratch::new()?,
            repo: env::current_dir()?.canonicalize()?,
            jar: env_path("TLA2TOOLS_JAR")?,
            verus: env_path("VERUS_BIN")?,
            verus_home: env_path("VERUS_RUSTUP_HOME")?,
        };
        for (path, expected) in [
            (
                gate.jar.as_path(),
                "28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b",
            ),
            (
                gate.verus.as_path(),
                "e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8",
            ),
            (
                &gate.verus.with_file_name("rust_verify"),
                "b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900",
            ),
        ] {
            gate.pin(path, expected)?;
        }
        Ok(gate)
    }
    fn work(&self, name: &str) -> PathBuf {
        self.scratch.0.join(name)
    }
    fn run(&self, command: &mut Command, want: i32, markers: &[&str]) -> Check<String> {
        let output = command.current_dir(&self.scratch.0).output()?;
        let text = [
            String::from_utf8(output.stdout)?,
            String::from_utf8(output.stderr)?,
        ]
        .concat();
        if output.status.code() != Some(want) || markers.iter().any(|marker| !text.contains(marker))
        {
            return Err(format!(
                "{command:?}: expected {want} and {markers:?}; got {}\n{text}",
                output.status
            )
            .into());
        }
        Ok(text)
    }
    fn pin(&self, path: &Path, expected: &str) -> Check {
        let hash = self.run(timed("sha256sum").stdin(fs::File::open(path)?), 0, &[])?;
        if hash.trim_end() != format!("{expected}  -") {
            return Err(format!("SHA-256 mismatch: {}", path.display()).into());
        }
        Ok(())
    }
    fn pin_fragment(&self, source: &str, expected: &str) -> Check {
        let path = self.work("fragment.txt");
        fs::write(&path, source)?;
        self.pin(&path, expected)?;
        emit(format_args!("production fragment SHA-256: {expected}"));
        Ok(())
    }
    fn template(&self, name: &str) -> Check<String> {
        Ok(fs::read_to_string(self.repo.join(SUITE).join(name))?)
    }
    fn tlc(&self, input: &str, dump: bool) -> Check<String> {
        fs::write(self.work(TLA_FILE), input)?;
        fs::copy(
            self.repo.join(MODEL_DIR).join("Production.cfg"),
            self.work("Production.cfg"),
        )?;
        let mut command = timed("java");
        command.args(["-Xmx192m", "-cp"]).arg(&self.jar).args([
            "tlc2.TLC",
            "-workers",
            "1",
            "-config",
            "Production.cfg",
        ]);
        if dump {
            command.args(["-dump", "dot,actionlabels", "states.dot"]);
        }
        self.run(
            command.arg(MODEL),
            0,
            &[
                "Model checking completed. No error has been found.",
                "416 states generated, 416 distinct states found",
            ],
        )
    }
    fn native(&self, source: &str, want: i32) -> Check<String> {
        fs::write(self.work("native.rs"), source)?;
        self.run(
            timed("rustc").args(["--edition=2024", "-Dwarnings", "native.rs", "-o", "native"]),
            0,
            &[],
        )?;
        self.run(&mut timed(self.work("native")), want, &[])
    }
    fn prove(&self, source: &str, want: i32, count: &str) -> Check {
        fs::write(self.work("prove.rs"), source)?;
        let mut command = timed(&self.verus);
        command
            .env("RUSTUP_HOME", &self.verus_home)
            .env("RUSTUP_TOOLCHAIN", "1.100.1");
        let result = self.run(
            command.arg("prove.rs"),
            want,
            &[count, "verification results::"],
        )?;
        if want != 0 && !result.contains("postcondition not satisfied") {
            return Err(result.into());
        }
        emit(format_args!("{count}"));
        Ok(())
    }
}

fn categories(text: &str) -> Check<BTreeSet<Pair>> {
    text.lines()
        .filter(|line| line.contains(','))
        .map(|line| {
            let (left, right) = line.split_once(',').ok_or("invalid native category")?;
            if right.contains(',') {
                return Err("invalid native category width".into());
            }
            Ok((left.to_owned(), right.to_owned()))
        })
        .collect()
}

fn dot_fields(label: &str) -> Check<BTreeMap<&str, &str>> {
    let mut fields = BTreeMap::new();
    for part in label.split(r"\n") {
        let Some((name, value)) = part
            .strip_prefix(r"/\\ ")
            .and_then(|part| part.split_once(" = "))
        else {
            continue;
        };
        let value = match value
            .strip_prefix(r#"\""#)
            .and_then(|value| value.strip_suffix(r#"\""#))
        {
            Some(unquoted) => unquoted,
            None => value,
        };
        if fields.insert(name, value).is_some() {
            return Err("duplicate TLC dot field".into());
        }
    }
    Ok(fields)
}

fn dot_categories(dot: &str) -> Check<BTreeSet<Pair>> {
    let mut counts = BTreeMap::<Pair, usize>::new();
    for line in dot.lines() {
        let Some((_, after)) = line.split_once(r#"[label=""#) else {
            continue;
        };
        let Some((label, _)) = after.split_once(r#"",tooltip="#) else {
            continue;
        };
        let fields = dot_fields(label)?;
        if [
            fields.get("phase"),
            fields.get("cancelled"),
            fields.get("attempts"),
            fields.get("first"),
        ] == [Some(&"Done"), Some(&"TRUE"), Some(&"2"), Some(&"Ok")]
        {
            let left = fields.get("work").ok_or("missing TLC work result")?;
            let right = fields.get("output").ok_or("missing TLC output result")?;
            *counts
                .entry(((*left).to_owned(), (*right).to_owned()))
                .or_default() += 1;
        }
    }
    if counts.len() != 4 || counts.values().any(|count| *count != 4) {
        return Err(format!("unexpected reached TLC categories: {counts:?}").into());
    }
    Ok(counts.into_keys().collect())
}

fn result_case(
    gate: &Gate,
    expression: &str,
    want: i32,
    expected: &BTreeSet<Pair>,
    witness: Option<&str>,
    delta: BTreeSet<Pair>,
) -> Check {
    let native = replace(
        &gate.template("native.rs.in")?,
        "PRODUCTION_MATCH",
        expression,
    )?;
    let output = gate.native(&native, want)?;
    let mismatches = output
        .lines()
        .filter_map(|line| line.strip_prefix("typed receipt mismatch: "))
        .collect::<Vec<_>>();
    if mismatches != witness.into_iter().collect::<Vec<_>>()
        || categories(&output)?
            .symmetric_difference(expected)
            .cloned()
            .collect::<BTreeSet<_>>()
            != delta
    {
        return Err(format!("wrong native result receipt: {output}").into());
    }
    let body = replace(
        expression,
        "ApiError::Cancelled.into()",
        "SweepError::Api(ApiError::Cancelled)",
    )?;
    let proof = replace(&gate.template("proof.rs.in")?, "PRODUCTION_MATCH", &body)?;
    gate.prove(
        &proof,
        i32::from(witness.is_some()),
        if witness.is_some() {
            "0 verified, 1 errors"
        } else {
            "1 verified, 0 errors"
        },
    )
}

fn result(gate: &Gate, source: &str, tla: &str) -> Check {
    let expression = capture(
        source,
        "phase: \"lease release\",\n        })??;\n    ",
        "\n}\n",
    )?;
    gate.pin_fragment(
        expression,
        "7ea548eac8e57b566a6c87f0b7481188fab06ab7defda70773fa750bdbb68d8d",
    )?;
    let lib = fs::read_to_string(gate.repo.join("crates/sweep/src/lib.rs"))?;
    let sweep_error = capture(&lib, "pub enum SweepError {", "\n}")?;
    if !sweep_error.contains(&format!("Api(#[from] {API})")) {
        return Err("production ApiError conversion changed".into());
    }
    let expression = expression.replace(&format!("{API}::"), "ApiError::");
    let log = gate.tlc(tla, true)?;
    let expected = dot_categories(&fs::read_to_string(gate.work("states.dot"))?)?;
    let summary = log
        .lines()
        .find(|line| line.contains("0 states left on queue"))
        .ok_or("missing TLC state census")?;
    emit(format_args!("{summary}"));
    result_case(gate, &expression, 0, &expected, None, BTreeSet::new())?;
    emit(format_args!(
        "Two-way match over four categories from 16 reached states"
    ));
    for (label, old, new, witness, changed) in [
        (
            "API timeout mistaken for cancellation",
            "Err(SweepError::Api(ApiError::Cancelled))",
            "Err(SweepError::Api(ApiError::Cancelled | ApiError::Timeout))",
            "Err(Api(Timeout))",
            [("WorkError".to_owned(), "Cancelled".to_owned())]
                .into_iter()
                .collect(),
        ),
        (
            "operation error payload overwritten",
            "Err(error) => Err(error),",
            "Err(SweepError::Operation(_)) => Err(SweepError::Operation(\"first\")),\n        Err(error) => Err(error),",
            "Err(Operation(\"second\"))",
            BTreeSet::new(),
        ),
    ] {
        result_case(
            gate,
            &replace(&expression, old, new)?,
            2,
            &expected,
            Some(witness),
            changed,
        )?;
        emit(format_args!("Caught: {label}"));
    }
    Ok(())
}

fn edge(values: [&str; 3]) -> Edge {
    let [a, b, c] = values.map(str::to_owned);
    (a, b, c)
}
fn fold_model(gate: &Gate, tla: &str) -> Check<BTreeSet<Edge>> {
    let tla = replace(tla, "EXTENDS Naturals", "EXTENDS Naturals, TLC")?;
    let tla = replace(
        &tla,
        "THEN r ELSE first\n           /\\ UNCHANGED",
        "THEN r ELSE first\n           /\\ PrintT(<<\"FOLD\", first, oracle[attempts + 1], first'>>)\n           /\\ UNCHANGED",
    )?;
    let output = gate.tlc(&tla, false)?;
    let edges = output
        .lines()
        .filter_map(|line| {
            line.strip_prefix("<<\"FOLD\", \"")
                .and_then(|line| line.strip_suffix("\">>"))
        })
        .map(|line| {
            Ok(edge(
                line.split("\", \"")
                    .collect::<Vec<_>>()
                    .try_into()
                    .map_err(|_| "invalid TLC fold edge")?,
            ))
        })
        .collect::<Check<BTreeSet<_>>>()?;
    let expected: BTreeSet<_> = ["Ok", "Error1", "Error2"]
        .into_iter()
        .flat_map(|prior| {
            ["Ok", "Stale", "Error1", "Error2"]
                .map(move |reply| (prior.to_owned(), reply.to_owned()))
        })
        .collect();
    if edges.len() != expected.len()
        || edges
            .iter()
            .map(|(a, b, _)| (a.clone(), b.clone()))
            .collect::<BTreeSet<_>>()
            != expected
    {
        return Err(format!("missing or ambiguous reached fold rows: {edges:?}").into());
    }
    emit(format_args!(
        "TLC Production: 416 states, {} distinct fold edges",
        edges.len()
    ));
    Ok(edges)
}

fn fold_case(
    gate: &Gate,
    normalize: &str,
    fold: &str,
    expected: &BTreeSet<Edge>,
    missing: BTreeSet<Edge>,
    extra: BTreeSet<Edge>,
    want: i32,
) -> Check {
    let native = replace(
        &gate.template("fold_native.rs.in")?,
        "PRODUCTION_NORMALIZE",
        normalize,
    )?;
    let native = replace(&native, "PRODUCTION_FOLD", fold)?;
    let output = gate.native(&native, 0)?;
    if output.lines().count() != 12 {
        return Err("missing native fold edges".into());
    }
    let actual = output
        .lines()
        .map(|line| {
            Ok(edge(
                line.split(',')
                    .collect::<Vec<_>>()
                    .try_into()
                    .map_err(|_| "invalid native fold edge")?,
            ))
        })
        .collect::<Check<BTreeSet<_>>>()?;
    if actual.len() != 12
        || expected
            .difference(&actual)
            .cloned()
            .collect::<BTreeSet<_>>()
            != missing
        || actual
            .difference(expected)
            .cloned()
            .collect::<BTreeSet<_>>()
            != extra
    {
        return Err(format!("unexpected native/TLC fold edge differences: {actual:?}").into());
    }
    let normalize = normalize
        .replace("=> Ok(())", "=> FoldResult::Ok")
        .replace("=> Err(SweepError::", "=> FoldResult::Err(SweepError::");
    let proof = replace(
        &gate.template("fold_proof.rs.in")?,
        "PRODUCTION_NORMALIZE",
        &normalize,
    )?;
    let proof = replace(&proof, "PRODUCTION_FOLD", fold)?;
    gate.prove(
        &proof,
        want,
        if want == 0 {
            "2 verified, 0 errors"
        } else {
            "1 verified, 1 errors"
        },
    )
}

fn fold(gate: &Gate, source: &str, tla: &str) -> Check {
    let normal = format!(
        "{{{}}}",
        capture(source, "match store.release_lease(lease).await {", "}")?
    );
    let fall = capture(source, ".fold(Ok(()), |prior, next| async move { ", " })")?;
    gate.pin_fragment(
        &format!("{normal}\n{fall}"),
        "dcc9bc7cab95d55f89e59116b6c6eb5f46f23e122bd33d1d5c81b431006f53b5",
    )?;
    let normalize = format!("match reply {normal}");
    let expected = fold_model(gate, tla)?;
    fold_case(
        gate,
        &normalize,
        fall,
        &expected,
        BTreeSet::new(),
        BTreeSet::new(),
        0,
    )?;
    let stale = replace(
        &normalize,
        "Ok(()) | Err(StoreError::StaleLease) => Ok(()),",
        "Ok(()) => Ok(()),",
    )?;
    let latest = replace(fall, "prior.and(next)", "next.and(prior)")?;
    fold_case(
        gate,
        &stale,
        fall,
        &expected,
        [edge(["Ok", "Stale", "Ok"])].into_iter().collect(),
        [edge(["Ok", "Stale", "Stale"])].into_iter().collect(),
        1,
    )?;
    emit(format_args!("Caught: Stale becomes a hard error"));
    fold_case(
        gate,
        &normalize,
        &latest,
        &expected,
        [
            edge(["Error1", "Error2", "Error1"]),
            edge(["Error2", "Error1", "Error2"]),
        ]
        .into_iter()
        .collect(),
        [
            edge(["Error1", "Error2", "Error2"]),
            edge(["Error2", "Error1", "Error1"]),
        ]
        .into_iter()
        .collect(),
        1,
    )?;
    emit(format_args!("Caught: Last hard error overwrites first"));
    Ok(())
}

fn main() -> Check {
    let arguments = env::args().skip(1).collect::<Vec<_>>();
    let gate = Gate::new()?;
    let source = fs::read_to_string(gate.repo.join(SOURCE))?;
    let tla = fs::read_to_string(gate.repo.join(MODEL_DIR).join(TLA_FILE))?;
    match arguments.as_slice() {
        [mode] if mode == "result" => result(&gate, &source, &tla),
        [mode] if mode == "fold" => fold(&gate, &source, &tla),
        _ => Err("usage: check-sweep-release {result|fold}".into()),
    }
}
