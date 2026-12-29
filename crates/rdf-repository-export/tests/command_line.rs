use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::{env, fs};

const NOTE: &str = "---\naliases:\n  - AP1\n  - AP2\n---\n";

const CONTEXT: &str =
    r#"{"rdfs": "http://www.w3.org/2000/01/rdf-schema#", "aliases": "rdfs:label"}"#;

const N_TRIPLES: &str = r#"<https://rdf-r.org/note.md> <http://www.w3.org/2000/01/rdf-schema#label> "AP1" .
<https://rdf-r.org/note.md> <http://www.w3.org/2000/01/rdf-schema#label> "AP2" .
"#;

const TURTLE: &str = r#"<https://rdf-r.org/note.md> <http://www.w3.org/2000/01/rdf-schema#label> "AP1" , "AP2" .
"#;

fn note_directory(name: &str) -> PathBuf {
    let directory = env::temp_dir().join("rdf-r-export-tests").join(name);
    fs::create_dir_all(&directory).unwrap();
    fs::write(directory.join("note.md"), NOTE).unwrap();
    fs::write(directory.join("context.json"), CONTEXT).unwrap();
    directory
}

fn export(directory: &Path, output_arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rdf-r-export"))
        .current_dir(directory)
        .args(["--base", "https://rdf-r.org/"])
        .args(["--link-predicate", "http://purl.org/dc/terms/references"])
        .args(["--body-predicate", "http://schema.org/text"])
        .args(["--context", "context.json"])
        .args(output_arguments)
        .arg("note.md")
        .output()
        .unwrap()
}

#[test]
fn serialization_flag_writes_to_stdout() {
    let output = export(&note_directory("stdout"), &["--serialization", "n-triples"]);
    assert!(output.status.success());
    assert_eq!(String::from_utf8(output.stdout).unwrap(), N_TRIPLES);
}

#[test]
fn output_extension_selects_the_serialization() {
    let directory = note_directory("extension");
    let output = export(&directory, &["--output", "graph.ttl"]);
    assert!(output.status.success());
    let written = fs::read_to_string(directory.join("graph.ttl")).unwrap();
    assert_eq!(written, TURTLE);
}

#[test]
fn serialization_flag_overrides_the_output_extension() {
    let directory = note_directory("override");
    let output_arguments = ["--output", "graph.ttl", "--serialization", "n-triples"];
    let output = export(&directory, &output_arguments);
    assert!(output.status.success());
    let written = fs::read_to_string(directory.join("graph.ttl")).unwrap();
    assert_eq!(written, N_TRIPLES);
}

#[test]
fn unknown_output_extension_fails_before_writing() {
    let directory = note_directory("unknown");
    let output = export(&directory, &["--output", "graph.txt"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(!directory.join("graph.txt").exists());
}

#[test]
fn output_or_serialization_is_required() {
    let output = export(&note_directory("neither"), &[]);
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn unresolved_key_is_a_warning() {
    let directory = note_directory("unresolved-key");
    fs::write(directory.join("note.md"), "See [x](missing).\n").unwrap();
    let output = export(&directory, &["--serialization", "n-triples"]);
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "warning: link key missing in note.md names no resource\n"
    );
    assert_eq!(String::from_utf8(output.stdout).unwrap().lines().count(), 1);
}
