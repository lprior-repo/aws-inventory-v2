mod m01;
pub use m01::{
    AzureKind, AzureLocation, AzureResourceId, AzureResourceKey, AzureSubscription,
    CloudIndexInsertError, CloudKeyError, CloudPart, CloudProvider, CloudResourceIndex,
    CloudResourceParts,
    CloudResourceKey, GcpKind, GcpLocation, GcpProjectNumber, GcpResourceId,
    GcpResourceKey, MAX_RESOURCE_ID_BYTES, CloudResourceRef, decide_provider, id_len_ok,
    key_from_parts,
};
