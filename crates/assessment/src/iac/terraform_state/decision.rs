#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
const STATE_VERSION: u64 = 4;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum VersionDisposition {
    Supported,
    Unsupported,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TfStateError {
    MalformedState,
    UnsupportedVersion(u64),
    InvalidIdentity,
}

impl std::fmt::Display for TfStateError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MalformedState => formatter.write_str("terraform state JSON is malformed"),
            Self::UnsupportedVersion(version) => {
                write!(
                    formatter,
                    "terraform state version {version} is unsupported"
                )
            }
            Self::InvalidIdentity => formatter.write_str("terraform state identity is malformed"),
        }
    }
}

impl std::error::Error for TfStateError {}

#[cfg_attr(inventory_verus, verus_verify)]
pub(super) struct StateHeader {
    serial: u64,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ModeDisposition {
    Managed,
    DataSource,
    Invalid,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TfMode {
    Managed,
    DataSource,
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(super) struct BaseAddressParts<'a> {
    pub(super) mode: TfMode,
    pub(super) fragments: [&'a str; 6],
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InstanceSelector<K> {
    None,
    Index(u64),
    Key(K),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum InstanceKey<K> {
    Index(u64),
    Key(K),
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(super) struct InstanceAddressParts<'a> {
    pub(super) base: &'a str,
    pub(super) opening: &'static str,
    pub(super) key: Option<InstanceKey<&'a str>>,
    pub(super) closing: &'static str,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceIdentity<S, D> {
    pub(super) address: S,
    pub(super) provider: S,
    pub(super) resource_type: S,
    pub(super) mode: TfMode,
    pub(super) instance_key: Option<InstanceKey<S>>,
    pub(super) id: Option<S>,
    pub(super) deposed: Option<D>,
}

impl<S, D> ResourceIdentity<S, D> {
    #[cfg_attr(inventory_verus, verus_spec(result => ensures *result == resource_fields(self).0,))]
    pub fn address(&self) -> &S {
        &self.address
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures *result == resource_fields(self).1,))]
    pub fn provider(&self) -> &S {
        &self.provider
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures *result == resource_fields(self).2,))]
    pub fn resource_type(&self) -> &S {
        &self.resource_type
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == resource_fields(self).3,))]
    pub fn mode(&self) -> TfMode {
        self.mode
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        borrowed_value(result) == resource_fields(self).4,
    ))]
    pub fn instance_key(&self) -> Option<&InstanceKey<S>> {
        self.instance_key.as_ref()
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        borrowed_value(result) == resource_fields(self).5,
    ))]
    pub fn id(&self) -> Option<&S> {
        self.id.as_ref()
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        borrowed_value(result) == resource_fields(self).6,
    ))]
    pub fn deposed(&self) -> Option<&D> {
        self.deposed.as_ref()
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MetadataDisposition {
    #[cfg_attr(flux, flux::variant(MetadataDisposition[0]))]
    Valid,
    #[cfg_attr(flux, flux::variant(MetadataDisposition[1]))]
    InvalidIdentity,
    #[cfg_attr(flux, flux::variant(MetadataDisposition[2]))]
    Malformed,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, PartialEq, Eq)]
