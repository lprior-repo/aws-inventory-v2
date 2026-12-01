use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation(
        "lookoutequipment",
        "ListLabelGroups",
        "AWS::ApiOnly::LookoutEquipmentLabelGroup",
    ),
    operation(
        "lookoutequipment",
        "ListRetrainingSchedulers",
        "AWS::ApiOnly::LookoutEquipmentRetrainingScheduler",
    ),
    operation("m2", "ListApplications", "AWS::M2::Application"),
    operation("m2", "ListEnvironments", "AWS::M2::Environment"),
    operation("m2", "GetEnvironment", "AWS::M2::Environment"),
    operation(
        "machine-learning",
        "DescribeMLModels",
        "AWS::ApiOnly::MachineLearningModel",
    ),
    operation(
        "machine-learning",
        "DescribeEvaluations",
        "AWS::ApiOnly::MachineLearningEvaluation",
    ),
    operation(
        "machine-learning",
        "DescribeBatchPredictions",
        "AWS::ApiOnly::MachineLearningBatchPrediction",
    ),
    operation("macie2", "ListAllowLists", "AWS::Macie::AllowList"),
    operation(
        "macie2",
        "ListClassificationJobs",
        "AWS::ApiOnly::MacieClassificationJob",
    ),
    operation(
        "macie2",
        "ListCustomDataIdentifiers",
        "AWS::Macie::CustomDataIdentifier",
    ),
    operation(
        "macie2",
        "ListFindingsFilters",
        "AWS::Macie::FindingsFilter",
    ),
    operation(
        "mailmanager",
        "ListAddonInstances",
        "AWS::SES::MailManagerAddonInstance",
    ),
    operation(
        "mailmanager",
        "ListAddonSubscriptions",
        "AWS::SES::MailManagerAddonSubscription",
    ),
    operation(
        "mailmanager",
        "ListAddressLists",
        "AWS::SES::MailManagerAddressList",
    ),
    operation(
        "mailmanager",
        "ListArchives",
        "AWS::SES::MailManagerArchive",
    ),
    operation(
        "mailmanager",
        "ListIngressPoints",
        "AWS::SES::MailManagerIngressPoint",
    ),
    operation("mailmanager", "ListRelays", "AWS::SES::MailManagerRelay"),
    operation(
        "mailmanager",
        "ListRuleSets",
        "AWS::SES::MailManagerRuleSet",
    ),
    operation(
        "mailmanager",
        "ListTrafficPolicies",
        "AWS::SES::MailManagerTrafficPolicy",
    ),
];
