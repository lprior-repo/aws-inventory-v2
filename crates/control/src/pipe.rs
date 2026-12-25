//! Windows control transport: a named pipe whose DACL and owner are the
//! current user only. Both ends verify the peer's user, like the Unix
//! socket's `peer_cred` check.
use std::{
    ffi::{OsStr, OsString},
    io,
    time::Duration,
};
use tokio::{
    net::windows::named_pipe::{ClientOptions, NamedPipeClient, NamedPipeServer, ServerOptions},
    sync::Mutex,
};

use crate::{Error, Result};
use inventory_windows::{
    OwnerOnly, current_user_sid, owner_only_pipe_server, pipe_client_user_sid,
    pipe_server_user_sid,
};

const PREFIX: &str = r"\\.\pipe\";
const MAX_NAME_BYTES: usize = 256;
const ERROR_ACCESS_DENIED: i32 = 5;
const ERROR_PIPE_BUSY: i32 = 231;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const BUSY_RETRY: Duration = Duration::from_millis(20);

pub(crate) fn validate(name: &OsStr) -> Result<()> {
    let text = name
        .to_str()
        .ok_or(Error::Invalid("named pipe name must be UTF-8"))?;
    let leaf = text
        .strip_prefix(PREFIX)
        .ok_or(Error::Invalid(r"named pipe must start with \\.\pipe\"))?;
    if leaf.is_empty() || text.len() > MAX_NAME_BYTES || leaf.contains(['\\', '\0']) {
        return Err(Error::Invalid("named pipe name"));
    }
    Ok(())
}

fn create_instance(name: &OsStr, owner: &OwnerOnly, first: bool) -> Result<NamedPipeServer> {
    let mut options = ServerOptions::new();
    options.first_pipe_instance(first).reject_remote_clients(true);
    owner_only_pipe_server(&options, name, owner).map_err(|error| {
        if first && error.raw_os_error() == Some(ERROR_ACCESS_DENIED) {
            Error::Busy
        } else {
            Error::Io(error)
        }
    })
}

pub(crate) struct Listener {
    name: OsString,
    owner: OwnerOnly,
    sid: String,
    next: Mutex<NamedPipeServer>,
}

impl Listener {
    pub(crate) fn bind(name: &OsStr) -> Result<Self> {
        validate(name)?;
        let sid = current_user_sid()?;
        let owner = OwnerOnly::new(&sid)?;
        let first = create_instance(name, &owner, true)?;
        Ok(Self {
            name: name.to_owned(),
            owner,
            sid,
            next: Mutex::new(first),
        })
    }

    pub(crate) async fn accept(&self) -> Result<NamedPipeServer> {
        let mut slot = self.next.lock().await;
        slot.connect().await?;
        let next = create_instance(&self.name, &self.owner, false)?;
        let connected = std::mem::replace(&mut *slot, next);
        drop(slot);
        if pipe_client_user_sid(&connected)? != self.sid {
            return Err(Error::Unauthorized);
        }
        Ok(connected)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_names_outside_the_pipe_namespace() {
        assert!(validate(OsStr::new(r"\\.\pipe\inventory-control")).is_ok());
        assert!(validate(OsStr::new(r"C:\temp\control.sock")).is_err());
        assert!(validate(OsStr::new(r"\\.\pipe\")).is_err());
        assert!(validate(OsStr::new(r"\\.\pipe\nested\name")).is_err());
    }

    #[tokio::test]
    async fn same_user_client_is_accepted_and_connects() {
        let name = format!(r"\\.\pipe\inventory-control-test-{}", std::process::id());
        let listener = Listener::bind(OsStr::new(&name)).unwrap();
        let client = tokio::spawn({
            let name = name.clone();
            async move { connect(OsStr::new(&name)).await.map(|_| ()) }
        });
        let accepted = listener.accept().await;
        assert!(accepted.is_ok(), "accept failed: {:?}", accepted.err());
        client.await.unwrap().unwrap();
    }
}

pub(crate) async fn connect(name: &OsStr) -> Result<NamedPipeClient> {
    validate(name)?;
    let expected = current_user_sid()?;
    let opened: io::Result<NamedPipeClient> = match tokio::time::timeout(CONNECT_TIMEOUT, async {
        loop {
            match ClientOptions::new().open(name) {
                Err(error) if error.raw_os_error() == Some(ERROR_PIPE_BUSY) => {
                    tokio::time::sleep(BUSY_RETRY).await;
                }
                result => break result,
            }
        }
    })
    .await
    {
        Ok(result) => result,
        Err(_) => return Err(Error::Busy),
    };
    let client = opened?;
    if pipe_server_user_sid(&client)? != expected {
        return Err(Error::Unauthorized);
    }
    Ok(client)
}
