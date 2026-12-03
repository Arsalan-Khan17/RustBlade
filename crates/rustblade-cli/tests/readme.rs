//! The README's migration example (`<!-- example: migrate -->`) shows what `migrate` really
//! writes: its first ```` ```blade ```` block is the input, the second the output.

#[test]
fn the_readme_migration_example_is_real_output() {
    let readme =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../README.md")).unwrap();
    let readme = readme.replace("\r\n", "\n");
    let section = readme
        .split("<!-- example: migrate -->")
        .nth(1)
        .and_then(|rest| rest.split("<!-- /examples -->").next())
        .expect("the README has a migrate example");
    let blocks: Vec<&str> = section
        .split("```blade\n")
        .skip(1)
        .map(|rest| rest.split("\n```").next().unwrap())
        .collect();
    let [input, output] = blocks[..] else {
        panic!(
            "expected an input and an output block, found {}",
            blocks.len()
        );
    };

    let migration = rustblade_cli::migrate(input);
    assert_eq!(migration.output, output);
    assert_eq!(
        migration.converted, 8,
        "the README says eight constructs converted"
    );
    assert_eq!(
        migration.issues.len(),
        1,
        "the README says one TODO: {:?}",
        migration.issues
    );
}
