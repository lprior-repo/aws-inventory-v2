#![forbid(unsafe_code)]
use std::{
    fs, io,
    path::{Path, PathBuf},
};

const MAX_OBJECTS: usize = 16 * 1024;
const MAX_PATH_BYTES: usize = 4096;
const MAX_BASENAME_BYTES: usize = 255;

#[derive(Debug, PartialEq, Eq)]
pub struct Object {
    pub canonical: PathBuf,
    pub basename: String,
}

pub struct Rules {
    binary: PathBuf,
    library_root: PathBuf,
}

fn valid_basename(object: &Path) -> Option<String> {
    let raw = object.file_name()?.to_str()?;
    if raw.len() > MAX_BASENAME_BYTES {
        return None;
    }
    let cleaned = raw
        .split(|ch: char| ch.is_whitespace() || ch.is_ascii_control())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    (!cleaned.is_empty() && !cleaned.contains(['/', '\\'])).then_some(cleaned)
}

impl Rules {
    pub fn new(binary: &Path) -> io::Result<Self> {
        Self::with_library_root(binary, Path::new("/usr/lib"))
    }

    fn with_library_root(binary: &Path, library_root: &Path) -> io::Result<Self> {
        let binary = fs::canonicalize(binary)
            .map_err(|_| io::Error::other("invalid explicit profile binary"))?;
        if !binary.is_file() || valid_basename(&binary).is_none() {
            return Err(io::Error::other("invalid explicit profile binary"));
        }
        let library_root = fs::canonicalize(library_root)
            .map_err(|_| io::Error::other("missing standard library directory"))?;
        if !library_root.is_dir() {
            return Err(io::Error::other("missing standard library directory"));
        }
        Ok(Self {
            binary,
            library_root,
        })
    }

    pub fn classify<'a>(
        &self,
        recorded: impl IntoIterator<Item = Option<&'a str>>,
    ) -> io::Result<(Vec<Option<Object>>, usize)> {
        let mut slots = Vec::new();
        let mut rejected = 0_usize;
        for value in recorded {
            if slots.len() >= MAX_OBJECTS {
                return Err(io::Error::other("too many recorded library objects"));
            }
            let allowed = value.and_then(|v| self.object(v));
            if allowed.is_none() {
                rejected += 1;
            }
            slots.push(allowed);
        }
        Ok((slots, rejected))
    }

    fn object(&self, raw: &str) -> Option<Object> {
        if raw.is_empty() || raw.len() > MAX_PATH_BYTES || raw.as_bytes().contains(&0) {
            return None;
        }
        let path = Path::new(raw);
        let canonical = fs::canonicalize(path).ok()?;
        let allowed = canonical == self.binary
            || (path.is_absolute()
                && canonical.starts_with(&self.library_root)
                && canonical != self.library_root);
        if !allowed || !canonical.is_file() {
            return None;
        }
        let basename = valid_basename(&canonical)?;
        Some(Object {
            canonical,
            basename,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{DirBuilderExt, symlink};
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    struct Temp(PathBuf);
    impl Temp {
        fn new() -> io::Result<Self> {
            for _ in 0..32 {
                let d = std::env::temp_dir().join(format!(
                    "profile-allowlist-{}-{}",
                    std::process::id(),
                    NEXT.fetch_add(1, Ordering::Relaxed)
                ));
                match fs::DirBuilder::new().mode(0o700).create(&d) {
                    Ok(()) => return Ok(Self(d)),
                    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
                    Err(e) => return Err(e),
                }
            }
            Err(io::Error::other("unable to reserve fixture directory"))
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn exact_binary_and_directory_descendants_preserve_positions() -> io::Result<()> {
        let t = Temp::new()?;
        let root = t.0.join("lib");
        fs::create_dir(&root)?;
        let exact = t.0.join("inventory");
        fs::write(&exact, [])?;
        let shared = root.join("lib example.so");
        fs::write(&shared, [])?;
        let binary_alias = t.0.join("alias");
        symlink(&exact, &binary_alias)?;
        let other = t.0.join("lib-sibling");
        fs::create_dir(&other)?;
        let foreign = other.join("private.so");
        fs::write(&foreign, [])?;
        let escape = root.join("escape.so");
        symlink(&foreign, &escape)?;
        let inputs = [&exact, &shared, &binary_alias, &foreign, &escape, &root].map(|p| p.to_str());
        let rules = Rules::with_library_root(&exact, &root)?;
        let (rows, skipped) = rules.classify(inputs)?;
        assert_eq!(skipped, 3);
        let labels = rows
            .iter()
            .map(|r| r.as_ref().map(|o| o.basename.as_str()))
            .collect::<Vec<_>>();
        assert_eq!(
            labels,
            vec![
                Some("inventory"),
                Some("lib example.so"),
                Some("inventory"),
                None,
                None,
                None
            ]
        );
        Ok(())
    }

    #[test]
    fn errors_are_bounded_and_generic() -> io::Result<()> {
        let t = Temp::new()?;
        let root = t.0.join("lib");
        fs::create_dir(&root)?;
        let exact = t.0.join("inventory");
        fs::write(&exact, [])?;
        let rules = Rules::with_library_root(&exact, &root)?;
        let (rows, skipped) =
            rules.classify([None, Some(""), Some("hidden\0name"), Some("does-not-exist")])?;
        assert_eq!(rows, vec![None, None, None, None]);
        assert_eq!(skipped, 4);
        assert!(
            rules
                .classify(std::iter::repeat_n(None, MAX_OBJECTS + 1))
                .is_err()
        );
        assert!(
            matches!(Rules::with_library_root(&root,&root),Err(ref e) if e.to_string()=="invalid explicit profile binary")
        );
        Ok(())
    }
}
