use super::decode;

fn svg(width: &str, height: &str) -> Vec<u8> {
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}"></svg>"#)
        .into_bytes()
}

/// Chrome 159 gives these files a natural size of 300x150: it refuses the lengths.
#[test]
fn an_svg_length_chrome_refuses_gives_no_size() {
    for (w, h) in [
        ("320 px", "240 px"),
        ("320 PX", "240px"),
        ("320.", "240."),
        ("\u{a0}320", "240\u{a0}"),
        ("", "240"),
        (".", "240"),
    ] {
        assert_eq!(decode(&svg(w, h)), None, "{w:?} {h:?}");
    }
    for (w, h) in [
        ("320", "240"),
        ("320px", "240PX"),
        ("\t320 ", " 240\n"),
        ("0320", "240.0"),
        ("320.000", " 240px "),
    ] {
        assert_eq!(decode(&svg(w, h)), Some((320, 240)), "{w:?} {h:?}");
    }
}

/// An SVG file is XML, so its names are case-sensitive: Chrome ignores `WIDTH` and does
/// not load an `<SVG>` root at all.
#[test]
fn svg_names_match_in_lower_case_only() {
    for file in [
        r#"<svg xmlns="http://www.w3.org/2000/svg" WIDTH="320" HEIGHT="240"></svg>"#,
        r#"<svg xmlns="http://www.w3.org/2000/svg" Width="320" height="240"></svg>"#,
        r#"<SVG xmlns="http://www.w3.org/2000/svg" width="320" height="240"></SVG>"#,
    ] {
        assert_eq!(decode(file.as_bytes()), None, "{file}");
    }
    let file = r#"<svg xmlns="http://www.w3.org/2000/svg" width="320PX" height="240"></svg>"#;
    assert_eq!(decode(file.as_bytes()), Some((320, 240)));
}
