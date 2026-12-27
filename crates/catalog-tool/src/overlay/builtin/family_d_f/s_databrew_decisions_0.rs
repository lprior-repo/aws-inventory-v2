use super::support::{Review, decisions};
decisions! {
    "ListRecipes" => Review::custom("Recipe includes Steps[].Action.Parameters and ConditionExpressions; recipe transformation bodies are customer content, not a metadata-only summary.", "Lists all of the DataBrew recipes that are defined."),
}