pub(super) struct RetainedResources<S, D> {
    resources: Vec<ResourceIdentity<S, D>>,
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(super) struct PreparedState<L, S, D> {
    pub(super) header: StateHeader,
    pub(super) lineage: L,
    pub(super) resources: RetainedResources<S, D>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    header_serial(result.header) == header_serial(header)
        && result.lineage == lineage
        && retained_value(result.resources) == retained_value(resources),
))]
pub(super) fn prepare_decoded_state<L, S, D>(
    header: StateHeader,
    lineage: L,
    resources: RetainedResources<S, D>,
) -> PreparedState<L, S, D> {
    PreparedState {
        header,
        lineage,
        resources,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublishedState<L, S, D> {
    pub(super) version: u64,
    pub(super) serial: u64,
    pub(super) lineage: L,
    pub(super) resources: ResourceCollection<S, D>,
}

impl<L, S, D> PublishedState<L, S, D> {
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == state_fields(self).0,))]
    pub fn version(&self) -> u64 {
        self.version
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == state_fields(self).1,))]
    pub fn serial(&self) -> u64 {
        self.serial
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures *result == state_fields(self).2,))]
    pub fn lineage(&self) -> &L {
        &self.lineage
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result@ == state_fields(self).3,))]
    pub fn resources(&self) -> &[ResourceIdentity<S, D>] {
        self.resources.0.as_slice()
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ResourceCollection<S, D>(Vec<ResourceIdentity<S, D>>);

impl<S, D> AsRef<[ResourceIdentity<S, D>]> for ResourceCollection<S, D> {
    fn as_ref(&self) -> &[ResourceIdentity<S, D>] {
        &self.0
    }
}

impl<S, D> std::ops::Deref for ResourceCollection<S, D> {
    type Target = [ResourceIdentity<S, D>];

    fn deref(&self) -> &Self::Target {
        self.as_ref()
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lookup<A> {
    Absent,
    Managed(A),
    DataSource(A),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result == VersionDisposition::Supported) == (version == 4),
    (result == VersionDisposition::Unsupported) == (version != 4),
))]
pub(crate) fn version_disposition(version: u64) -> VersionDisposition {
    if version == STATE_VERSION {
        VersionDisposition::Supported
    } else {
        VersionDisposition::Unsupported
    }
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn borrowed_value<T>(value: Option<&T>) -> Option<T> {
        match value {
            Some(inner) => Some(*inner),
            None => None,
        }
    }

    pub closed spec fn resource_fields<S, D>(
        resource: &ResourceIdentity<S, D>,
    ) -> (S, S, S, TfMode, Option<InstanceKey<S>>, Option<S>, Option<D>) {
        (resource.address, resource.provider, resource.resource_type, resource.mode,
            resource.instance_key, resource.id, resource.deposed)
    }

    pub closed spec fn state_fields<L, S, D>(
        state: &PublishedState<L, S, D>,
    ) -> (u64, u64, L, Seq<ResourceIdentity<S, D>>) {
        (state.version, state.serial, state.lineage, state.resources.0@)
    }

    pub(super) closed spec fn header_serial(header: StateHeader) -> u64 {
        header.serial
    }

    pub(super) closed spec fn retained_value<S, D>(
        retained: RetainedResources<S, D>,
    ) -> Seq<ResourceIdentity<S, D>> {
        retained.resources@
    }

    pub(super) closed spec fn published_resources<S, D>(
        resources: ResourceCollection<S, D>,
    ) -> Seq<ResourceIdentity<S, D>> {
        resources.0@
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match decoded {
        Ok(value) => result == Ok(value),
        Err(_) => result == Err(TfStateError::MalformedState),
    },
))]
pub(super) fn require_decoded<T, E>(decoded: Result<T, E>) -> Result<T, TfStateError> {
    match decoded {
        Ok(value) => Ok(value),
        Err(_) => Err(TfStateError::MalformedState),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Ok) == (version == Some(4u64) && serial is Some && lineage is Some),
    (version is None || (version == Some(4u64) && (serial is None || lineage is None)))
        ==> result == Err(TfStateError::MalformedState),
    (version is Some && version->Some_0 != 4)
        ==> result == Err(TfStateError::UnsupportedVersion(version->Some_0)),
    (result is Ok) ==> {
        let (header, value) = result->Ok_0;
        header_serial(header) == serial->Some_0 && value == lineage->Some_0
    },
))]
pub(super) fn capture_header<L>(
    version: Option<u64>,
    serial: Option<u64>,
    lineage: Option<L>,
) -> Result<(StateHeader, L), TfStateError> {
    let Some(present_version) = version else {
        return Err(TfStateError::MalformedState);
    };
    if let VersionDisposition::Unsupported = version_disposition(present_version) {
        return Err(TfStateError::UnsupportedVersion(present_version));
    }
    match (serial, lineage) {
        (Some(present_serial), Some(present_lineage)) => Ok((
            StateHeader {
                serial: present_serial,
            },
            present_lineage,
        )),
        _ => Err(TfStateError::MalformedState),
    }
}

