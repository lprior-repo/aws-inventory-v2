use std::{io, sync::Arc};
use tokio::{io::AsyncReadExt, net::TcpStream};
use tokio_rustls::{
    TlsAcceptor,
    rustls::{
        self,
        pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer},
    },
};
pub(super) type Socket = tokio_rustls::server::TlsStream<TcpStream>;

pub(super) fn acceptor(
    certificate: &rcgen::CertifiedKey<rcgen::KeyPair>,
) -> Result<TlsAcceptor, rustls::Error> {
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(
        certificate.signing_key.serialize_der(),
    ));
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_single_cert(vec![certificate.cert.der().clone()], key)?;
    Ok(TlsAcceptor::from(Arc::new(config)))
}

pub(super) async fn read_request(
    socket: &mut Socket,
    oversized_head: &'static str,
    content_length: impl FnOnce(&str) -> io::Result<usize>,
) -> io::Result<String> {
    let mut head = Vec::new();
    for _ in 0..32_768 {
        head.push(socket.read_u8().await?);
        if head.ends_with(b"\r\n\r\n") {
            break;
        }
    }
    if !head.ends_with(b"\r\n\r\n") {
        return Err(io::Error::other(oversized_head));
    }
    let length = content_length(std::str::from_utf8(&head).map_err(io::Error::other)?)?;
    let mut body = vec![0; length];
    socket.read_exact(&mut body).await?;
    head.extend(body);
    String::from_utf8(head).map_err(io::Error::other)
}
