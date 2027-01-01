use super::{Endpoint, Inner};
use crate::{AuthToken, Error};
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
#[cfg(unix)]
use std::path::Path;

#[cfg(unix)]
#[test]
fn unix_and_local_preserve_nonempty_paths_up_to_100_bytes() -> crate::Result<()> {
    for build in [Endpoint::unix, Endpoint::local] {
        for name in [
            "a".to_owned(),
            "/tmp/control.sock".to_owned(),
            "a".repeat(100),
            "é".repeat(50),
        ] {
            let path = Path::new(&name);
            let endpoint = build(path)?;
            assert!(endpoint.token().is_none());
            assert!(
                matches!(endpoint.0, Inner::Unix(saved) if saved.as_os_str() == path.as_os_str())
            );
        }
        for invalid in [
            String::new(),
            "a".repeat(101),
            format!("{}x", "é".repeat(50)),
        ] {
            assert!(matches!(
                build(Path::new(&invalid)),
                Err(Error::Invalid("Unix socket path"))
            ));
        }
    }
    Ok(())
}

#[test]
fn loopback_keeps_address_and_requires_a_token() -> crate::Result<()> {
    let token = AuthToken::parse(&"ab".repeat(32))?;
    for address in [
        SocketAddr::from((Ipv4Addr::LOCALHOST, 0)),
        SocketAddr::from((Ipv6Addr::LOCALHOST, 0)),
        SocketAddr::from(([127, 42, 0, 9], u16::MAX)),
    ] {
        let endpoint = Endpoint::loopback(address, token.clone())?;
        assert!(endpoint.token().is_some());
        assert!(matches!(endpoint.0,Inner::Loopback{address: saved,..} if saved == address));
    }
    for ip in [
        Ipv4Addr::new(192, 168, 1, 1).into(),
        Ipv4Addr::new(10, 0, 0, 1).into(),
        Ipv4Addr::UNSPECIFIED.into(),
        Ipv6Addr::UNSPECIFIED.into(),
        Ipv4Addr::LOCALHOST.to_ipv6_mapped().into(),
    ] {
        assert!(matches!(
            Endpoint::loopback(SocketAddr::new(ip, 0), token.clone()),
            Err(Error::Invalid("control TCP address must be loopback"))
        ));
    }
    Ok(())
}
