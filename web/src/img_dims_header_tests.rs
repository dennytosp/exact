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
