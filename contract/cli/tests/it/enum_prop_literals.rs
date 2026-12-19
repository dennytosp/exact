//! A literal passed to an inline `enum<…>` prop is the style value it spells,
//! as it is through a `string` prop.

use crate::exact_runner::Kernel;
use crate::exact_runner::{DataError, DataSource, Runner};
use exact_plan::Value;

struct NoData;

impl DataSource for NoData {
    fn query(&mut self, source: &str, _: &[Value]) -> Result<Value, DataError> {
        Err(DataError::UnknownSource(source.into()))
    }
}

/// `T(p=value)` with `p` declared as `ty`, read by the line `view`.
fn through(ty: &str, view: &str, value: &str) -> String {
    format!(
        "component App\n  state calls = 0\n  action seen\n    calls = calls + 1\n  view\n    T(p=\"{value}\", seen=seen)\ncomponent T\n  props\n    p: {ty}\n    seen: action\n  view\n    {view}\n"
    )
}

fn inline(value: &str) -> String {
    format!("enum<\"{value}\", \"zz\">")
}

/// The style the box `t` gets, or the id its source is refused with.
fn style(src: &str) -> String {
    let plan = match contract::compile(src) {
        Ok(plan) => contract::bake(plan, NoData).unwrap(),
        Err(e) => return e.id.to_string(),
    };
    let kernel = Kernel::with_monospace();
    let r = Runner::boot(plan, NoData, kernel, Default::default(), "/").unwrap();
    let k = r.kernel();
    let node = k.node_by_key(k.find_by_test_id("t")[0]).unwrap();
    format!("{:?}", node.style)
}

#[test]
fn a_shorthand_splits_the_literal_of_an_inline_enum_prop() {
    for (attr, value) in [
        ("padding", "4px 8px"),
        ("margin", "1px 2px 3px"),
        ("border-radius", "4px 8px"),
        ("gap", "4px 8px"),
        ("border", "1px solid red"),
        ("flex", "2 0 10px"),
        ("transform", "scale(1.2)"),
    ] {
        let view = format!("view testId=\"t\" {attr}=p width=100 height=50");
        let want = style(&through("string", &view, value));
        assert!(want.contains("StyleProps"), "{attr}: {want}");
        let got = style(&through(&inline(value), &view, value));
        assert_eq!(got, want, "{attr}");
    }
}

#[test]
fn the_literal_of_an_inline_enum_prop_is_checked_as_written() {
    let refusal = |ty: &str, view: &str, value: &str| {
        let refused = contract::compile(&through(ty, view, value)).err();
        refused.map(|e| e.id.to_string())
    };
    for (view, value, want) in [
        ("view width=p", "nonsense", Some("lower-attr-value")),
        ("view padding=p", "nonsense", Some("lower-attr-value")),
        ("view intersect=seen intersect-margin=p", "200px 0px", None),
        (
            "view intersect=seen intersect-margin=p",
            "two px",
            Some("lower-intersect-margin"),
        ),
    ] {
        for ty in ["string", &inline(value)] {
            let got = refusal(ty, view, value);
            assert_eq!(got.as_deref(), want, "{view} with {value:?} as {ty}");
        }
    }
}
