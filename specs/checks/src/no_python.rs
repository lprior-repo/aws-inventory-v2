//! Fail the migration gate on tracked Python source and recognized launch hooks.
use std::{error::Error, fs, process::Command};

fn python_source(path: &str) -> bool {
    [".py", ".pyw", ".ipynb"]
        .iter()
        .any(|suffix| path.ends_with(suffix))
}

fn launch_token(line: &str) -> bool {
    line.split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '/')))
        .map(|word| word.rsplit('/').next().unwrap_or(word))
        .any(|word| {
            python_source(word)
                || word
                    .strip_prefix("python")
                    .is_some_and(|version| version.bytes().all(|b| b.is_ascii_digit() || b == b'.'))
        })
}

fn main() -> Result<(), Box<dyn Error>> {
    let files = Command::new("git").args(["ls-files", "-z"]).output()?;
    if !files.status.success() {
        return Err("git ls-files failed".into());
    }
    let mut tracked = 0_usize;
    let mut hooks = 0_usize;
    for bytes in files
        .stdout
        .split(|&byte| byte == 0)
        .filter(|p| !p.is_empty())
    {
        let path = std::str::from_utf8(bytes)?;
        if python_source(path) {
            tracked = tracked.saturating_add(1);
            println!("Python source: {path}");
        } else if path.ends_with(".sh") {
            let script = fs::read_to_string(path)?;
            for (line, entry) in script.lines().enumerate() {
                let entry = entry.trim_start();
                if (!entry.starts_with('#') || entry.starts_with("#!")) && launch_token(entry) {
                    hooks = hooks.saturating_add(1);
                    println!("Python shell hook: {path}:{}", line.saturating_add(1));
                }
            }
        }
    }
    let moon = fs::read_to_string("moon.yml")?;
    let mut tasks = 0_usize;
    for (line, entry) in moon.lines().enumerate() {
        let entry = entry.trim_start();
        if entry.starts_with("command:") && launch_token(entry) {
            tasks = tasks.saturating_add(1);
            println!("Python task: moon.yml:{}: {entry}", line.saturating_add(1));
        }
    }
    println!(
        "Tracked Python files: {tracked}. Python-backed Moon commands: {tasks}. Python shell hooks: {hooks}."
    );
    if tracked != 0 || tasks != 0 || hooks != 0 {
        return Err("AWS Inventory's Python migration is not complete".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::launch_token;

    #[test]
    fn catches_interpreters_and_script_paths_but_not_its_own_target() {
        for entry in [
            "command: [python3, specs/check.py]",
            "#!/usr/bin/env python3.12",
            "port=$(python -c '...')",
            "./specs/check.pyw",
            "env PYTHONPATH=unused /usr/bin/python2.7 -V",
        ] {
            assert!(launch_token(entry), "{entry}");
        }
        for entry in [
            "command: [cargo, run, --bin, no-python]",
            "cargo run --bin python-free-probe",
            "export PYTHONHOME=/dev/null",
        ] {
            assert!(!launch_token(entry), "{entry}");
        }
    }
}
