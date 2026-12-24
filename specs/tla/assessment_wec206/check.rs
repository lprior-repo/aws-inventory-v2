use std::{env, io, path::PathBuf, process::Command};

fn main() -> io::Result<()> {
    let root = PathBuf::from(
        env::var_os("CARGO_MANIFEST_DIR")
            .ok_or_else(|| io::Error::other("formal-checks manifest directory unavailable"))?,
    )
    .join("../..")
    .canonicalize()?;
    let runner = root.join("scripts/verify-tla.sh");
    let model = root.join("specs/tla/assessment_wec206");
    let status = Command::new(runner).arg(model).current_dir(root).status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other("aiwec206 TLA+ model failed"))
    }
}
