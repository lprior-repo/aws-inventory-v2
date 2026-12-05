#[path = "postgres/admission.rs"]
mod admission;
#[path = "postgres/lifecycle.rs"]
mod lifecycle;
#[path = "postgres/recovery.rs"]
mod recovery;
#[path = "postgres/schema.rs"]
mod schema;
#[cfg(unix)]
#[path = "postgres/socket.rs"]
mod socket;
mod support;
