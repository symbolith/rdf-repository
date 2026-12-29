# rdf-r Architecture

## Overview

- rdf-repository is the store. There is no separate database.
- Markdown and Turtle files are the persistence format. Humans edit them directly.
- Bidirectional: files are read into a graph; mutations of the graph are written back into the files.

## RDF Tree

- produces triples
- accepts mutations
- points at where a term or statement is represented

- Composites all the way down to span leaves:
  - repo -> file -> block (yaml, turtle, body) -> statement -> span
- Each level owns the syntax problems of its own granularity
- The repo is itself a RDF Tree, a markdown file is a RDF Tree etc.

### Data structure

```
                                   +--------------------+
                                   | RdfRepository      |
                                   |   files: Vec<File> |
                                   |   keys: Keys       |
                                   +--------------------+
                                        0..n |
                                             v
                                   +-----------------------------+
                                   | File                        |
                                   |   path: PathBuf             |
                                   |   content: Content          |
                                   |   key_links: Vec<Wikilink>  |
                                   +-----------------------------+
                                             |
                                             v
                                   +--------------------+
                                   | Content (enum)     |
                                   +--------------------+
                             Markdown |       Turtle |
                                      v              |
       +-----------------------------------------+   |
       | MarkdownFile                            |   |
       |   frontmatter: Option<FrontmatterBlock> |   |
       |   links:       Vec<BodyLink>            |   |
       |   body:        Option<Body>             |   |
       +-----------------------------------------+   |
     body |      links |     frontmatter |           |
     0..1 |       0..n |            0..1 |           |
          v            v                 v           |
    +----------+ +----------+   +------------------+ |
    | Body     | | Wikilink |   | FrontmatterBlock | |
    |   span   | |   span   |   | (enum)           | |
    |   triple | |   triple |   +------------------+ |
    +----------+ +----------+ Yaml |     Turtle |    |
        1 |          1 |           v            v    v
          |            |     +-----------+  +------------------------------+
          |            |     | YamlBlock |  | TurtleBlock                  |
          |            |     |   span    |  |   statements: Vec<Statement> |
          |            |     |   triples |  +------------------------------+
          |            |     +-----------+           0..n |
          |            |      0..n |                      v
          |            |           |        +------------------------------+
          |            |           |        | Statement                    |
          |            |           |        |   span:    Range<usize>      |
          |            |           |        |   triples: Vec<StoredTriple> |
          |            |           |        +------------------------------+
          |            |           |                 0..n |
          v            v           v                      v
    +-----------------------------------------------------------------------+
    | StoredTriple = (SubjectBuf, PredicateBuf, ObjectBuf)                  |
    +-----------------------------------------------------------------------+
```

- An arrow label is the field or enum variant, the number beside it how many.
- A BodyLink is a Wikilink or a PendingLink, see Links.

### Links

- rdf-trilith-links parses every link: markdown link, wiki link, autolink.
- A reference link `[a][ref]` is read too. pulldown-cmark resolves its target.
- A link is read in a YamlBlock value whose term has `@type: @id`, and in the body when a link
  predicate is set.
- The target of the link decides the object of the triple:
  - relative: resolved against the file per RFC 3986
  - absolute: the IRI
  - key: every resource that carries the key
- Construction takes two runs:
  1. Every file is parsed into triples and PendingLinks.
  2. Every PendingLink is resolved into one Wikilink per resource.
- Between the runs, Keys maps each key to its resources. Today the key of a file is its name
  without the extension, and the resource is the file.
- A key without a resource yields no triple. `key_links` hands out every key link as Resolved or
  Unresolved.

```
    run 1                                run 2
    +-----------------+                  +----------------+
    | PendingLink     |   Keys           | Wikilink       |
    |   span          | ---------------> |   span         |
    |   subject       |   0..n per key   |   triple       |
    |   predicate     |                  +----------------+
    |   key           |
    +-----------------+
    in a BodyLink or a YamlBlock         in key_links of the File
```

### Mutation

- A mutation changes only what it must. Human formatting survives.

### IRI construction

- IRIs are formed by base layering per RFC 3986:
  1. @base in Turtle, or the JSON-LD context
  2. File path relative to the repo root
  3. Base declared in config.ttl
- When adding triples, SHACL shapes can help constructing the IRI.

### Lookup

- Any term, statement pattern? can be looked up: the tree yields every place it is represented.
- Locations mirror the tree: each store speaks its own location language,
- Mutations look up first, then edit.

## Command line

- `rdf-r-export` is the binary of this crate. It constructs the repository and writes every triple.
- It holds no RDF logic: arguments in, `Config` to the RDF Tree, triples out.
- The flags stand in for config.ttl until that has a vocabulary.

```
rdf-r-export [--base <IRI>] [--link-predicate <IRI>] --body-predicate <IRI> --context <FILE>
             <--output <PATH>|--serialization <turtle|n-triples>> <PATH>...
```

- `<PATH>...` names the files and directories of the repository.
- `--base` is the base of step 3 of IRI construction. Without it the working directory is the base.
- `--link-predicate` and `--body-predicate` are the predicates of the Wikilink and Body triples.
- Without `--link-predicate` no link of a body is exported.
- `--context` names a JSON file with the JSON-LD context that maps the keys of a YamlBlock.
- `--output` names the file the triples are written to. Without it they go to stdout.
- `--serialization` is `turtle` or `n-triples`. Without it the extension of `--output` decides,
  `ttl` or `nt`.
- One of `--output` and `--serialization` is required.
- A link key that names no resource is a warning on stderr. The export continues.
