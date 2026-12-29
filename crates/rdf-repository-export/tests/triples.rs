use std::collections::HashSet;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::{env, fs};

use rdf_repository_export::{
    Config, Error, Graph, GraphLocations, JsonLdContext, KeyLink, ParseError, RdfRepository,
    TriplePositions,
};
use rdf_trilith_iri::{IriAbsoluteBuf, IriBuf};
use rdf_trilith_statement::{GraphMut, MemoryGraph, ObjectBuf, PredicateBuf, SubjectBuf};
use rdf_trilith_term::{DatatypeIriBuf, Literal};
use serde_json::json;

const BASE: &str = "https://wiki.example.org/";

type Triple = (SubjectBuf, PredicateBuf, ObjectBuf);

fn iri(text: &str) -> IriBuf {
    IriBuf::new(text).unwrap()
}

fn references() -> IriBuf {
    iri("http://purl.org/dc/terms/references")
}

fn rdf_type() -> IriBuf {
    iri("http://www.w3.org/1999/02/22-rdf-syntax-ns#type")
}

fn label() -> IriBuf {
    iri("http://www.w3.org/2000/01/rdf-schema#label")
}

fn associated_with() -> IriBuf {
    iri("http://www.w3.org/ns/prov#wasAssociatedWith")
}

fn body_predicate() -> IriBuf {
    iri("http://schema.org/text")
}

fn simple(text: &str) -> Literal {
    Literal::Simple {
        lexical_form: text.to_owned(),
    }
}

fn typed(text: &str, datatype: &str) -> Literal {
    Literal::Typed {
        lexical_form: text.to_owned(),
        datatype_iri: DatatypeIriBuf::new(datatype).unwrap(),
    }
}

fn body_count(graph: &MemoryGraph) -> usize {
    graph
        .triples()
        .filter(|triple| triple.predicate() == body_predicate())
        .count()
}

fn context() -> JsonLdContext {
    let terms = serde_json::from_str(include_str!("fixtures/context.json")).unwrap();
    JsonLdContext::new(terms).unwrap()
}

fn fixture(name: &str) -> IriBuf {
    iri(&format!("{BASE}tests/fixtures/{name}"))
}

fn key_fixture(name: &str) -> IriBuf {
    iri(&format!("{BASE}tests/keys/{name}"))
}

fn edge(name: &str) -> IriBuf {
    iri(&format!("{BASE}tests/edge/{name}"))
}

fn file_iri(path: &Path) -> IriBuf {
    iri(&format!("file://{}", path.display()))
}

fn triple(subject: IriBuf, predicate: IriBuf, object: impl Into<ObjectBuf>) -> Triple {
    (subject.into(), predicate, object.into())
}

fn construct(paths: &[&Path], base: Option<&str>) -> Result<RdfRepository, Error> {
    let base = base.map(|base| IriAbsoluteBuf::new(base).unwrap());
    RdfRepository::construct(&Config {
        paths,
        base: base.as_deref(),
        link_predicate: Some(&references()),
        body_predicate: &body_predicate(),
        context: &context(),
    })
}

fn repository(paths: &[&Path], base: Option<&str>) -> RdfRepository {
    construct(paths, base).unwrap()
}

fn collect(store: &impl Graph) -> MemoryGraph {
    let mut graph = MemoryGraph::new();
    for triple in store.triples() {
        graph.insert(triple);
    }
    graph
}

fn export(path: &str) -> MemoryGraph {
    collect(&repository(&[Path::new(path)], Some(BASE)))
}

fn located_source(repository: &RdfRepository, triple: &Triple) -> String {
    let location = repository.locations(triple).next().unwrap();
    let content = fs::read_to_string(location.path).unwrap();
    content[location.span].to_owned()
}

fn spans(repository: &RdfRepository) -> HashSet<Range<usize>> {
    repository
        .triples()
        .flat_map(|triple| repository.locations(triple))
        .map(|location| location.span)
        .collect()
}

