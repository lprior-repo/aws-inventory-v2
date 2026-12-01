use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "GetApplication",
            "Requires one of ApplicationId, ApplicationArn or AppRegistryArn although no field is Smithy-required. ListApplications is the complete application root.",
        ),
        (
            "GetComponent",
            "Required selectors ApplicationId, ComponentId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Component, Tags. Pinned purpose: Gets the component of an application registered with AWS Systems Manager for SAP.",
        ),
        (
            "GetConfigurationCheckOperation",
            "Required selectors OperationId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members ConfigurationCheckOperation. Pinned purpose: Gets the details of a configuration check operation by specifying the operation ID.",
        ),
        (
            "GetDatabase",
            "Requires one of DatabaseArn or ApplicationId+ComponentId+DatabaseId semantic alternatives. ListDatabases supplies summary inventory; no guessed empty request is executable.",
        ),
        (
            "GetOperation",
            "Required selectors OperationId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Operation. Pinned purpose: Gets the details of an operation by specifying the operation ID.",
        ),
        (
            "GetResourcePermission",
            "Required selectors ResourceArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Policy. Pinned purpose: Gets permissions associated with the target database.",
        ),
        (
            "ListConfigurationCheckOperations",
            "Required selectors ApplicationId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members ConfigurationCheckOperations, NextToken. Pinned purpose: Lists the configuration check operations performed by AWS Systems Manager for SAP.",
        ),
        (
            "ListOperationEvents",
            "Required selectors OperationId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members OperationEvents, NextToken. Pinned purpose: Returns a list of operations events. Available parameters include OperationID , as well as optional parameters MaxResults , NextToken , and Filters .",
        ),
        (
            "ListOperations",
            "Required selectors ApplicationId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Operations, NextToken. Pinned purpose: Lists the operations performed by AWS Systems Manager for SAP.",
        ),
        (
            "ListSubCheckResults",
            "Required selectors OperationId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members SubCheckResults, NextToken. Pinned purpose: Lists the sub-check results of a specified configuration check operation.",
        ),
        (
            "ListSubCheckRuleResults",
            "Required selectors SubCheckResultId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members RuleResults, NextToken. Pinned purpose: Lists the rules of a specified sub-check belonging to a configuration check operation.",
        ),
        (
            "ListTagsForResource",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Lists all tags on an SAP HANA application and/or database registered with AWS Systems Manager for SAP.",
        ),
    ],
    denied: &[
        (
            DenyReason::Mutating,
            &[
                "DeleteResourcePermission",
                "DeregisterApplication",
                "PutResourcePermission",
                "RegisterApplication",
                "StartApplication",
                "StartApplicationRefresh",
                "StartConfigurationChecks",
                "StopApplication",
                "TagResource",
                "UntagResource",
                "UpdateApplicationSettings",
            ],
        ),
        (
            DenyReason::ReferenceData,
            &["ListConfigurationCheckDefinitions"],
        ),
    ],
};
