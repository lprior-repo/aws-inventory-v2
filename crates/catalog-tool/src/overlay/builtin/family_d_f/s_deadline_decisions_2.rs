use super::support::{Review, decisions};
decisions! {
    "ListAvailableMeteredProducts" => Review::summary("A list of the available metered products."),
    "ListWorkers" => Review::exact("Unresolved whole-response safety: WorkerSummary.log includes LogConfiguration.options and parameters (unconstrained string maps) and error text. The pinned model does not guarantee these values exclude credentials. Selecting worker IDs cannot prevent receiving those fields; remain noncallable until the entire response is metadata-safe."),
}
