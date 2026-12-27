use super::support::{Review, decisions};
decisions! {
    "GetRegistryCatalogData" => Review::summary("Retrieves catalog metadata for a public registry."),
    "PutRegistryCatalogData" => Review::summary("Create or update the catalog data for a public registry."),
}
