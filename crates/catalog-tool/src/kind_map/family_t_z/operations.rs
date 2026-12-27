use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "wisdom" => {
        Wisdom::Assistant => [ListAssistants, GetAssistant],
        Wisdom::KnowledgeBase => [ListKnowledgeBases, GetKnowledgeBase],
        Wisdom::AssistantAssociation => [ListAssistantAssociations, GetAssistantAssociation],
    },
];
