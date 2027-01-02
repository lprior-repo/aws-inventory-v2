use std::io::Write;
use std::{
    error::Error as StdError,
    fs, io,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

#[derive(Debug)]
enum Error {
    RegistryChanged {
        path: PathBuf,
    },
    WriteInProgress {
        path: PathBuf,
    },
    RegistryTooLarge {
        path: PathBuf,
        limit: u64,
    },
    Io {
        path: PathBuf,
        source: io::Error,
    },
    PublicationCleanup {
        original: Box<Error>,
        path: PathBuf,
        cleanup: io::Error,
    },
}

fn io_error(path: &Path, source: io::Error) -> Error {
    Error::Io {
        path: path.to_path_buf(),
        source,
    }
}

include!("field_helpers.rs");

#[path = "publisher.rs"]
mod publisher;

struct CompareCase<'a> {
    writer: u8,
    wanted: &'a [u8],
    snapshot: u8,
    original: Option<&'a [u8]>,
    destination: u8,
    installed: Option<&'a [u8]>,
}

fn run_case(root: &Path, case_data: CompareCase<'_>) -> Result<(), Box<dyn StdError>> {
    let CompareCase {
        writer,
        wanted,
        snapshot,
        original,
        destination,
        installed,
    } = case_data;
    let case = root.join(format!("{writer}-{snapshot}-{destination}"));
    fs::create_dir(&case)?;
    let path = case.join("registry");
    if let Some(data) = installed {
        fs::write(&path, data)?;
    }
    let before = installed
        .map(|_| fs::metadata(&path).map(|m| m.ino()))
        .transpose()?;
    let result = publisher::publish_bytes(&path, original, wanted, 64);
    if case.join("registry.tmp").try_exists()? {
        return Err("owned temporary remains".into());
    }
    let after = publisher::read_bytes(&path, 64).map_err(|err| format!("{err:?}"))?;
    let disposition = match result {
        Err(Error::RegistryChanged { path: changed })
            if changed == path && after.as_deref() == installed =>
        {
            0
        }
        Ok(()) if after.as_deref() == Some(wanted) => {
            let inode = fs::metadata(&path)?.ino();
            if before == Some(inode) { 1 } else { 2 }
        }
        other => return Err(format!("bad publication outcome {other:?}").into()),
    };
    if let Err(error) = writeln!(
        io::stdout().lock(),
        "RECEIPT {writer} {snapshot} {destination} {disposition}"
    ) {
        panic!("failed printing to stdout: {error}");
    }
    Ok(())
}

struct SnapshotCase<'a> {
    root: &'a Path,
    contents: [(u8, Option<&'a [u8]>); 4],
    writer: u8,
    wanted: &'a [u8],
    snapshot: u8,
    original: Option<&'a [u8]>,
}

fn run_snapshot(case: SnapshotCase<'_>) -> Result<(), Box<dyn StdError>> {
    for (destination, installed) in case.contents {
        run_case(
            case.root,
            CompareCase {
                writer: case.writer,
                wanted: case.wanted,
                snapshot: case.snapshot,
                original: case.original,
                destination,
                installed,
            },
        )?;
    }
    Ok(())
}

fn run(root: &Path) -> Result<(), Box<dyn StdError>> {
    let contents: [(u8, Option<&[u8]>); 4] =
        [(0, None), (1, Some(b"")), (2, Some(b"a")), (3, Some(b"b"))];
    for (writer, wanted) in [(2_u8, b"a".as_slice()), (3, b"b".as_slice())] {
        for (snapshot, original) in contents {
            run_snapshot(SnapshotCase {
                root,
                contents,
                writer,
                wanted,
                snapshot,
                original,
            })?;
        }
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn StdError>> {
    let root = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .ok_or("missing fixture root")?;
    run(&root)
}
