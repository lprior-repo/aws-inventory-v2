use super::support::{Review, decisions};
decisions! {
    "DescribeDefaultParameters" => Review::summary("Returns the default system parameter information for the DAX caching software."),
    "DescribeEvents" => Review::summary("Returns events related to DAX clusters and parameter groups."),
    "DescribeParameters" => Review::custom("Parameters lacks ParameterGroupName; parameter names repeat across groups. Requires parent-input identity, not name-only identity.", "Returns the detailed parameter list for a particular parameter group."),
}
