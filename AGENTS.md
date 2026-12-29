# AGENTS.md

## Project

rdf-repository — Rust tooling for markdown files with RDF metadata. Bidirectional: parse RDF from markdown frontmatter, generate/embed RDF into markdown, query/index collections.

## Architecture

Virtual Cargo workspace, all crates under `crates/`.

- **rdf-repository-shacl** (`crates/rdf-repository-shacl/`): core library, parsing/generating markdown with RDF metadata
- **rdf-repository-export** (`crates/rdf-repository-export/`): Obsidian wiki to RDF/Turtle exporter
- **rdf-repository-task** (`crates/rdf-repository-task/`): markdown task summary tool

## Key Decisions

- **RDF data model**: rdf-trilith crates (`rdf-trilith-term` terms, `rdf-trilith-statement` position traits and `Graph` traits) in rdf-repository-export; `oxrdf`/`oxrdfio` only at the parse/serialize boundary via the rdf-trilith `oxrdf` compat features
- **Frontmatter RDF formats**: Turtle, JSON-LD, N-Triples, RDF/XML, N-Quads, TriG
- **Markdown parser**: TBD (comrak or pulldown-cmark)
- **Edition**: Rust 2024
- Command line: clap derive in the binary `rdf-r-export` (`crates/rdf-repository-export/src/main.rs`); its flags mirror `rdf-diagram-cli` (`--output`, `--serialization`); errors are snafu, never anyhow
- Links: `rdf-trilith-links` parses them in rdf-repository-export; construction takes two runs, the first parses every file and finds the keys (`store/keys.rs`, today the file name), the second resolves each key link to every resource of its key

## Conventions

- No inline RDF yet (deferred)
- Additional deps (markdown parser, SPARQL) added as features land
