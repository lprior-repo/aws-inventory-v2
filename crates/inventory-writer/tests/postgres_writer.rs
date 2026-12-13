#![forbid(unsafe_code)]

#[macro_use]
#[path = "support/checks.rs"]
mod checks;

#[path = "postgres_writer/mod.rs"]
mod cases;
#[allow(dead_code)]
mod support;
