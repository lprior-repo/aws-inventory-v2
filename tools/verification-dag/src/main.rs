mod command;
mod policy;
mod review;
mod tools;
mod trust;
mod tsv;
mod writer;

use anyhow::{Context, Result, ensure};
use clap::{Parser, Subcommand, ValueEnum};
use policy::Policy;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use tools::Tools;

#[derive(Parser)]
#[command(about = "Frozen-source TLA+, DST, Flux and Verus gate for scoped inventory obligations")]
struct Cli {
    #[arg(long, default_value = ".", global = true)]
    root: PathBuf,
    #[arg(long, env = "VERIFICATION_POLICY_SHA256")]
    policy_sha256: String,
    #[command(subcommand)]
    phase: Phase,
}

#[derive(Subcommand)]
enum Phase {
    #[command(
        about = "Print the pinned scope and trusted boundaries before handing out proof work"
    )]
    Map,
    #[command(about = "Produce an unattested bundle. Use only on the protected runner for signoff")]
    Check {
        #[arg(long)]
        out: PathBuf,
    },
    #[command(about = "Run one or all slices as diagnostics, without producing a packet")]
    Diagnose { slice: Option<Slice> },
    #[command(
        about = "Require a signed independent review with zero findings before human signoff"
    )]
    Review {
        packet: PathBuf,
        #[arg(long, env = "VERIFICATION_AUTHORITIES")]
        authorities: PathBuf,
    },
    #[command(
        about = "Verify three signatures, rerun the lanes, and publish the verified snapshot"
    )]
    Accept {
        packet: PathBuf,
        #[arg(long, env = "VERIFICATION_AUTHORITIES")]
        authorities: PathBuf,
        #[arg(long)]
        out: PathBuf,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum Slice {
    Tsv,
    Writer,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Evidence {
    scope: String,
    policy_sha256: String,
    inputs: BTreeMap<String, String>,
    tools: BTreeMap<String, String>,
    artifacts: BTreeMap<String, String>,
}

fn main() -> std::process::ExitCode {
    match execute(Cli::parse()) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("BLOCKED: {error:#}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn execute(cli: Cli) -> Result<()> {
    let root = cli.root.canonicalize()?;
    let policy = Policy::load(&root, &cli.policy_sha256)?;
    let scratch = tempfile::tempdir()?;
    let only = match &cli.phase {
        Phase::Diagnose { slice } => *slice,
        _ => None,
    };
    let inputs = policy.snapshot(&root, scratch.path(), only)?;
    let context = RunContext {
        policy: &policy,
        pin: &cli.policy_sha256,
        snapshot: scratch.path(),
        inputs,
    };
    match cli.phase {
        Phase::Map => println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "scope": policy.scope, "boundaries": policy.boundaries, "inputs": context.inputs,
                "steps": ["writer (TLA+/DST)", "tsv-bridge (TLA+/native)", "flux", "verus", "runner attestation", "review", "accept"],
            }))?
        ),
        Phase::Check { out } => {
            let evidence = context.check(&out, None)?;
            let data = serde_json::to_vec_pretty(&evidence)?;
            fs::write(out.join("evidence.json"), &data)?;
            println!("UNATTESTED: {} sha256={}", out.display(), digest(&data));
        }
        Phase::Diagnose { slice } => {
            let out = tempfile::tempdir()?;
            context.check(&out.path().join("diagnostic"), slice)?;
            println!("DIAGNOSTICS ONLY: no review packet produced");
        }
        Phase::Review {
            packet,
            authorities,
        } => {
            let authorities = review::authorities(&authorities, &context.policy.tool_pins)?;
            let draft = tempfile::tempdir()?;
            let (_, approval) = context.stage_review(&packet, &authorities, draft.path())?;
            fs::File::create_new(packet.join("approval.txt"))?.write_all(approval.as_bytes())?;
            println!(
                "REVIEWED: sign approval.txt with the maintainer key, namespace aws-inventory-verification-signoff-v1"
            );
        }
        Phase::Accept {
            packet,
            authorities,
            out,
        } => {
            context.accept(
                &packet,
                &review::authorities(&authorities, &context.policy.tool_pins)?,
                &out,
            )?;
        }
    }
    Ok(())
}

struct RunContext<'a> {
    policy: &'a Policy,
    pin: &'a str,
    snapshot: &'a Path,
    inputs: BTreeMap<String, String>,
}

