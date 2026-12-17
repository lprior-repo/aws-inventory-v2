#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LambdaKind {
    Deprecation,
    Block,
}

#[cfg_attr(flux, flux::sig(fn(size: usize, limit: usize) -> bool[size > 0 && size <= limit]))]
#[cfg_attr(inventory_verus, verus_spec(ok => ensures ok == (size > 0 && size <= limit),))]
pub(crate) fn source_admitted(size: usize, limit: usize) -> bool {
    size > 0 && size <= limit
}

macro_rules! runtime_table {
    ($($id:literal),+ $(,)?) => {
        #[cfg_attr(inventory_verus, verus_spec(result => ensures
            result.is_some() == (false $(|| runtime@ == $id@)+),
            match result { Some(name) => name@ == runtime@, None => true },
        ))]
        pub(crate) fn configured_runtime(runtime: &str) -> Option<&'static str> {
            $(if runtime == $id { return Some($id); })+
            None
        }

        #[cfg_attr(inventory_verus, verus_spec(result => ensures
            match result {
                Ok((name, stored_kind, stored_date)) => name@ == runtime@
                    && (false $(|| runtime@ == $id@)+)
                    && kind == Some(stored_kind) && date == Ok(stored_date),
                Err(error) => if !(false $(|| runtime@ == $id@)+) {
                    error == unsupported_runtime
                } else if kind.is_none() {
                    error == unsupported_kind
                } else {
                    date == Err(error)
                },
            },
        ))]
        pub(crate) fn admit_milestone<D, E>(
            runtime: &str,
            kind: Option<LambdaKind>,
            date: Result<D, E>,
            unsupported_runtime: E,
            unsupported_kind: E,
        ) -> Result<(&'static str, LambdaKind, D), E> {
            let Some(name) = configured_runtime(runtime) else { return Err(unsupported_runtime); };
            let Some(kind) = kind else { return Err(unsupported_kind); };
            match date {
                Ok(value) => Ok((name, kind, value)),
                Err(error) => Err(error),
            }
        }
    };
}

runtime_table!(
    "nodejs",
    "nodejs4.3",
    "nodejs6.10",
    "nodejs8.10",
    "nodejs10.x",
    "nodejs12.x",
    "nodejs14.x",
    "nodejs16.x",
    "nodejs18.x",
    "nodejs20.x",
    "nodejs22.x",
    "nodejs24.x",
    "nodejs26.x",
    "nodejs4.3-edge",
    "java8",
    "java8.al2",
    "java8.al2023",
    "java11",
    "java11.al2023",
    "java17",
    "java17.al2023",
    "java21",
    "java25",
    "python2.7",
    "python3.6",
    "python3.7",
    "python3.8",
    "python3.9",
    "python3.10",
    "python3.11",
    "python3.12",
    "python3.13",
    "python3.14",
    "python3.15",
    "dotnetcore1.0",
    "dotnetcore2.0",
    "dotnetcore2.1",
    "dotnetcore3.1",
    "dotnet6",
    "dotnet8",
    "dotnet10",
    "go1.x",
    "ruby2.5",
    "ruby2.7",
    "ruby3.2",
    "ruby3.3",
    "ruby3.4",
    "ruby4.0",
    "provided",
    "provided.al2",
    "provided.al2023",
    "custom",
);
