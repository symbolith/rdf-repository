use std::error::Error;
use std::path::Path;
use std::{env, fs};

use oxrdfio::{RdfFormat, RdfSerializer};
use rdf_repository_export::{Config, Graph, JsonLdContext, RdfRepository};
use rdf_trilith_iri::{IriAbsoluteBuf, IriBuf};
use rdf_trilith_statement::to_oxrdf;
use serde_json::json;

const PLAN: &str = r#"---
aliases:
  - AP1
startedAtTime: 2025-02-01
wasAssociatedWith:
  - "[InfAI](agent.md)"
---

Task with [AP2](ap2.md).
"#;

const MINIMAL: &str = "References [another note](ap2.md).\n";

const GRAPH: &str = "<> <http://purl.org/dc/terms/references> <plan.md> .\n";

const EXPECTED: &str = r#"<https://rdf-r.org/graph.ttl> <http://purl.org/dc/terms/references> <https://rdf-r.org/plan.md> .
<https://rdf-r.org/minimal.md> <http://purl.org/dc/terms/references> <https://rdf-r.org/ap2.md> ;
	<http://schema.org/text> "References [another note](ap2.md).\n" .
<https://rdf-r.org/plan.md> <http://www.w3.org/2000/01/rdf-schema#label> "AP1" ;
	<http://www.w3.org/ns/prov#startedAtTime> "2025-02-01"^^<http://www.w3.org/2001/XMLSchema#date> ;
	<http://www.w3.org/ns/prov#wasAssociatedWith> <https://rdf-r.org/agent.md> ;
	<http://purl.org/dc/terms/references> <https://rdf-r.org/ap2.md> ;
	<http://schema.org/text> "\n\nTask with [AP2](ap2.md).\n" .
"#;

fn main() -> Result<(), Box<dyn Error>> {
    let root = env::temp_dir().join("rdf-repository-example-repo");
    fs::create_dir_all(&root)?;
    fs::write(root.join("plan.md"), PLAN)?;
    fs::write(root.join("minimal.md"), MINIMAL)?;
    fs::write(root.join("graph.ttl"), GRAPH)?;
    env::set_current_dir(&root)?;
    let base = IriAbsoluteBuf::new("https://rdf-r.org/").unwrap();
    let link_predicate = IriBuf::new("http://purl.org/dc/terms/references").unwrap();
    let body_predicate = IriBuf::new("http://schema.org/text").unwrap();
    let context = JsonLdContext::new(json!({
        "rdfs": "http://www.w3.org/2000/01/rdf-schema#",
        "prov": "http://www.w3.org/ns/prov#",
        "xsd": "http://www.w3.org/2001/XMLSchema#",
        "aliases": "rdfs:label",
        "startedAtTime": {"@id": "prov:startedAtTime", "@type": "xsd:date"},
        "wasAssociatedWith": {"@id": "prov:wasAssociatedWith", "@type": "@id"},
    }))?;
    let repository = RdfRepository::construct(&Config {
        paths: &[Path::new(".")],
        base: Some(&base),
        link_predicate: Some(&link_predicate),
        body_predicate: &body_predicate,
        context: &context,
    })?;
    let mut serializer = RdfSerializer::from_format(RdfFormat::Turtle).for_writer(Vec::new());
    for triple in repository.triples() {
        serializer.serialize_triple(&to_oxrdf(triple))?;
    }
    let output = String::from_utf8(serializer.finish()?)?;
    print!("{output}");
    assert_eq!(output, EXPECTED);
    Ok(())
}