impl RunContext<'_> {
    fn check(&self, out: &Path, only: Option<Slice>) -> Result<Evidence> {
        let Self {
            policy,
            pin,
            snapshot,
            inputs,
        } = self;
        fs::create_dir(out).context("evidence requires a new output directory")?;
        let generated = snapshot.join("generated");
        let tsv = generated.join("tsv");
        let writer = generated.join("writer");
        let have_tsv = !matches!(only, Some(Slice::Writer));
        let have_writer = !matches!(only, Some(Slice::Tsv));
        if have_tsv {
            fs::create_dir_all(&tsv)?;
            tsv::generate(snapshot, &tsv)?;
        }
        if have_writer {
            fs::create_dir_all(&writer)?;
            writer::generate(snapshot, &writer)?;
        }
        let (closure, changed, ledger) = policy.scan(snapshot, &generated, inputs, only)?;
        let mut setup = String::new();
        let tools = Tools::discover(snapshot, &mut setup, have_tsv, &policy.tool_pins)?;
        let fingerprints = tools.attest(&policy.tool_pins)?;
        let mut artifacts = BTreeMap::new();
        artifact(out, &mut artifacts, "tools.log", setup.as_bytes())?;
        artifact(
            out,
            &mut artifacts,
            "trust.json",
            &serde_json::to_vec_pretty(&serde_json::json!({
                "closure": closure, "changed_proof_candidates": changed, "TRUSTED": ledger,
                "external_tcb": policy.boundaries,
            }))?,
        )?;
        if have_tsv {
            lane(out, &mut artifacts, "tsv-bridge", only, |log| {
                tsv::bridge(snapshot, &tsv, &tools, log)
            })?;
            lane(out, &mut artifacts, "flux", only, |log| {
                tsv::flux(&tsv, &tools, log)
            })?;
            lane(out, &mut artifacts, "verus", only, |log| {
                tsv::verus(&tsv, &tools, log)
            })?;
        }
        if have_writer {
            lane(out, &mut artifacts, "writer", only, |log| {
                writer::run(snapshot, &writer, &tools, log)
            })?;
        }
        retain_sources(&generated, &generated, out, &mut artifacts)?;
        ensure!(
            tools.attest(&policy.tool_pins)? == fingerprints,
            "toolchain drift during verification"
        );
        Ok(Evidence {
            scope: policy.scope.clone(),
            policy_sha256: (*pin).into(),
            inputs: inputs.clone(),
            tools: fingerprints,
            artifacts,
        })
    }

    fn accept(&self, packet: &Path, authorities: &review::Authorities, out: &Path) -> Result<()> {
        ensure!(!out.exists(), "accepted packet output already exists");
        let parent = out
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map_or(Path::new("."), |p| p);
        let work = tempfile::tempdir_in(parent)?;
        let snapshot = work.path().join("accepted");
        fs::create_dir(&snapshot)?;
        let (reviewed, approval) = self.stage_review(packet, authorities, &snapshot)?;
        for name in ["approval.txt", "approval.txt.sig"] {
            stage_file(packet, &snapshot, name, 64 * 1024)?;
        }
        review::confirm(&snapshot, authorities, approval.as_bytes())?;
        let reproduced = self.check(&work.path().join("machine-recheck"), None)?;
        compare_reproduced(&reviewed, &reproduced)?;
        ensure!(!out.exists(), "accepted packet output already exists");
        fs::rename(&snapshot, out)?;
        println!(
            "SIGNED OFF: {} only; accepted snapshot: {}",
            self.policy.scope,
            out.display()
        );
        Ok(())
    }

    fn stage_review(
        &self,
        packet: &Path,
        auth: &review::Authorities,
        snapshot: &Path,
    ) -> Result<(Evidence, String)> {
        let data = stage_file(packet, snapshot, "evidence.json", 1024 * 1024)?;
        stage_file(packet, snapshot, "evidence.json.sig", 64 * 1024)?;
        review::machine(snapshot, auth, &data)?;
        let evidence: Evidence = serde_json::from_slice(&data)?;
        ensure!(
            evidence.policy_sha256 == self.pin
                && evidence.scope == self.policy.scope
                && evidence.inputs == self.inputs,
            "bundle no longer matches reviewed inputs"
        );
        stage_artifacts(packet, snapshot, &evidence)?;
        stage_file(packet, snapshot, "review.json", 1024 * 1024)?;
        stage_file(packet, snapshot, "review.json.sig", 64 * 1024)?;
        let approval = review::handoff(snapshot, auth, &digest(&data))?;
        Ok((evidence, approval))
    }
}