fn turtle_file(name: &str, text: &str) -> PathBuf {
    temporary_file(name, "doc.ttl", text)
}

fn temporary_file(name: &str, file_name: &str, text: &str) -> PathBuf {
    let directory = env::temp_dir()
        .join("rdf-repository-export-tests")
        .join(name);
    fs::create_dir_all(&directory).unwrap();
    let path = directory.join(file_name);
    fs::write(&path, text).unwrap();
    path
}

#[test]
fn note_without_frontmatter() {
    let graph = export("tests/fixtures/minimal.md");
    let expected = [
        fixture("0176aad4-8445-431d-93f0-eeff1a5b5f09.md"),
        iri("https://example.com/"),
    ];
    for target in expected {
        assert!(graph.contains(triple(fixture("minimal.md"), references(), target)));
    }
    assert_eq!(body_count(&graph), 1);
    assert_eq!(graph.len(), 3);
}

#[test]
fn note_with_yaml_frontmatter() {
    let graph = export("tests/fixtures/plan.md");
    let subject = fixture("plan.md");
    let expected = [
        triple(subject.clone(), rdf_type(), fixture("20251204173152.md")),
        triple(subject.clone(), label(), simple("AP1")),
        triple(
            subject.clone(),
            iri("http://www.w3.org/ns/prov#startedAtTime"),
            typed("2025-02-01", "http://www.w3.org/2001/XMLSchema#date"),
        ),
        triple(
            subject.clone(),
            associated_with(),
            fixture("60178bab-87e1-4425-943d-873d35f6c928.md"),
        ),
        triple(
            subject.clone(),
            references(),
            fixture("bf9186dc-894b-4a7a-8efb-701657478b02.md"),
        ),
        triple(
            subject,
            references(),
            fixture("3c46d666-b5a6-499d-a4ab-ef659982b882.md"),
        ),
    ];
    for triple in expected {
        assert!(graph.contains(&triple), "missing {triple:?}");
    }
}

#[test]
fn note_with_turtle_frontmatter() {
    let graph = export("tests/fixtures/turtle.md");
    let subject = fixture("turtle.md");
    let expected = [
        triple(
            subject.clone(),
            rdf_type(),
            iri("http://www.w3.org/ns/prov#Activity"),
        ),
        triple(
            subject.clone(),
            associated_with(),
            fixture("60178bab-87e1-4425-943d-873d35f6c928"),
        ),
        triple(
            subject,
            references(),
            fixture("3c46d666-b5a6-499d-a4ab-ef659982b882.md"),
        ),
    ];
    for triple in expected {
        assert!(graph.contains(&triple), "missing {triple:?}");
    }
}

#[test]
fn directory_produces_the_union_of_its_files() {
    let graph = export("tests/fixtures");
    assert_eq!(graph.len(), 21);
    assert_eq!(body_count(&graph), 5);
    assert!(graph.contains(triple(
        fixture("minimal.md"),
        references(),
        fixture("0176aad4-8445-431d-93f0-eeff1a5b5f09.md"),
    )));
    assert!(graph.contains(triple(
        fixture("turtle.md"),
        rdf_type(),
        iri("http://www.w3.org/ns/prov#Activity"),
    )));
    assert!(graph.contains(triple(
        fixture("sub/nested.md"),
        references(),
        fixture("sub/sibling.md"),
    )));
    assert!(graph.contains(triple(
        fixture("sub/My%20Note.md"),
        references(),
        fixture("sub/minimal.md"),
    )));
    assert!(graph.contains(triple(
        fixture("graph.ttl"),
        references(),
        fixture("minimal"),
    )));
}

#[test]
fn file_listed_twice_is_read_once() {
    let directory = Path::new("tests/fixtures");
    let file = Path::new("tests/fixtures/minimal.md");
    assert_eq!(repository(&[directory, file], Some(BASE)).len(), 21);
}

