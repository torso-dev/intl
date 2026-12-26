//! The pack manifest ([`torso_format::provider::pack::PackManifestV1`]): the components and
//! languages a pack was built with.

use std::collections::BTreeSet;

use icu_provider::prelude::*;
use torso_format::provider::pack::{PackManifest, PackManifestV1};
use zerovec::VarZeroVec;

#[derive(Debug)]
pub struct ManifestProvider {
    pub components: Vec<String>,
    pub languages: BTreeSet<String>,
}

impl DataProvider<PackManifestV1> for ManifestProvider {
    fn load(&self, req: DataRequest<'_>) -> Result<DataResponse<PackManifestV1>, DataError> {
        if !req.id.locale.is_unknown() || !req.id.marker_attributes.is_empty() {
            return Err(DataErrorKind::InvalidRequest.with_req(PackManifestV1::INFO, req));
        }
        let components: Vec<&str> = self.components.iter().map(String::as_str).collect();
        let languages: Vec<&str> = self.languages.iter().map(String::as_str).collect();
        Ok(DataResponse {
            metadata: DataResponseMetadata::default(),
            payload: DataPayload::from_owned(PackManifest {
                components: VarZeroVec::from(components.as_slice()),
                languages: VarZeroVec::from(languages.as_slice()),
            }),
        })
    }
}

impl IterableDataProvider<PackManifestV1> for ManifestProvider {
    fn iter_ids(&self) -> Result<BTreeSet<DataIdentifierCow<'_>>, DataError> {
        Ok(BTreeSet::from([DataIdentifierCow::default()]))
    }
}

icu_provider::export::make_exportable_provider!(ManifestProvider, [PackManifestV1,]);
