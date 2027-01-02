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

/// The text inside every pair of quotes, outside comments and tests.
fn literals(code: &str) -> Vec<String> {
    let code = code.split("#[cfg(test)]").next().unwrap();
    let lines = code.lines().filter(|line| !line.trim_start().starts_with("//"));
    let code = lines.collect::<Vec<_>>().join("\n");
    let mut found = Vec::new();
    let mut letters = code.chars();

    while let Some(letter) = letters.next() {
        // A quote can also be a character by itself...
        if letter == '\'' && letters.as_str().starts_with("\"'") {
            letters.nth(1);
        }
        if letter != '"' {
            continue;
        }
        let mut text = String::new();
        while let Some(letter) = letters.next().filter(|letter| *letter != '"') {
            match letter {
                '\\' => match letters.next() {
                    Some('n') => text.push('\n'),
                    Some('\n') => {
                        let rest = letters.as_str().trim_start();
                        letters = rest.chars();
                    }
                    Some(letter) => text.push(letter),
                    None => {}
                },
                letter => text.push(letter),
            }
        }
        found.push(text);
    }

    found
}

#[test]
fn every_text_of_the_launcher_is_translated() {
    let translations: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(include_str!("../lang/id.json")).unwrap();
    // These only appear in logs and in terminals, which are in English...
    let untranslated = [
        "{} did not respond and was killed.",
        "{} {}: {what}. Starting it again in {} seconds.",
        "The panel is for Windows and macOS. Use the journaldock command here.",
        "The pages do not work: {reason}",
        "Changing to version {version} failed: {error}",
        "This could not be undone: {problem}",
        "Changing to version {} was interrupted and undone.",
    ];
    let mut count = 0;

    for folder in ["launcher/core/src", "launcher/panel/src"] {
        for entry in fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join(folder)).unwrap() {
            let path = entry.unwrap().path();
            if path.ends_with("service.rs") {
                continue;
            }
            for text in literals(&fs::read_to_string(&path).unwrap()) {
                let mut words = text.split(' ').skip(1);
                let sentence = words.any(|word| word.starts_with(|letter: char| letter.is_ascii_lowercase()))
                    && (text.starts_with("{}") || text.starts_with(|letter: char| letter.is_ascii_uppercase()))
                    && text.ends_with(['.', '}', ')'])
                    && !text.starts_with("SELECT ");
                if sentence && !untranslated.contains(&text.as_str()) {
                    count += 1;
                    assert!(translations.contains_key(&text), "{}: {text}", path.display());
                }
            }
        }
    }
    assert!(count > 90, "{count}");

    let found = texts("launcher/panel/ui", "slint", "Words.t(\"", '"');
    assert!(found.len() > 50);
    for text in found {
        assert!(translations.contains_key(&text), "{text}");
    }
}
