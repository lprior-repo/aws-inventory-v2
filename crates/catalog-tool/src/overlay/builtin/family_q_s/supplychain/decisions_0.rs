use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "GetBillOfMaterialsImportJob",
            "Required selectors instanceId, jobId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members job. Pinned purpose: Get status and details of a BillOfMaterialsImportJob.",
        ),
        (
            "GetDataIntegrationFlowExecution",
            "Required selectors instanceId, flowName, executionId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members flowExecution. Pinned purpose: Get the flow execution.",
        ),
        (
            "ListDataIntegrationFlowExecutions",
            "Required selectors instanceId, flowName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members flowExecutions, nextToken. Pinned purpose: List flow executions.",
        ),
        (
            "ListTagsForResource",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: List all the tags for an Amazon Web ServicesSupply Chain resource. You can list all the tags added to a resource. By listing the tags, developers can view the tag level information on a resource and perform actions such as, deleting a resource associated with a particular tag.",
        ),
    ],
    denied: &[(
        DenyReason::Mutating,
        &[
            "CreateBillOfMaterialsImportJob",
            "CreateDataIntegrationFlow",
            "CreateDataLakeDataset",
            "CreateDataLakeNamespace",
            "CreateInstance",
            "DeleteDataIntegrationFlow",
            "DeleteDataLakeDataset",
            "DeleteDataLakeNamespace",
            "DeleteInstance",
            "GetDataIntegrationEvent",
            "GetDataIntegrationFlow",
            "GetDataLakeDataset",
            "GetDataLakeNamespace",
            "GetInstance",
            "ListDataIntegrationEvents",
            "ListDataIntegrationFlows",
            "SendDataIntegrationEvent",
            "TagResource",
            "UntagResource",
            "UpdateDataIntegrationFlow",
            "UpdateDataLakeDataset",
            "UpdateDataLakeNamespace",
            "UpdateInstance",
        ],
    )],
};