#[test]
fn absolute_path_is_the_file_iri() {
    let path = turtle_file(
        "absolute",
        "<> <http://example.org/p> <http://example.org/a> .\n",
    );
    let graph = collect(&repository(&[&path], Some(BASE)));
    assert!(graph.contains(triple(
        file_iri(&path),
        iri("http://example.org/p"),
        iri("http://example.org/a"),
    )));
}

#[test]
fn relative_path_without_base_resolves_against_the_working_directory() {
    let graph = collect(&repository(&[Path::new("tests/fixtures/minimal.md")], None));
    let directory = env::current_dir().unwrap().join("tests/fixtures");
    assert!(graph.contains(triple(
        file_iri(&directory.join("minimal.md")),
        references(),
        file_iri(&directory.join("0176aad4-8445-431d-93f0-eeff1a5b5f09.md")),
    )));
}

#[test]
fn turtle_statements_carry_spans() {
    let text = "@prefix prov: <http://www.w3.org/ns/prov#> .\n\
                <> a prov:Activity .\n\
                <> prov:wasAssociatedWith <other> .\n";
    let path = turtle_file("spans", text);
    let repository = repository(&[&path], Some(BASE));
    let association = triple(
        file_iri(&path),
        associated_with(),
        file_iri(&path.with_file_name("other")),
    );
    let locations: Vec<_> = repository.locations(&association).collect();
    assert_eq!(locations.len(), 1);
    assert_eq!(locations[0].path, path);
    assert_eq!(
        &text[locations[0].span.clone()],
        "<> prov:wasAssociatedWith <other> ."
    );
    assert_eq!(repository.len(), 2);
}

#[test]
fn same_subject_in_two_statements() {
    let text = "<> <http://example.org/p> <http://example.org/a> .\n\
                <> <http://example.org/q> <http://example.org/b> .\n";
    let path = turtle_file("same-subject", text);
    let repository = repository(&[&path], Some(BASE));
    assert_eq!(spans(&repository).len(), 2);
    assert_eq!(repository.len(), 2);
}

#[test]
fn shared_blank_node_label_across_statements() {
    let text = "_:shared <http://example.org/p> <http://example.org/a> .\n\
                _:shared <http://example.org/p> <http://example.org/b> .\n";
    let path = turtle_file("shared-blank-node", text);
    let graph = collect(&repository(&[&path], Some(BASE)));
    assert_eq!(graph.len(), 2);
    let subjects: HashSet<_> = graph.triples().map(|triple| triple.subject()).collect();
    assert_eq!(subjects.len(), 1);
}

#[test]
fn blank_node_property_list_statement() {
    let text = "<> <http://example.org/p> [ <http://example.org/q> <http://example.org/o> ] .\n";
    let path = turtle_file("property-list", text);
    let repository = repository(&[&path], Some(BASE));
    assert_eq!(spans(&repository).len(), 1);
    assert_eq!(repository.len(), 2);
}

#[test]
fn link_location_spans_the_link() {
    let repository = repository(&[Path::new("tests/fixtures/minimal.md")], Some(BASE));
    let link = triple(
        fixture("minimal.md"),
        references(),
        fixture("0176aad4-8445-431d-93f0-eeff1a5b5f09.md"),
    );
    assert_eq!(
        located_source(&repository, &link),
        "[another note](0176aad4-8445-431d-93f0-eeff1a5b5f09.md)"
    );
}

#[test]
fn body_location_spans_the_body() {
    let path = Path::new("tests/fixtures/minimal.md");
    let content = fs::read_to_string(path).unwrap();
    let repository = repository(&[path], Some(BASE));
    let body = triple(fixture("minimal.md"), body_predicate(), simple(&content));
    assert_eq!(located_source(&repository, &body), content);
}