fn compare_reproduced(reviewed: &Evidence, reproduced: &Evidence) -> Result<()> {
    ensure!(
        reviewed.tools == reproduced.tools,
        "different verifier tools from reviewed evidence"
    );
    ensure!(
        reviewed.artifacts.keys().eq(reproduced.artifacts.keys()),
        "reviewed artifact inventory differs"
    );
    reproduced
        .artifacts
        .iter()
        .filter(|(path, _)| path.starts_with("generated/") || path.as_str() == "trust.json")
        .try_for_each(|(path, hash)| {
            ensure!(
                reviewed.artifacts.get(path) == Some(hash),
                "reviewed source or trust scan differs: {path}"
            );
            Ok(())
        })
}

fn lane(
    out: &Path,
    artifacts: &mut BTreeMap<String, String>,
    name: &str,
    only: Option<Slice>,
    run: impl FnOnce(&mut String) -> Result<()>,
) -> Result<()> {
    let mut log = String::new();
    let result = run(&mut log);
    artifact(out, artifacts, &format!("{name}.log"), log.as_bytes())?;
    if only.is_some() || result.is_err() {
        print!("{log}");
    }
    result.with_context(|| {
        format!(
            "lane {name}; see {}",
            out.join(format!("{name}.log")).display()
        )
    })?;
    println!("CHECKED {name}");
    Ok(())
}

fn stage_file(packet: &Path, snapshot: &Path, name: &str, limit: u64) -> Result<Vec<u8>> {
    let source = policy::regular(packet, name)?;
    let mut data = Vec::new();
    fs::File::open(source)?
        .take(limit.saturating_add(1))
        .read_to_end(&mut data)?;
    ensure!(
        u64::try_from(data.len())? <= limit,
        "oversized packet file: {name}"
    );
    let target = snapshot.join(name);
    fs::create_dir_all(target.parent().context("missing packet parent")?)?;
    fs::File::create_new(target)?.write_all(&data)?;
    Ok(data)
}

fn stage_artifacts(packet: &Path, snapshot: &Path, evidence: &Evidence) -> Result<()> {
    for name in [
        "tools.log",
        "trust.json",
        "tsv-bridge.log",
        "flux.log",
        "verus.log",
        "writer.log",
    ] {
        ensure!(
            evidence.artifacts.contains_key(name),
            "bundle missing {name}"
        );
    }
    for (name, expected) in &evidence.artifacts {
        ensure!(
            name.starts_with("generated/")
                || matches!(
                    name.as_str(),
                    "tools.log"
                        | "trust.json"
                        | "tsv-bridge.log"
                        | "flux.log"
                        | "verus.log"
                        | "writer.log"
                ),
            "invalid evidence artifact: {name}"
        );
        let data = stage_file(packet, snapshot, name, 256 * 1024 * 1024)?;
        ensure!(digest(&data) == *expected, "evidence changed: {name}");
    }
    Ok(())
}

fn retain_sources(
    root: &Path,
    dir: &Path,
    out: &Path,
    artifacts: &mut BTreeMap<String, String>,
) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let path = entry.path();
        if kind.is_dir() {
            retain_sources(root, &path, out, artifacts)?;
        } else if kind.is_file() && path.extension().is_some_and(|e| e == "rs") {
            let name = path
                .strip_prefix(root)?
                .to_str()
                .context("generated path must be UTF-8")?;
            artifact(
                out,
                artifacts,
                &format!("generated/{name}"),
                &fs::read(&path)?,
            )?;
        }
    }
    Ok(())
}

fn artifact(
    out: &Path,
    artifacts: &mut BTreeMap<String, String>,
    file: &str,
    bytes: &[u8],
) -> Result<()> {
    let path = out.join(file);
    fs::create_dir_all(path.parent().context("missing evidence parent")?)?;
    fs::write(path, bytes)?;
    artifacts.insert(file.to_owned(), digest(bytes));
    Ok(())
}

fn digest(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

fn hex(bytes: &[u8]) -> String {
    fn digit(n: u8) -> char {
        char::from(if n < 10 {
            b'0'.saturating_add(n)
        } else {
            b'a'.saturating_add(n.saturating_sub(10))
        })
    }
    bytes
        .iter()
        .flat_map(|b| [digit(b >> 4), digit(b & 15)])
        .collect()
}

pub(crate) fn digest_file(path: &Path) -> Result<String> {
    let mut file = fs::File::open(path).with_context(|| format!("opening {}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 16 * 1024];
    loop {
        let len = file.read(&mut buffer)?;
        if len == 0 {
            break;
        }
        hasher.update(buffer.get(..len).context("invalid hash read length")?);
    }
    Ok(hex(&hasher.finalize()))
}

#[cfg(test)]
mod cli_tests {
    use clap::CommandFactory;
    #[test]
    fn command_definition_is_consistent() {
        super::Cli::command().debug_assert();
    }
}
