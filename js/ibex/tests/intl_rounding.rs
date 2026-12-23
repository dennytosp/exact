#![cfg(feature = "intl")]
//! PluralRules and RelativeTimeFormat read a number through ECMA-402's
//! default digit options: at most three fraction digits, halfExpand. The
//! answers are Node 24's.

use exact_js_api::{EngineConfig, JsEngine};
use exact_js_ibex::IbexEngine;
use exact_js_ibex_compile::compile_module;
use exact_js_intl_pack::{pack_base, PackFilter};
use exact_plan::Value;

fn run(body: &str) -> String {
    let blob = pack_base(&PackFilter {
        locales: Some(&["en", "de", "ru", "ar", "fr", "cs"]),
        calendars: Some(&["gregory"]),
    })
    .unwrap();
    let mut engine = IbexEngine::new(EngineConfig::default())
        .unwrap()
        .with_intl_postcard(&blob)
        .unwrap();
    let source = format!("export function check() {{ return [{body}].join(\"\\n\"); }}");
    let module = compile_module("rounding.js", &source).unwrap();
    let out = engine.call_stateless(&module, "check", &[], None).unwrap();
    Value::from_bytes(&out.value_bytes)
        .unwrap()
        .text()
        .to_owned()
}

#[test]
fn plural_rules_round_to_three_fraction_digits() {
    let cases = [
        ("en", "cardinal", "1.0001", "one"),
        ("en", "cardinal", "-1.0001", "one"),
        ("en", "cardinal", "0.9995", "one"),
        ("en", "cardinal", "1.0005", "other"),
        ("en", "cardinal", "1.5", "other"),
        ("ru", "cardinal", "2.0001", "few"),
        ("en", "ordinal", "3.0004", "few"),
        ("ar", "cardinal", "0.0001", "zero"),
        ("ar", "cardinal", "0.00049", "zero"),
        ("fr", "cardinal", "1.9999", "other"),
        ("cs", "cardinal", "1.0001", "one"),
    ];
    let calls: Vec<_> = cases
        .iter()
        .map(|(locale, kind, value, _)| {
            format!("new Intl.PluralRules({locale:?}, {{ type: {kind:?} }}).select({value})")
        })
        .collect();
    let want: Vec<_> = cases.iter().map(|case| case.3).collect();
    assert_eq!(run(&calls.join(", ")), want.join("\n"));
}

#[test]
fn relative_time_rounds_and_reads_negative_zero_as_now() {
    let cases = [
        ("en", "{}", "1.23456", "day", "in 1.235 days"),
        ("en", "{}", "1.0001", "day", "in 1 day"),
        ("de", "{}", "-2.0004", "day", "vor 2 Tagen"),
        ("en", "{}", "1000.0004", "day", "in 1,000 days"),
        (
            "en",
            r#"{ style: "short" }"#,
            "2.71828",
            "hour",
            "in 2.718 hr.",
        ),
        ("en", "{}", "-0", "day", "0 days ago"),
        ("en", r#"{ numeric: "auto" }"#, "-0", "day", "today"),
        ("en", r#"{ numeric: "auto" }"#, "-0", "year", "this year"),
        ("en", r#"{ numeric: "auto" }"#, "0", "day", "today"),
        ("en", r#"{ numeric: "auto" }"#, "1", "day", "tomorrow"),
        ("en", r#"{ numeric: "auto" }"#, "1.5", "day", "in 1.5 days"),
    ];
    let calls: Vec<_> = cases
        .iter()
        .map(|(locale, options, value, unit, _)| {
            format!("new Intl.RelativeTimeFormat({locale:?}, {options}).format({value}, {unit:?})")
        })
        .collect();
    let want: Vec<_> = cases.iter().map(|case| case.4).collect();
    assert_eq!(run(&calls.join(", ")), want.join("\n"));
}
