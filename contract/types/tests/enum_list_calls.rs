//! A list call keeps the items of its lists, so a member literal among them is still a member.

use contract_syntax::parse;
use contract_types::check;

const KIND: &str = "enum<\"apple\", \"b\">";

/// The refusal of a component that declares `body`, as its id and message.
fn refusal(body: &str) -> Option<String> {
    let src = format!("component App:\n{body}  view:\n    text(\"x\")\n");
    let file = parse(&src).unwrap_or_else(|e| panic!("{src}\n{e:?}"));
    let refused = check(&file, |_| false).err();
    refused.map(|e| format!("{} {}", e.id, e.message))
}

#[test]
fn a_list_call_that_keeps_member_literals_is_an_enum_list() {
    let mut refused = Vec::new();
    for value in [
        "ks.append(\"apple\")",
        "ks.prepend(\"apple\")",
        "ks.concat([\"apple\"])",
    ] {
        let body = format!("  state ks: {KIND}[] = []\n  action add:\n    ks = {value}\n");
        refused.extend(refusal(&body));
    }
    for value in [
        "[\"apple\"].concat([\"b\"])",
        "[\"b\", \"apple\"].slice(1)",
        "[\"apple\", \"b\"].filter(x => x != \"b\")",
        "[[\"apple\"], [\"b\"]].flat()",
    ] {
        refused.extend(refusal(&format!("  state ks: {KIND}[] = {value}\n")));
    }
    let first = "first([\"apple\", \"b\"])";
    refused.extend(refusal(&format!("  state k: {KIND}? = {first}\n")));
    assert!(refused.is_empty(), "{refused:#?}");
}

#[test]
fn a_list_call_that_keeps_another_string_is_refused() {
    for value in [
        "ks.append(\"aple\")",
        "ks.append(name)",
        "ks.concat(\"a,b\".split(\",\"))",
    ] {
        let body = format!(
            "  state name = \"apple\"\n  state ks: {KIND}[] = []\n  action add:\n    ks = {value}\n"
        );
        let message = refusal(&body).unwrap_or_else(|| panic!("{value} was accepted"));
        assert!(message.starts_with("type-assign "), "{value}: {message}");
    }
}
