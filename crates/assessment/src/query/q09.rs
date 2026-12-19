mod decision;
#[cfg(inventory_verus)]
#[path = "../../../../proofaiq09.rs"]
mod proofaiq09;
mod stdio;

use std::fmt;

pub use decision::{
    MAX_HISTORY_BYTES, MAX_HISTORY_DEADLINE_MS, MAX_HISTORY_ROWS, MAX_NAMED_QUERY_BYTES,
    MAX_NAMED_QUERY_DEADLINE_MS, MAX_NAMED_QUERY_ROWS, MAX_PATH_BYTES, MAX_PATH_DEADLINE_MS,
    MAX_PATH_ROWS, MAX_SEARCH_BYTES, MAX_SEARCH_DEADLINE_MS, MAX_SEARCH_ROWS,
};
pub use stdio::{McpError, decode_request_frame, serve_stdio};

pub const MAX_REQUEST_FRAME_BYTES: usize = 1_048_576;
pub const MAX_RESPONSE_BYTES: usize = decision::MAX_RESPONSE_BYTES;

pub fn is_response_size_bounded(bytes: usize) -> bool {
    decision::response_size_is_bounded(bytes)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolMethod {
    Search,
    Path,
    History,
    NamedQuery,
}

impl ToolMethod {
    pub const ALL: [Self; 4] = [Self::Search, Self::Path, Self::History, Self::NamedQuery];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Search => "inventory_search",
            Self::Path => "inventory_path",
            Self::History => "inventory_history",
            Self::NamedQuery => "named_query",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        match value {
            "inventory_search" => Some(Self::Search),
            "inventory_path" => Some(Self::Path),
            "inventory_history" => Some(Self::History),
            "named_query" => Some(Self::NamedQuery),
            _ => None,
        }
    }
}

impl fmt::Display for ToolMethod {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToolBudget {
    pub max_rows: usize,
    pub max_bytes: usize,
    pub deadline_ms: u64,
}

impl ToolBudget {
    pub const fn search_default() -> Self {
        Self {
            max_rows: 100,
            max_bytes: 65_536,
            deadline_ms: 1_000,
        }
    }

    pub const fn path_default() -> Self {
        Self {
            max_rows: 64,
            max_bytes: 65_536,
            deadline_ms: 1_000,
        }
    }

    pub const fn history_default() -> Self {
        Self {
            max_rows: 100,
            max_bytes: 65_536,
            deadline_ms: 1_000,
        }
    }

