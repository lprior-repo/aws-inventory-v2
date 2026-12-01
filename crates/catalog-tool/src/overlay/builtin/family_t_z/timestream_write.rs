use super::reviewed;
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "timestream-write",
        vec![],
        &[
            (
                DenyReason::Mutating,
                &[
                    "CreateBatchLoadTask",
                    "CreateDatabase",
                    "CreateTable",
                    "DeleteDatabase",
                    "DeleteTable",
                    "ResumeBatchLoadTask",
                    "TagResource",
                    "UntagResource",
                    "UpdateDatabase",
                    "UpdateTable",
                    "WriteRecords",
                ],
            ),
            (DenyReason::ReferenceData, &["DescribeEndpoints"]),
        ],
        &[(
            "This service requires discovered cell endpoints; the current endpoint transport cannot execute required endpoint discovery.",
            &[
                "DescribeBatchLoadTask",
                "DescribeDatabase",
                "DescribeTable",
                "ListBatchLoadTasks",
                "ListDatabases",
                "ListTables",
                "ListTagsForResource",
            ],
        )],
    )
}