#[test]
fn yaml_location_spans_the_frontmatter_block() {
    let repository = repository(&[Path::new("tests/fixtures/plan.md")], Some(BASE));
    let aliases = triple(fixture("plan.md"), label(), simple("AP1"));
    let source = located_source(&repository, &aliases);
    assert!(source.starts_with("---\naliases:"));
    assert!(source.trim_end().ends_with("873d35f6c928.md)\"\n---"));
}

#[test]
fn turtle_frontmatter_location_spans_the_statement() {
    let repository = repository(&[Path::new("tests/fixtures/turtle.md")], Some(BASE));
    let activity = triple(
        fixture("turtle.md"),
        rdf_type(),
        iri("http://www.w3.org/ns/prov#Activity"),
    );
    let source = located_source(&repository, &activity);
    assert!(source.starts_with("<> a prov:Activity ;"));
    assert!(source.ends_with("<60178bab-87e1-4425-943d-873d35f6c928> ."));
}

#[test]
fn location_counts_the_byte_order_mark() {
    let repository = repository(&[Path::new("tests/edge/bom.md")], Some(BASE));
    let aliases = triple(edge("bom.md"), label(), simple("x"));
    let location = repository.locations(&aliases).next().unwrap();
    assert_eq!(location.span.start, '\u{feff}'.len_utf8());
    assert!(located_source(&repository, &aliases).starts_with("---"));
}

#[test]
fn link_with_heading_anchor() {
    let graph = export("tests/edge/anchor.md");
    assert!(graph.contains(triple(
        edge("anchor.md"),
        references(),
        edge("other.md#tasks"),
    )));
    assert_eq!(graph.len(), 2);
}

#[test]
fn comment_only_frontmatter() {
    let graph = export("tests/edge/comment.md");
    assert_eq!(body_count(&graph), 1);
    assert_eq!(graph.len(), 1);
}

#[test]
fn markdown_link_in_literal_survives() {
    let graph = export("tests/edge/links.md");
    let expected = [
        triple(
            edge("links.md"),
            iri("http://purl.org/dc/terms/abstract"),
            simple("[AP2](3c46d666.md)"),
        ),
        triple(edge("links.md"), associated_with(), edge("60178bab.md")),
    ];
    for triple in expected {
        assert!(graph.contains(&triple), "missing {triple:?}");
    }
}

#[test]
fn crlf_turtle_frontmatter() {
    let graph = export("tests/edge/crlf.md");
    assert!(graph.contains(triple(edge("crlf.md"), associated_with(), edge("other"))));
}

#[test]
fn byte_order_mark_before_frontmatter() {
    let graph = export("tests/edge/bom.md");
    assert!(graph.contains(triple(edge("bom.md"), label(), simple("x"))));
}

#[test]
fn parse_error_names_the_file() {
    let path = temporary_file("unmapped-key", "note.md", "---\nunmapped: value\n---\n");
    let Err(Error::Parse {
        path: failed,
        source,
    }) = construct(&[&path], Some(BASE))
    else {
        panic!("expected a parse error");
    };
    assert_eq!(failed, path);
    assert!(matches!(source, ParseError::UnmappedKey { key } if key == "unmapped"));
}

#[test]
fn invalid_context_is_rejected() {
    let unknown_keyword = json!({"a": {"@id": "http://example.org/a", "@bogus": 1}});
    assert!(JsonLdContext::new(json!(42)).is_err());
    assert!(JsonLdContext::new(json!({"a": 42})).is_err());
    assert!(JsonLdContext::new(unknown_keyword).is_err());
}

#[test]
fn key_link_resolves_to_the_file_of_that_name() {
    let graph = export("tests/keys");
    let subject = key_fixture("linking.md");
    let expected = [
        triple(subject.clone(), references(), key_fixture("notes/plan.md")),
        triple(
            subject.clone(),
            associated_with(),
            key_fixture("notes/organization.md"),
        ),
        triple(
            subject,
            associated_with(),
            key_fixture("notes/Über%20sicht.md"),
        ),
    ];
    for triple in expected {
        assert!(graph.contains(&triple), "missing {triple:?}");
    }
}

