// Without this, Windows opens a terminal window next to the panel.
#![windows_subsystem = "windows"]

#[cfg(any(windows, target_os = "macos"))]
mod panel;

#[cfg(any(windows, target_os = "macos"))]
fn main() {
    panel::main();
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("The panel is for Windows and macOS. Use the journaldock command here.");
    std::process::exit(1);
}

#[cfg(test)]
mod tests {
    /// Every text between `before` and the next quote.
    fn texts<'a>(source: &'a str, before: &str) -> Vec<&'a str> {
        source
            .split(before)
            .skip(1)
            .filter_map(|rest| rest.split('"').next())
            .collect()
    }

    #[test]
    fn every_text_has_a_translation() {
        let indonesian = include_str!("../../../lang/id.json");
        let code = include_str!("panel.rs");
        let core = include_str!("../../core/src/lib.rs");
        let steps = texts(code, "(\"").into_iter().chain(texts(core, "=> \""));
        let steps = steps.filter(|text| text.ends_with("..."));
        let mut all = texts(include_str!("../ui/panel.slint"), "Words.t(\"");
        all.extend(texts(code, "translate(\""));
        all.extend(steps);

        assert!(all.len() > 30, "{all:?}");
        for text in all {
            assert!(indonesian.contains(&format!("\"{text}\":")), "{text}");
        }
    }
}
