use std::{error::Error, fs, io, path::PathBuf};

pub(crate) fn load(name: &str) -> Result<String, Box<dyn Error>> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/protocol-tests")
        .join(name);
    fs::read_to_string(&path).map_err(|source| -> Box<dyn Error> {
        let reason = if source.kind() == io::ErrorKind::NotFound {
            format!(
                "missing Smithy protocol fixture {}; restore tests/fixtures/protocol-tests from the pinned Smithy release",
                path.display()
            )
        } else {
            format!(
                "cannot read Smithy protocol fixture {}: {source}",
                path.display()
            )
        };
        Box::new(io::Error::new(source.kind(), reason))
    })
}