#[test]
fn key_naming_several_files_links_each() {
    let graph = export("tests/keys");
    for target in ["notes/shared.md", "more/shared.md"] {
        assert!(graph.contains(triple(
            key_fixture("linking.md"),
            references(),
            key_fixture(target),
        )));
    }
}

#[test]
fn wiki_link_is_a_key_link() {
    let repository = repository(&[Path::new("tests/keys")], Some(BASE));
    let link = triple(
        key_fixture("linking.md"),
        references(),
        key_fixture("notes/plan.md"),
    );
    let content = fs::read_to_string("tests/keys/linking.md").unwrap();
    let sources: HashSet<&str> = repository
        .locations(&link)
        .map(|location| &content[location.span])
        .collect();
    assert_eq!(sources, HashSet::from(["[the plan](plan)", "[[plan]]"]));
}

#[test]
fn key_naming_no_resource_is_unresolved() {
    let path = temporary_file("unresolved-key", "note.md", "See [x](missing).\n");
    let repository = repository(&[&path], Some(BASE));
    let links: Vec<KeyLink> = repository.key_links().collect();
    let [KeyLink::Unresolved { path: linking, key }] = links.as_slice() else {
        panic!("expected one unresolved key link");
    };
    assert_eq!(*linking, path);
    assert_eq!(key.to_string(), "missing");
    assert_eq!(repository.len(), 1);
}

#[test]
fn resolved_key_link_names_every_resource() {
    let repository = repository(&[Path::new("tests/keys")], Some(BASE));
    let resources: HashSet<&IriBuf> = repository
        .key_links()
        .filter_map(|link| match link {
            KeyLink::Resolved { key, resources, .. } if key.to_string() == "shared" => {
                Some(resources)
            }
            _ => None,
        })
        .flatten()
        .collect();
    let expected = [
        key_fixture("notes/shared.md"),
        key_fixture("more/shared.md"),
    ];
    assert_eq!(resources, expected.iter().collect());
}

#[test]
fn absolute_frontmatter_target_is_the_iri() {
    let graph = export("tests/edge/absolute.md");
    assert!(graph.contains(triple(
        edge("absolute.md"),
        associated_with(),
        iri("https://infai.org/"),
    )));
}

#[test]
fn rejected_link_fails() {
    let path = temporary_file("rejected-link", "note.md", "See [[a b/x]].\n");
    let Err(Error::Parse { source, .. }) = construct(&[&path], Some(BASE)) else {
        panic!("expected a parse error");
    };
    assert!(matches!(source, ParseError::Link { link, .. } if link == "[[a b/x]]"));
}

#[test]
fn reference_link_is_read_like_an_inline_link() {
    let repository = repository(&[Path::new("tests/edge/reference.md")], Some(BASE));
    let link = triple(edge("reference.md"), references(), edge("other.md"));
    let content = fs::read_to_string("tests/edge/reference.md").unwrap();
    let sources: Vec<&str> = repository
        .locations(&link)
        .map(|location| &content[location.span])
        .collect();
    assert_eq!(sources, ["[the plan][plan]", "[plan][]", "[plan]"]);
    assert_eq!(repository.len(), 4);
}

#[test]
fn without_link_predicate_body_links_yield_no_triple() {
    let repository = RdfRepository::construct(&Config {
        paths: &[Path::new("tests/keys/linking.md")],
        base: Some(&IriAbsoluteBuf::new(BASE).unwrap()),
        link_predicate: None,
        body_predicate: &body_predicate(),
        context: &context(),
    })
    .unwrap();
    let graph = collect(&repository);
    assert_eq!(body_count(&graph), 1);
    assert_eq!(graph.len(), 1);
    assert_eq!(repository.key_links().count(), 2);
}