#[cfg_attr(flux, flux::sig(fn(code: u8) -> bool[code == 1]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(mode_is_managed => ensures
    mode_is_managed == (code == 1),
))]
pub(crate) fn mode_is_managed(code: u8) -> bool {
    code == 1
}

#[cfg_attr(flux, flux::sig(fn(code: u8) -> bool[code == 2]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(mode_is_data => ensures
    mode_is_data == (code == 2),
))]
pub(crate) fn mode_is_data(code: u8) -> bool {
    code == 2
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result == ModeDisposition::Managed) == (code == 1),
    (result == ModeDisposition::DataSource) == (code == 2),
    (result == ModeDisposition::Invalid) == (code != 1 && code != 2),
))]
pub(crate) fn mode_disposition(code: u8) -> ModeDisposition {
    if mode_is_managed(code) {
        ModeDisposition::Managed
    } else if mode_is_data(code) {
        ModeDisposition::DataSource
    } else {
        ModeDisposition::Invalid
    }
}

#[cfg(inventory_verus)]
verus! {
    pub(super) open spec fn canonical_base_text(
        mode_code: u8,
        canonical_module: Option<&str>,
        resource_type: &str,
        name: &str,
    ) -> Seq<char> {
        let module = match canonical_module { Some(module) => module, None => "" };
        let separator = if canonical_module is Some { "." } else { "" };
        let prefix = if mode_code == 2 { "data." } else { "" };
        let dot = ".";
        module@ + separator@ + prefix@ + resource_type@ + dot@ + name@
    }
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Some) == (mode_code == 1 || mode_code == 2),
    (result is Some) ==> {
        let parts = result->Some_0;
        parts.mode == (if mode_code == 2 { TfMode::DataSource } else { TfMode::Managed })
            && parts.fragments[0] == (match canonical_module { Some(module) => module, None => "" })
            && parts.fragments[1] == (if canonical_module is Some { "." } else { "" })
            && parts.fragments[2] == (if mode_code == 2 { "data." } else { "" })
            && parts.fragments[3] == resource_type
            && parts.fragments[4] == "."
            && parts.fragments[5] == name
            && (parts.fragments[0]@ + parts.fragments[1]@ + parts.fragments[2]@
                + parts.fragments[3]@ + parts.fragments[4]@ + parts.fragments[5]@)
                == canonical_base_text(mode_code, canonical_module, resource_type, name)
    },
))]
pub(super) fn base_address_parts<'a>(
    mode_code: u8,
    canonical_module: Option<&'a str>,
    resource_type: &'a str,
    name: &'a str,
) -> Option<BaseAddressParts<'a>> {
    let (mode, prefix) = match mode_disposition(mode_code) {
        ModeDisposition::Managed => (TfMode::Managed, ""),
        ModeDisposition::DataSource => (TfMode::DataSource, "data."),
        ModeDisposition::Invalid => return None,
    };
    let (module, separator) = match canonical_module {
        Some(module) => (module, "."),
        None => ("", ""),
    };
    Some(BaseAddressParts {
        mode,
        fragments: [module, separator, prefix, resource_type, ".", name],
    })
}

