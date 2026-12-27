use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetDomain",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("domainId", "ListDomains", "domainId")?,
                tags: Some(path("tags")?),
                queryable: vec![path("domainArn")?],
                ..super::regional_arn("$", "domainArn", None)?
            },
        ),
        arn_listing("ListDomains", "domains", "domainArn", "nextToken")?,
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListLayouts",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("domainId", "ListDomains", "domainId")?,
                queryable: vec![path("layoutArn")?],
                ..super::regional_arn("layouts", "layoutArn", Some(("nextToken", "nextToken")))?
            },
        ),
        (
            "ListTemplates",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("domainId", "ListDomains", "domainId")?,
                queryable: vec![path("templateArn")?],
                ..super::regional_arn("templates", "templateArn", Some(("nextToken", "nextToken")))?
            },
        ),
    ])
}

pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "BatchCreateRelatedItem",
    "BatchGetField",
    "BatchPutFieldOptions",
    "CreateDomain",
    "CreateField",
    "CreateLayout",
    "CreateTemplate",
    "DeleteCase",
    "DeleteDomain",
    "DeleteRelatedItem",
    "GetCase",
    "GetCaseAuditEvents",
    "GetCaseEventConfiguration",
    "GetLayout",
    "GetTemplate",
    "ListCasesForContact",
    "ListFieldOptions",
    "ListFields",
    "ListTagsForResource",
    "SearchAllRelatedItems",
    "SearchCases",
    "SearchRelatedItems",
    "StartMergeCases",
    "TagResource",
    "UntagResource",
    "UpdateField",
    "UpdateLayout",
    "UpdateRelatedItem",
];

reviewed_deferrals! {
    "BatchGetCaseRule" => Requires(&["domainId", "caseRules"], "Gets a batch of case rules. In the Connect Customer admin website, case rules are known as case field conditions . For more information about case field conditions, see Add case field conditions to a case template ."),
    "BatchUpdateCase" => Requires(&["domainId", "cases", "fields"], "Updates fields on multiple cases in a single request. All cases must belong to the same domain. Set the title, status, and customer ID through the top-level title , status , and customerId parameters, and set other fields through…"),
    "CreateCase" => Requires(&["domainId", "templateId", "fields"], "If you provide a value for PerformedBy.UserArn , you must also have the connect:DescribeUser permission on the user ARN that you provide. Creates a case in the specified Cases domain. Case system and custom fields are taken as an…"),
    "CreateCaseRule" => Requires(&["domainId", "name", "rule"], "Creates a new case rule. In the Connect Customer admin website, case rules are known as case field conditions . For more information about case field conditions, see Add case field conditions to a case template ."),
    "CreateRelatedItem" => Requires(&["domainId", "caseId", "type", "content"], "Creates a related item (comments, tasks, and contacts) and associates it with a case. There's a quota for the number of fields allowed in a Custom type related item. See Connect Customer Cases quotas . Use cases Following are…"),
    "DeleteCaseRule" => Requires(&["domainId", "caseRuleId"], "Deletes a case rule. In the Connect Customer admin website, case rules are known as case field conditions . For more information about case field conditions, see Add case field conditions to a case template ."),
    "DeleteField" => Requires(&["domainId", "fieldId"], "Deletes a field from a Cases template. After a field is deleted: You can still retrieve the field by calling BatchGetField . You cannot update a deleted field by calling UpdateField ; it throws a ValidationException . Deleted…"),
    "DeleteLayout" => Requires(&["domainId", "layoutId"], "Deletes a layout from a Cases template. You can delete up to 100 layouts per domain. After a layout is deleted: You can still retrieve the layout by calling GetLayout . You cannot update a deleted layout by calling UpdateLayout ;…"),
    "DeleteTemplate" => Requires(&["domainId", "templateId"], "Deletes a Cases template. You can delete up to 100 templates per domain. After a Cases template is deleted: You can still retrieve the template by calling GetTemplate . You cannot update the template. You cannot create a case by…"),
    "GetMergeCasesStatus" => Requires(&["domainId", "caseId"], "Returns the merge status of a case. Use this operation to track a merge that you started with StartMergeCases , or to check whether a case is part of a merge before you modify it. The operation returns the following, depending on…"),
    "ListCaseRules" => Requires(&["domainId"], "Lists all case rules in a Cases domain. In the Connect Customer admin website, case rules are known as case field conditions . For more information about case field conditions, see Add case field conditions to a case template ."),
    "PutCaseEventConfiguration" => Requires(&["domainId", "eventBridge"], "Adds case event publishing configuration. For a complete list of fields you can add to the event message, see Create case fields in the Connect Customer Administrator Guide ."),
    "UpdateCase" => Requires(&["domainId", "caseId", "fields"], "If you provide a value for PerformedBy.UserArn , you must also have the connect:DescribeUser permission on the user ARN that you provide. Updates the values of fields on a case. Fields to be updated are received as an array of…"),
    "UpdateCaseRule" => Requires(&["domainId", "caseRuleId"], "Updates a case rule. In the Connect Customer admin website, case rules are known as case field conditions . For more information about case field conditions, see Add case field conditions to a case template ."),
    "UpdateTemplate" => Requires(&["domainId", "templateId"], "Updates the attributes of an existing template. The template attributes that can be modified include name , description , layoutConfiguration , requiredFields , and status . At least one of these attributes must not be null. If a…"),
}
