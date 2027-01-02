use std::fmt;
use std::io::{self, Write};

pub fn stdout(arguments: fmt::Arguments<'_>) -> io::Result<()> {
    io::stdout().lock().write_fmt(arguments)
}

pub fn stderr(arguments: fmt::Arguments<'_>) {
    if io::stderr().lock().write_fmt(arguments).is_err() {
        tracing::error!("diagnostic output failed");
    }
}
