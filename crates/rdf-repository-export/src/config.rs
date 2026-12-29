use std::path::Path;

use rdf_trilith_iri::{Iri, IriAbsolute};

use crate::store::yaml::JsonLdContext;

pub struct Config<'a> {
    pub paths: &'a [&'a Path],
    pub base: Option<&'a IriAbsolute>,

    pub link_predicate: Option<&'a Iri>,
    pub body_predicate: &'a Iri,
    pub context: &'a JsonLdContext,
}
