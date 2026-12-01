use super::reviewed;
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "timestream-query",
        vec![],
        &[
            (
                DenyReason::Mutating,
                &[
                    "CancelQuery",
                    "CreateScheduledQuery",
                    "DeleteScheduledQuery",
                    "TagResource",
                    "UntagResource",
                    "UpdateAccountSettings",
                    "UpdateScheduledQuery",
                ],
            ),
            (DenyReason::ReferenceData, &["DescribeEndpoints"]),
            (DenyReason::Content, &["DescribeScheduledQuery", "Query"]),
        ],
        &[(
            "This service requires discovered cell endpoints; the current endpoint transport cannot execute required endpoint discovery.",
            &[
                "DescribeAccountSettings",
                "ExecuteScheduledQuery",
                "ListScheduledQueries",
                "ListTagsForResource",
                "PrepareQuery",
            ],
        )],
    )
}