#[cfg_attr(inventory_verus, verus_spec(parts => ensures
    parts.base == base,
    match selector {
        InstanceSelector::None => parts.opening == "" && parts.key == None && parts.closing == "",
        InstanceSelector::Index(index) => parts.opening == "["
            && parts.key == Some(InstanceKey::Index(index)) && parts.closing == "]",
        InstanceSelector::Key(key) => parts.opening == "[\""
            && parts.key == Some(InstanceKey::Key(key)) && parts.closing == "\"]",
    },
))]
pub(super) fn instance_address_parts<'a>(
    base: &'a str,
    selector: InstanceSelector<&'a str>,
) -> InstanceAddressParts<'a> {
    let (opening, key, closing) = match selector {
        InstanceSelector::None => ("", None, ""),
        InstanceSelector::Index(index) => ("[", Some(InstanceKey::Index(index)), "]"),
        InstanceSelector::Key(key) => ("[\"", Some(InstanceKey::Key(key)), "\"]"),
    };
    InstanceAddressParts {
        base,
        opening,
        key,
        closing,
    }
}

#[cfg_attr(inventory_verus, verus_spec(step => ensures
    step.0 as int == index as int / 10,
    step.1 as int == 48 + index as int % 10,
))]
pub(super) fn decimal_step(index: u64) -> (u64, u8) {
    let digit = match index % 10 {
        0 => b'0',
        1 => b'1',
        2 => b'2',
        3 => b'3',
        4 => b'4',
        5 => b'5',
        6 => b'6',
        7 => b'7',
        8 => b'8',
        _ => b'9',
    };
    (index / 10, digit)
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.address == address,
    result.provider == provider,
    result.resource_type == resource_type,
    result.mode == mode,
    result.id == id,
    result.deposed == deposed,
    result.instance_key == instance_key,
))]
pub(super) fn assemble_identity<S, D>(
    address: S,
    provider: S,
    resource_type: S,
    mode: TfMode,
    instance_key: Option<InstanceKey<S>>,
    id: Option<S>,
    deposed: Option<D>,
) -> ResourceIdentity<S, D> {
    ResourceIdentity {
        address,
        provider,
        resource_type,
        mode,
        instance_key,
        id,
        deposed,
    }
}

#[cfg_attr(flux, flux::sig(fn(nonempty: bool, bounded: bool, clean: bool) -> bool[nonempty && bounded && clean]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(identity_fields_valid => ensures
    identity_fields_valid == (nonempty && bounded && clean),
))]
pub(crate) fn identity_fields_valid(nonempty: bool, bounded: bool, clean: bool) -> bool {
    nonempty && bounded && clean
}

#[cfg_attr(flux, flux::sig(fn(present: bool, numeric: bool, unsigned: bool) -> bool[!present || (numeric && unsigned)]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(schema_version_valid => ensures
    schema_version_valid == (!present || (numeric && unsigned)),
))]
pub(crate) fn schema_version_valid(present: bool, numeric: bool, unsigned: bool) -> bool {
    !present || (numeric && unsigned)
}

#[cfg_attr(flux, flux::sig(fn(present: bool, string: bool, recognized: bool) -> bool[!present || (string && recognized)]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(status_valid => ensures
    status_valid == (!present || (string && recognized)),
))]
pub(crate) fn status_valid(present: bool, string: bool, recognized: bool) -> bool {
    !present || (string && recognized)
}

#[cfg_attr(flux, flux::sig(
    fn(valid: bool, expected_kind: bool) ->
        MetadataDisposition[if valid { 0 } else { if expected_kind { 1 } else { 2 } }]
))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Valid) == valid,
    (result is InvalidIdentity) == (!valid && expected_kind),
    (result is Malformed) == (!valid && !expected_kind),
))]
fn classify_metadata(valid: bool, expected_kind: bool) -> MetadataDisposition {
    if valid {
        MetadataDisposition::Valid
    } else if expected_kind {
        MetadataDisposition::InvalidIdentity
    } else {
        MetadataDisposition::Malformed
    }
}

#[cfg_attr(flux, flux::sig(
    fn(present: bool, numeric: bool, unsigned: bool) ->
        MetadataDisposition[if !present || (numeric && unsigned) { 0 } else { if numeric { 1 } else { 2 } }]
))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Valid) == (!present || (numeric && unsigned)),
    (result is InvalidIdentity) == (present && numeric && !unsigned),
    (result is Malformed) == (present && !numeric),
))]
pub(crate) fn schema_version_disposition(
    present: bool,
    numeric: bool,
    unsigned: bool,
) -> MetadataDisposition {
    classify_metadata(schema_version_valid(present, numeric, unsigned), numeric)
}

