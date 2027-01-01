#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Rejection<P> {
    InvalidIdentity,
    NoReference,
    InvalidPath(P),
    Missing(P),
    Ambiguous(P),
}

#[cfg_attr(flux, flux::sig(fn(matches: bool, duplicate: bool) -> bool[matches && !duplicate]))]
#[cfg_attr(inventory_verus, verus_spec(unique => ensures unique == (matches && !duplicate),))]
fn unique_match(matches: bool, duplicate: bool) -> bool {
    matches && !duplicate
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Ok) == (identity is Some && path is Some && safe && file is Some && !duplicate),
    (result is Ok) ==> result->Ok_0 == (identity->Some_0, path->Some_0, file->Some_0),
    (identity is None) ==> result == Err(Rejection::InvalidIdentity),
    (identity is Some && path is None) ==> result == Err(Rejection::NoReference),
    (identity is Some && path is Some && !safe) ==> result == Err(Rejection::InvalidPath(path->Some_0)),
    (identity is Some && path is Some && safe && file is None) ==> result == Err(Rejection::Missing(path->Some_0)),
    (identity is Some && path is Some && safe && file is Some && duplicate) ==> result == Err(Rejection::Ambiguous(path->Some_0)),
))]
pub(crate) fn resolve<A, P, F>(
    identity: Option<A>,
    path: Option<P>,
    safe: bool,
    file: Option<F>,
    duplicate: bool,
) -> Result<(A, P, F), Rejection<P>> {
    let Some(id) = identity else {
        return Err(Rejection::InvalidIdentity);
    };
    let Some(present_path) = path else {
        return Err(Rejection::NoReference);
    };
    if !safe {
        return Err(Rejection::InvalidPath(present_path));
    }
    let unique = unique_match(file.is_some(), duplicate);
    match file {
        Some(bytes) if unique => Ok((id, present_path, bytes)),
        Some(_) => Err(Rejection::Ambiguous(present_path)),
        None => Err(Rejection::Missing(present_path)),
    }
}

#[cfg(kani)]
mod verification {
    use super::{Rejection, resolve};

    #[kani::proof]
    fn symbolic_manifest_and_file_states_follow_error_precedence() {
        let id: Option<u8> = kani::any();
        let path: Option<u16> = kani::any();
        let safe: bool = kani::any();
        let file: Option<u32> = kani::any();
        let duplicate: bool = kani::any();
        let result = resolve(id, path, safe, file, duplicate);
        let expected = match (id, path, safe, file, duplicate) {
            (None, _, _, _, _) => Err(Rejection::InvalidIdentity),
            (_, None, _, _, _) => Err(Rejection::NoReference),
            (_, Some(p), false, _, _) => Err(Rejection::InvalidPath(p)),
            (_, Some(p), _, None, _) => Err(Rejection::Missing(p)),
            (_, Some(p), _, _, true) => Err(Rejection::Ambiguous(p)),
            (Some(a), Some(p), _, Some(f), _) => Ok((a, p, f)),
        };
        assert_eq!(result, expected);
        kani::cover!(matches!(result, Err(Rejection::InvalidIdentity)));
        kani::cover!(matches!(result, Err(Rejection::NoReference)));
        kani::cover!(matches!(result, Err(Rejection::InvalidPath(_))));
        kani::cover!(matches!(result, Err(Rejection::Missing(_))));
        kani::cover!(matches!(result, Err(Rejection::Ambiguous(_))));
        kani::cover!(result.is_ok());
    }
}