    pub const fn named_query_default() -> Self {
        Self {
            max_rows: 1_000,
            max_bytes: 1_048_576,
            deadline_ms: 5_000,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToolRequest<'a> {
    pub method: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AuthorizedToolCall<'a> {
    request: &'a ToolRequest<'a>,
    method: ToolMethod,
    budget: decision::AuthorizedLimits,
}

impl AuthorizedToolCall<'_> {
    pub const fn method(&self) -> ToolMethod {
        self.method
    }

    pub const fn budget(&self) -> ToolBudget {
        ToolBudget {
            max_rows: self.budget.max_rows,
            max_bytes: self.budget.max_bytes,
            deadline_ms: self.budget.deadline_ms,
        }
    }

    pub const fn request(&self) -> &ToolRequest<'_> {
        self.request
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ToolReject {
    #[error("MCP method is not approved")]
    MethodNotAllowed,
    #[error("MCP result budget is outside the approved bounds")]
    InvalidBudget,
    #[error("MCP request frame exceeds its byte limit")]
    FrameTooLarge,
}

pub fn authorize_tool_call<'a>(
    request: &'a ToolRequest<'a>,
    methods: &'a [ToolMethod],
    budget: ToolBudget,
) -> Result<AuthorizedToolCall<'a>, ToolReject> {
    let method = ToolMethod::parse(request.method).ok_or(ToolReject::MethodNotAllowed)?;
    if !methods.contains(&method) {
        return Err(ToolReject::MethodNotAllowed);
    }
    let method_code = match method {
        ToolMethod::Search => decision::METHOD_SEARCH,
        ToolMethod::Path => decision::METHOD_PATH,
        ToolMethod::History => decision::METHOD_HISTORY,
        ToolMethod::NamedQuery => decision::METHOD_NAMED_QUERY,
    };
    let authorized = decision::authorize_limits(
        method_code,
        budget.max_rows,
        budget.max_bytes,
        budget.deadline_ms,
    )
    .ok_or(ToolReject::InvalidBudget)?;
    Ok(AuthorizedToolCall {
        request,
        method,
        budget: authorized,
    })
}

pub fn check_request_frame_length(bytes: usize) -> Result<(), ToolReject> {
    if decision::request_frame_is_bounded(bytes) {
        Ok(())
    } else {
        Err(ToolReject::FrameTooLarge)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn approved_tool_methods_respect_individual_limits() {
        for (method, budget) in [
            (ToolMethod::Search, ToolBudget::search_default()),
            (ToolMethod::Path, ToolBudget::path_default()),
            (ToolMethod::History, ToolBudget::history_default()),
            (ToolMethod::NamedQuery, ToolBudget::named_query_default()),
        ] {
            let request = ToolRequest {
                method: method.as_str(),
            };
            let authorized = authorize_tool_call(&request, &ToolMethod::ALL, budget);
            assert!(authorized.is_ok(), "{method}");
        }
    }

    #[test]
    fn unapproved_and_invalid_budget_requests_are_rejected() {
        let request = ToolRequest {
            method: "delete_resource",
        };
        assert_eq!(
            authorize_tool_call(&request, &ToolMethod::ALL, ToolBudget::search_default()),
            Err(ToolReject::MethodNotAllowed),
        );
        let request = ToolRequest {
            method: "inventory_search",
        };
        let over = ToolBudget {
            max_rows: MAX_SEARCH_ROWS + 1,
            ..ToolBudget::search_default()
        };
        assert_eq!(
            authorize_tool_call(&request, &ToolMethod::ALL, over),
            Err(ToolReject::InvalidBudget),
        );
    }

    #[test]
    fn every_method_accepts_exact_budget_maxima_and_rejects_each_overflow() {
        let cases = [
            (ToolMethod::Search, 1_000, 1_048_576, 5_000),
            (ToolMethod::Path, 256, 1_048_576, 5_000),
            (ToolMethod::History, 1_000, 1_048_576, 5_000),
            (ToolMethod::NamedQuery, 10_000, 8_388_608, 60_000),
        ];
        for (method, max_rows, max_bytes, deadline_ms) in cases {
            let request = ToolRequest {
                method: method.as_str(),
            };
            let exact = ToolBudget {
                max_rows,
                max_bytes,
                deadline_ms,
            };
            assert!(authorize_tool_call(&request, &ToolMethod::ALL, exact).is_ok());
            for over in [
                ToolBudget {
                    max_rows: max_rows.saturating_add(1),
                    ..exact
                },
                ToolBudget {
                    max_bytes: max_bytes.saturating_add(1),
                    ..exact
                },
                ToolBudget {
                    deadline_ms: deadline_ms.saturating_add(1),
                    ..exact
                },
            ] {
                assert_eq!(
                    authorize_tool_call(&request, &ToolMethod::ALL, over),
                    Err(ToolReject::InvalidBudget)
                );
            }
            let minimum = ToolBudget {
                max_rows: 1,
                max_bytes: 1_024,
                deadline_ms: 1,
            };
            assert!(authorize_tool_call(&request, &ToolMethod::ALL, minimum).is_ok());
        }
    }

    proptest! {
        #[test]
        fn budget_decision_matches_an_independent_method_table(
            method in prop_oneof![
                Just(ToolMethod::Search), Just(ToolMethod::Path),
                Just(ToolMethod::History), Just(ToolMethod::NamedQuery),
            ],
            row_case in 0usize..3,
            byte_case in 0usize..5,
            deadline_case in 0usize..4,
        ) {
            let (row_limit, byte_limit, deadline_limit): (usize, usize, u64) = match method {
                ToolMethod::Search => (1_000, 1_048_576, 5_000),
                ToolMethod::Path => (256, 1_048_576, 5_000),
                ToolMethod::History => (1_000, 1_048_576, 5_000),
                ToolMethod::NamedQuery => (10_000, 8_388_608, 60_000),
            };
            let rows = match row_case { 0 => 0, 1 => row_limit, _ => row_limit.saturating_add(1) };
            let bytes = match byte_case {
                0 => 0,
                1 => 1_023,
                2 => 1_024,
                3 => byte_limit,
                _ => byte_limit.saturating_add(1),
            };
            let deadline_ms = match deadline_case {
                0 => 0,
                1 => 1,
                2 => deadline_limit,
                _ => deadline_limit.saturating_add(1),
            };
            let expected = rows > 0 && rows <= row_limit
                && bytes >= 1_024 && bytes <= byte_limit
                && deadline_ms > 0 && deadline_ms <= deadline_limit;
            let request = ToolRequest { method: method.as_str() };
            let budget = ToolBudget { max_rows: rows, max_bytes: bytes, deadline_ms };
            let result = authorize_tool_call(&request, &ToolMethod::ALL, budget);
            prop_assert_eq!(result.is_ok(), expected);
            if let Ok(call) = result {
                prop_assert_eq!(call.budget(), budget);
            }
        }
    }

    #[test]
    fn request_frame_limit_is_exact() {
        assert_eq!(check_request_frame_length(1_048_576), Ok(()));
        assert_eq!(
            check_request_frame_length(1_048_577),
            Err(ToolReject::FrameTooLarge)
        );
        assert_eq!(
            check_request_frame_length(0),
            Err(ToolReject::FrameTooLarge)
        );
        assert!(is_response_size_bounded(MAX_RESPONSE_BYTES));
        assert!(!is_response_size_bounded(MAX_RESPONSE_BYTES + 1));
    }
}
