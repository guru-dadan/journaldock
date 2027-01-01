//! Checks that every text of the interface has an Indonesian translation.

use std::fs;
use std::path::Path;

/// The texts that follow `start` in all files with the extension.
fn texts(folder: &str, extension: &str, start: &str, end: char) -> Vec<String> {
    let mut found = Vec::new();
    let mut folders = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join(folder)];

    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|found| found == extension) {
                let code = fs::read_to_string(path).unwrap();
                found.extend(
                    code.split(start)
                        .skip(1)
                        .filter_map(|rest| Some(rest.split_once(end)?.0.to_owned())),
                );
            }
        }
    }

    found
}

#[test]
fn every_text_is_translated() {
    let translations: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(include_str!("../lang/id.json")).unwrap();

    for (folder, extension, start, end, least) in [
        ("resources/js", "tsx", "{t('", '\'', 15),
        ("resources/js", "tsx", " t('", '\'', 4),
        ("resources/js", "tsx", "[t('", '\'', 3),
        ("resources/views", "html", "__(\"", '"', 6),
        ("src", "rs", "lang::get!(\"", '"', 2),
        ("src", "rs", ".reject(\"", '"', 2),
        ("src", "rs", " => \"The ", '"', 0),
    ] {
        let found = texts(folder, extension, start, end);
        assert!(found.len() >= least, "{start}: {found:?}");

        for text in found {
            let text = if start.ends_with("The ") {
                format!("The {text}")
            } else {
                text
            };
            assert!(translations.contains_key(&text), "{folder}: {text}");
        }
    }

    for (text, translation) in &translations {
        assert!(
            translation.is_object() || translation.as_str().is_some_and(|text| !text.is_empty()),
            "{text}"
        );
    }
}
