use std::fs::File;
use std::io;
use std::path::Path;

#[cfg(windows)]
pub(crate) fn open_leaf(path: &Path) -> io::Result<File> {
    inventory_windows::open_entry(path)
}

#[cfg(not(windows))]
pub(crate) fn open_leaf(path: &Path) -> io::Result<File> {
    let mut options = File::options();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_NOCTTY);
    }
    options.open(path)
}
