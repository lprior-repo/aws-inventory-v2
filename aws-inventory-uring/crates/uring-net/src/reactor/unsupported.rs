use super::{Completion, ConnId, IoError, OpId, OwnedBuf, SocketAddr, UringReactor};

impl UringReactor {
    pub(crate) fn submit_connect(&mut self, _: SocketAddr) -> Result<(ConnId, OpId), IoError> {
        Err(IoError::UnsupportedPlatform)
    }

    pub(crate) fn submit_send(
        &mut self,
        _: ConnId,
        buf: OwnedBuf,
    ) -> Result<OpId, (OwnedBuf, IoError)> {
        Err((buf, IoError::UnsupportedPlatform))
    }

    pub(crate) fn submit_recv(
        &mut self,
        _: ConnId,
        buf: OwnedBuf,
    ) -> Result<OpId, (OwnedBuf, IoError)> {
        Err((buf, IoError::UnsupportedPlatform))
    }

    pub(crate) fn submit_close(&mut self, _: ConnId) -> Result<OpId, IoError> {
        Err(IoError::UnsupportedPlatform)
    }

    pub(crate) fn submit_cancel(&mut self, _: OpId) -> Result<OpId, IoError> {
        Err(IoError::UnsupportedPlatform)
    }

    pub(crate) fn run_once(&mut self, _: usize, _: &mut Vec<Completion>) -> Result<usize, IoError> {
        Err(IoError::UnsupportedPlatform)
    }
}

#[test]
fn unsupported_reactor_fails_before_scheduling_io() {
    assert!(matches!(
        UringReactor::with_defaults(),
        Err(IoError::UnsupportedPlatform)
    ));
}
