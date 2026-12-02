use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "lookoutequipment" => {
        "ListLabelGroups" => "AWS::ApiOnly::LookoutEquipmentLabelGroup",
        "ListRetrainingSchedulers" => "AWS::ApiOnly::LookoutEquipmentRetrainingScheduler",
    },
    "m2" => {
        "ListApplications" => "AWS::M2::Application",
        "ListEnvironments" => "AWS::M2::Environment",
        "GetEnvironment" => "AWS::M2::Environment",
    },
    "machine-learning" => {
        "DescribeMLModels" => "AWS::ApiOnly::MachineLearningModel",
        "DescribeEvaluations" => "AWS::ApiOnly::MachineLearningEvaluation",
        "DescribeBatchPredictions" => "AWS::ApiOnly::MachineLearningBatchPrediction",
    },
    "macie2" => {
        "ListAllowLists" => "AWS::Macie::AllowList",
        "ListClassificationJobs" => "AWS::ApiOnly::MacieClassificationJob",
        "ListCustomDataIdentifiers" => "AWS::Macie::CustomDataIdentifier",
        "ListFindingsFilters" => "AWS::Macie::FindingsFilter",
    },
    "mailmanager" => {
        "ListAddonInstances" => "AWS::SES::MailManagerAddonInstance",
        "ListAddonSubscriptions" => "AWS::SES::MailManagerAddonSubscription",
        "ListAddressLists" => "AWS::SES::MailManagerAddressList",
        "ListArchives" => "AWS::SES::MailManagerArchive",
        "ListIngressPoints" => "AWS::SES::MailManagerIngressPoint",
        "ListRelays" => "AWS::SES::MailManagerRelay",
        "ListRuleSets" => "AWS::SES::MailManagerRuleSet",
        "ListTrafficPolicies" => "AWS::SES::MailManagerTrafficPolicy",
    },
];
