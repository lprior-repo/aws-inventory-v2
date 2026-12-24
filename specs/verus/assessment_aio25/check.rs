use std::{env, io, path::PathBuf, process::Command};

fn main() -> io::Result<()> {
    let root = PathBuf::from(
        env::var_os("CARGO_MANIFEST_DIR")
            .ok_or_else(|| io::Error::other("formal-checks manifest directory is unavailable"))?,
    )
    .join("../..");
    let runner = root.join("specs/verus/assessment_aio25/run.sh");
    let status = Command::new(runner).current_dir(root).status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other("aio25 deadline Verus proof failed"))
    }
}
