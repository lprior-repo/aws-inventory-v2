use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    env,
    fmt::{self, Display},
    fs,
    io::Read,
    path::{Path, PathBuf},
};

enum Failure {
    MissingCrateDirectory,
    MissingOutputDirectory,
    SnapshotChanged,
    Io(std::io::Error),
    IntConversion(std::num::TryFromIntError),
    StripPrefix(std::path::StripPrefixError),
    NonUtf8Path,
    Symlink(PathBuf),
    ChangedDuringCapture,
    InvalidReadLength,
    EmptyServiceSet,
    NonUtf8ThinSeedFilename,
}

impl fmt::Debug for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        Display::fmt(self, f)
    }
}

impl Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingCrateDirectory => write!(f, "missing crate directory"),
            Self::MissingOutputDirectory => write!(f, "missing build output directory"),
            Self::SnapshotChanged => {
                write!(
                    f,
                    "embedded catalog sources changed during provenance capture"
                )
            }
            Self::Io(source) => write!(f, "{source}"),
            Self::IntConversion(source) => write!(f, "{source}"),
            Self::StripPrefix(source) => write!(f, "{source}"),
            Self::NonUtf8Path => write!(f, "non-UTF-8 embedded source path"),
            Self::Symlink(path) => {
                write!(
                    f,
                    "embedded catalog source must not be a symlink: {}",
                    path.display()
                )
            }
            Self::ChangedDuringCapture => write!(f, "embedded source changed during capture"),
            Self::InvalidReadLength => write!(f, "invalid embedded source read length"),
            Self::EmptyServiceSet => write!(f, "thin seed service set is empty"),
            Self::NonUtf8ThinSeedFilename => write!(f, "thin seed filename is not UTF-8"),
        }
    }
}

impl std::error::Error for Failure {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(source) => Some(source),
            Self::IntConversion(source) => Some(source),
            Self::StripPrefix(source) => Some(source),
            Self::MissingCrateDirectory
            | Self::MissingOutputDirectory
            | Self::SnapshotChanged
            | Self::NonUtf8Path
            | Self::Symlink(_)
            | Self::ChangedDuringCapture
            | Self::InvalidReadLength
            | Self::EmptyServiceSet
            | Self::NonUtf8ThinSeedFilename => None,
        }
    }
}

impl From<std::io::Error> for Failure {
    fn from(source: std::io::Error) -> Self {
        Self::Io(source)
    }
}

impl From<std::num::TryFromIntError> for Failure {
    fn from(source: std::num::TryFromIntError) -> Self {
        Self::IntConversion(source)
    }
}

impl From<std::path::StripPrefixError> for Failure {
    fn from(source: std::path::StripPrefixError) -> Self {
        Self::StripPrefix(source)
    }
}

const SOURCE_ROOTS: &[&str] = &[
    "build.rs",
    "src/overlay.rs",
    "src/overlay",
    "src/kind_map.rs",
    "src/kind_map",
    "src/names.rs",
    "src/names",
    "src/classes.rs",
    "src/classes",
];

fn main() -> Result<(), Failure> {
    let root =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").ok_or(Failure::MissingCrateDirectory)?);
    let first = snapshot(&root)?;
    if snapshot(&root)? != first {
        return Err(Failure::SnapshotChanged);
    }
    for name in SOURCE_ROOTS {
        println!("cargo:rerun-if-changed={name}");
    }
    for path in &first.1 {
        println!("cargo:rerun-if-changed={}", relative(&root, path)?);
    }
    let output = PathBuf::from(env::var_os("OUT_DIR").ok_or(Failure::MissingOutputDirectory)?);
    thin_services(&root, &output)?;
    fs::write(
        output.join("embedded_sources_sha256.rs"),
        format!(
            "pub(crate) const EMBEDDED_SOURCES_SHA256: [u8; 32] = {:?};\n",
            first.0,
        ),
    )?;
    Ok(())
}

fn snapshot(root: &Path) -> Result<([u8; 32], Vec<PathBuf>), Failure> {
    let mut files = BTreeSet::new();
    for name in SOURCE_ROOTS {
        collect(&root.join(name), &mut files)?;
    }
    let mut inner_files = files
        .into_iter()
        .map(|path| Ok((relative(root, &path)?, path)))
        .collect::<Result<Vec<_>, Failure>>()?;
    inner_files.sort_by(|left, right| left.0.cmp(&right.0));
    let mut hash = Sha256::new();
    hash.update(b"catalog-tool-embedded-sources-v1\0");
    for (name, path) in &inner_files {
        hash.update(u64::try_from(name.len())?.to_le_bytes());
        hash.update(name.as_bytes());
        hash_file(path, &mut hash)?;
    }
    Ok((
        hash.finalize().into(),
        inner_files.into_iter().map(|(_, path)| path).collect(),
    ))
}

fn collect(path: &Path, files: &mut BTreeSet<PathBuf>) -> Result<(), Failure> {
    let kind = fs::symlink_metadata(path)?.file_type();
    if kind.is_dir() {
        for entry in fs::read_dir(path)? {
            collect(&entry?.path(), files)?;
        }
    } else if kind.is_file() && path.extension().is_some_and(|extension| extension == "rs") {
        files.insert(path.to_path_buf());
    } else if kind.is_symlink() {
        return Err(Failure::Symlink(path.to_path_buf()));
    }
    Ok(())
}

fn relative(root: &Path, path: &Path) -> Result<String, Failure> {
    path.strip_prefix(root)?
        .components()
        .map(|component| component.as_os_str().to_str().ok_or(Failure::NonUtf8Path))
        .collect::<Result<Vec<_>, Failure>>()
        .map(|parts| parts.join("/"))
}

fn hash_file(path: &Path, hash: &mut Sha256) -> Result<(), Failure> {
    let mut file = fs::File::open(path)?;
    let length = file.metadata()?.len();
    hash.update(length.to_le_bytes());
    let mut total = 0_u64;
    let mut buffer = [0_u8; 8192];
    let mut eof = false;
    for _ in 0..=length {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            eof = true;
            break;
        }
        total = total
            .checked_add(u64::try_from(read)?)
            .filter(|item_total| *item_total <= length)
            .ok_or(Failure::ChangedDuringCapture)?;
        hash.update(buffer.get(..read).ok_or(Failure::InvalidReadLength)?);
    }
    if !eof || total != length {
        return Err(Failure::ChangedDuringCapture);
    }
    Ok(())
}

fn thin_services(root: &Path, output: &Path) -> Result<(), Failure> {
    let directory = root.join("../harness/seeds/bench");
    println!("cargo:rerun-if-changed={}", directory.display());
    let services = fs::read_dir(&directory)?.try_fold(BTreeSet::new(), |mut services, entry| {
        let path = entry?.path();
        if path
            .extension()
            .is_some_and(|extension| extension == "toml")
        {
            services.insert(path);
        }
        Ok::<_, Failure>(services)
    })?;
    if services.is_empty() {
        return Err(Failure::EmptyServiceSet);
    }
    let mut names = services
        .iter()
        .map(|path| {
            path.file_stem()
                .and_then(|name| name.to_str())
                .ok_or(Failure::NonUtf8ThinSeedFilename)
        })
        .collect::<Result<Vec<_>, Failure>>()?;
    names.sort_unstable();
    fs::write(
        output.join("thin_services.rs"),
        format!("const THIN_SERVICES: &[&str] = &{names:?};\n"),
    )?;
    Ok(())
}
