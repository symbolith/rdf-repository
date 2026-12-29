use std::collections::HashMap;

use rdf_trilith_iri::IriBuf;
use rdf_trilith_links::{Key, KeyBuf};

use crate::store::repo::ParsedFile;

pub struct Keys(HashMap<KeyBuf, Vec<IriBuf>>);

impl Keys {
    pub fn find(files: &[ParsedFile]) -> Self {
        Keys(files.iter().fold(HashMap::new(), with_file_name_key))
    }

    pub fn resources(&self, key: &Key) -> &[IriBuf] {
        self.0.get(key).map_or(&[], Vec::as_slice)
    }
}

fn with_file_name_key(
    mut resources: HashMap<KeyBuf, Vec<IriBuf>>,
    file: &ParsedFile,
) -> HashMap<KeyBuf, Vec<IriBuf>> {
    if let Some(key) = file.file_name_key() {
        resources.entry(key).or_default().push(file.resource());
    }
    resources
}
