run:
    cd crates/rdf-repository-task/test && ls | cargo run -- owner-key

build:
    cargo build

lint:
    cargo +nightly fmt --check
    cargo +nightly clippy -- -D warnings -W clippy::cognitive_complexity -W clippy::excessive_nesting
    cargo +nightly udeps

test:
    cargo test
