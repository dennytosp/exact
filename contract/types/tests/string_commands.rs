//! A command that takes a string takes an enum's value too: an enum is a string when it runs.

use contract_syntax::parse;
use contract_types::check;

const CALLS: [(&str, &str); 7] = [
    ("setRangeText(v, v)", "type-set-range-text"),
    ("setRangeText(v, v, 0, 0, v)", "type-set-range-text"),
    ("showPopover(v)", "type-popover-command"),
    ("togglePopover(v, source=v)", "type-popover-command"),
    ("hidePopover(v)", "type-popover-command"),
    ("setMode(v, v)", "type-set-mode"),
    ("setRootFontSize(v)", "type-root-font-size"),
];

/// The id `call` is refused with where `v` is a state of type `ty`.
fn refusal(ty: &str, init: &str, call: &str) -> Option<String> {
    let src = format!(
        "component App:\n  state v: {ty} = {init}\n  action go:\n    {call}\n  view:\n    button(\"Go\", press=go)\n"
    );
    let file = parse(&src).unwrap();
    let refused = check(&file, |_| false).err();
    refused.map(|e| e.id.to_string())
}

#[test]
fn an_enum_is_a_string_argument() {
    let mut refused = Vec::new();
    for (call, _) in CALLS {
        for ty in ["string", "enum<\"medium\", \"125%\">"] {
            if let Some(id) = refusal(ty, "\"medium\"", call) {
                refused.push(format!("{call} with {ty}: {id}"));
            }
        }
    }
    assert!(refused.is_empty(), "{refused:#?}");
}

#[test]
fn another_type_is_still_refused() {
    for (call, id) in CALLS {
        assert_eq!(refusal("bool", "true", call).as_deref(), Some(id), "{call}");
    }
    // Each member is a size or none is: `end` is no size.
    assert_eq!(
        refusal(
            "enum<\"medium\", \"end\">",
            "\"medium\"",
            "setRootFontSize(v)"
        )
        .as_deref(),
        Some("type-root-font-size")
    );
}
