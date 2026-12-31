#!/bin/sh
# LINT MAX: pedantic + nursery + perf + style + complexity + restriction
set -e
cargo clippy --locked --workspace --all-targets --all-features --no-deps -- \
  -D warnings -D clippy::all -D clippy::pedantic -D clippy::nursery \
  -D clippy::perf -D clippy::style -D clippy::complexity -D clippy::restriction \
  -D dead_code -D unused -D unreachable -D future_incompatibilities \
  -D rust_2018_idioms -D rust_2021_idioms
