use std::error::Error;
use std::fmt::Write;
use std::path::Path;
use std::{env, fs};

use rdf_repository_export::{Config, Graph, GraphLocations, JsonLdContext, RdfRepository};
use rdf_trilith_iri::{IriAbsoluteBuf, IriBuf};
use rdf_trilith_statement::to_oxrdf;
use serde_json::json;

const INPUT: &str = "\
@prefix prov: <http://www.w3.org/ns/prov#> .

<> a prov:Activity ;
    prov:wasAssociatedWith <alice> .

<alice> a prov:Agent .
";

const EXPECTED: &str = r#"<https://rdf-r.org/note.ttl> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <http://www.w3.org/ns/prov#Activity>
    note.ttl 46..103 "<> a prov:Activity ;\n    prov:wasAssociatedWith <alice> ."
<https://rdf-r.org/note.ttl> <http://www.w3.org/ns/prov#wasAssociatedWith> <https://rdf-r.org/alice>
    note.ttl 46..103 "<> a prov:Activity ;\n    prov:wasAssociatedWith <alice> ."
<https://rdf-r.org/alice> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <http://www.w3.org/ns/prov#Agent>
    note.ttl 105..127 "<alice> a prov:Agent ."
"#;

fn main() -> Result<(), Box<dyn Error>> {
    let directory = env::temp_dir().join("rdf-repository-example-statements");
    fs::create_dir_all(&directory)?;
    fs::write(directory.join("note.ttl"), INPUT)?;
    env::set_current_dir(&directory)?;
    let base = IriAbsoluteBuf::new("https://rdf-r.org/").unwrap();
    let link_predicate = IriBuf::new("http://purl.org/dc/terms/references").unwrap();
    let body_predicate = IriBuf::new("http://schema.org/text").unwrap();
    let context = JsonLdContext::new(json!({}))?;
    let repository = RdfRepository::construct(&Config {
        paths: &[Path::new("note.ttl")],
        base: Some(&base),
        link_predicate: Some(&link_predicate),
        body_predicate: &body_predicate,
        context: &context,
    })?;
    let mut output = String::new();
    for triple in repository.triples() {
        writeln!(output, "{}", to_oxrdf(triple))?;
        for location in repository.locations(triple) {
            let source = &INPUT[location.span.clone()];
            let path = location.path.display();
            writeln!(output, "    {path} {:?} {source:?}", location.span)?;
        }
    }
    print!("{output}");
    assert_eq!(output, EXPECTED);
    Ok(())
}
