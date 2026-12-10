use crate::digest;
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const MACHINE: &str = "aws-inventory-verification-machine-v1";
const REVIEW: &str = "aws-inventory-verification-review-v1";
const SIGNOFF: &str = "aws-inventory-verification-signoff-v1";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Finding {
    lane: String,
    diagnostic: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Review {
    evidence_sha256: String,
    production_call_path: String,
    invariant_and_negative_controls: String,
    trust_ledger: String,
    findings: Vec<Finding>,
}

pub fn machine(packet: &Path, authorities: &Authorities, evidence: &[u8]) -> Result<()> {
    signed(
        authorities,
        "runner",
        MACHINE,
        evidence,
        &packet.join("evidence.json.sig"),
    )
}

pub fn handoff(packet: &Path, authorities: &Authorities, evidence_hash: &str) -> Result<String> {
    let review = fs::read(packet.join("review.json"))?;
    signed(
        authorities,
        "reviewer",
        REVIEW,
        &review,
        &packet.join("review.json.sig"),
    )?;
    let statement: Review = serde_json::from_slice(&review)?;
    ensure!(
        statement.evidence_sha256 == evidence_hash,
        "review belongs to a different evidence bundle"
    );
    for finding in &statement.findings {
        eprintln!("Return to {}: {}", finding.lane, finding.diagnostic);
    }
    ensure!(
        statement.findings.is_empty(),
        "adversarial review has unresolved findings"
    );
    ensure!(
        [
            statement.production_call_path,
            statement.invariant_and_negative_controls,
            statement.trust_ledger
        ]
        .iter()
        .all(|s| !s.trim().is_empty()),
        "review must explain call-site non-bypass, invariant strength and trust classification"
    );
    Ok(format!(
        "{SIGNOFF}\nevidence_sha256={evidence_hash}\nreview_sha256={}\n",
        digest(&review)
    ))
}

pub fn confirm(packet: &Path, authorities: &Authorities, expected: &[u8]) -> Result<()> {
    let presented = fs::read(packet.join("approval.txt"))?;
    ensure!(
        presented == expected,
        "maintainer approval does not bind this review and evidence"
    );
    signed(
        authorities,
        "maintainer",
        SIGNOFF,
        expected,
        &packet.join("approval.txt.sig"),
    )
}

pub struct Authorities {
    allowed: String,
    ssh_keygen: PathBuf,
}

pub fn authorities(file: &Path, tool_pins: &BTreeMap<String, String>) -> Result<Authorities> {
    let ssh_keygen = pinned_ssh_keygen(tool_pins)?;
    let raw = fs::read_to_string(file)?;
    let mut out = String::new();
    let mut roles = std::collections::BTreeMap::new();
    for line in raw
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let words: Vec<_> = line.split_whitespace().collect();
        let [
            role @ ("runner" | "reviewer" | "maintainer"),
            "ssh-ed25519",
            key,
        ] = words.as_slice()
        else {
            anyhow::bail!(
                "authorities require runner, reviewer and maintainer Ed25519 public keys"
            );
        };
        ensure!(
            key.len() == 68
                && key
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/'),
            "invalid Ed25519 key encoding"
        );
        ensure!(
            roles.insert(*role, *key).is_none(),
            "duplicate authority role"
        );
        writeln!(out, "{role} ssh-ed25519 {key}")?;
    }
    ensure!(
        roles.len() == 3,
        "runner, reviewer and maintainer keys are required"
    );
    let distinct: std::collections::BTreeSet<_> = roles.values().collect();
    ensure!(
        distinct.len() == 3,
        "authority roles must have distinct keys"
    );
    Ok(Authorities {
        allowed: out,
        ssh_keygen,
    })
}

/// Resolve `ssh-keygen` once and refuse it unless it matches the reviewed pin.
pub(crate) fn pinned_ssh_keygen(tool_pins: &BTreeMap<String, String>) -> Result<PathBuf> {
    let pin = tool_pins
        .get("ssh-keygen")
        .context("policy must pin ssh-keygen under [tool_pins]")?;
    let path = Path::new("/usr/bin/ssh-keygen").canonicalize()?;
    ensure!(
        crate::digest_file(&path)? == *pin,
        "ssh-keygen does not match its reviewed digest"
    );
    Ok(path)
}

fn signed(
    authorities: &Authorities,
    role: &str,
    namespace: &str,
    data: &[u8],
    sig: &Path,
) -> Result<()> {
    let dir = tempfile::tempdir()?;
    let signers = dir.path().join("signers");
    fs::write(&signers, &authorities.allowed)?;
    let mut child = Command::new(&authorities.ssh_keygen)
        .args(["-Y", "verify", "-f"])
        .arg(signers)
        .args(["-I", role, "-n", namespace, "-s"])
        .arg(sig)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let input = child
        .stdin
        .take()
        .context("missing signature verification stdin")?
        .write_all(data);
    let output = child.wait_with_output()?;
    ensure!(
        output.status.success(),
        "{role} signature rejected: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    input?;
    Ok(())
}
