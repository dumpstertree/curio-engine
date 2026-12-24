#[cfg(test)]
mod tests {
    #[test]
    fn the_docs_list_every_field_with_its_units() {
        let docs = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/plants.md")).unwrap();
        let start = docs.find("-->\n").map(|x| x + 4).unwrap();
        let end = docs.find("<!-- end of fields -->").unwrap();
        assert!(
            docs[start..end] == plants_core::reference(),
            "docs/plants.md lists other fields than the format has: paste in what `cargo run --release -p plants_core_tests --example reference` prints"
        );
        for field in plants_core::FIELDS {
            assert!(docs.contains(&format!("| `{}` |", field.name)), "{}", field.name);
        }
    }
}