#[cfg_attr(flux, flux::sig(
    fn(present: bool, string: bool, recognized: bool) ->
        MetadataDisposition[if !present || (string && recognized) { 0 } else { if string { 1 } else { 2 } }]
))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Valid) == (!present || (string && recognized)),
    (result is InvalidIdentity) == (present && string && !recognized),
    (result is Malformed) == (present && !string),
))]
pub(crate) fn status_disposition(
    present: bool,
    string: bool,
    recognized: bool,
) -> MetadataDisposition {
    classify_metadata(status_valid(present, string, recognized), string)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Ok) == (disposition is Valid),
    (disposition is InvalidIdentity) ==> result == Err(TfStateError::InvalidIdentity),
    (disposition is Malformed) ==> result == Err(TfStateError::MalformedState),
))]
pub(super) fn metadata_result(disposition: MetadataDisposition) -> Result<(), TfStateError> {
    match disposition {
        MetadataDisposition::Valid => Ok(()),
        MetadataDisposition::InvalidIdentity => Err(TfStateError::InvalidIdentity),
        MetadataDisposition::Malformed => Err(TfStateError::MalformedState),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Ok) == (expected_count as int == resources@.len() && unique),
    (result is Ok) ==> retained_value(result->Ok_0) == resources@,
    (result is Err) ==> result == Err(TfStateError::InvalidIdentity),
))]
pub(super) fn retain_resources<S, D>(
    expected_count: usize,
    unique: bool,
    resources: Vec<ResourceIdentity<S, D>>,
) -> Result<RetainedResources<S, D>, TfStateError> {
    if expected_count == resources.len() && unique {
        Ok(RetainedResources { resources })
    } else {
        Err(TfStateError::InvalidIdentity)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Ok) == (prepared is Ok),
    match prepared {
        Ok(state) => {
            let published = result->Ok_0;
            published.version == 4
                && published.serial == header_serial(state.header)
                && published.lineage == state.lineage
                && published_resources(published.resources) == retained_value(state.resources)
        },
        Err(error) => result == Err(error),
    },
))]
pub(super) fn publish_decoded_state<L, S, D>(
    prepared: Result<PreparedState<L, S, D>, TfStateError>,
) -> Result<PublishedState<L, S, D>, TfStateError> {
    match prepared {
        Ok(state) => Ok(PublishedState {
            version: STATE_VERSION,
            serial: state.header.serial,
            lineage: state.lineage,
            resources: ResourceCollection(state.resources.resources),
        }),
        Err(error) => Err(error),
    }
}

#[cfg(kani)]
pub(super) fn publish_state<L, S, D>(
    prepared: Result<PreparedState<L, S, D>, TfStateError>,
) -> Result<PublishedState<L, S, D>, TfStateError> {
    publish_decoded_state(prepared)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (found is None) ==> result == Lookup::Absent,
    (found is Some && managed) ==> result == Lookup::Managed(found->Some_0),
    (found is Some && !managed) ==> result == Lookup::DataSource(found->Some_0),
))]
pub(crate) fn lookup_state<A>(found: Option<A>, managed: bool) -> Lookup<A> {
    match found {
        None => Lookup::Absent,
        Some(resource) if managed => Lookup::Managed(resource),
        Some(resource) => Lookup::DataSource(resource),
    }
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (current as int + additional as int <= limit as int),
    result.is_some() ==> result.unwrap() as int == current as int + additional as int,
))]
pub(crate) fn admit_identity_bytes(
    current: usize,
    additional: usize,
    limit: usize,
) -> Option<usize> {
    match current.checked_add(additional) {
        Some(total) if total <= limit => Some(total),
        _ => None,
    }
}
