#![cfg(feature = "intl")]

use exact_js_api::{EngineConfig, JsEngine, StatelessGrants};
use exact_js_ibex::IbexEngine;
use exact_js_ibex_compile::compile_module;
use exact_js_intl_pack::{pack_base, PackFilter};
use exact_plan::Value;

#[test]
fn datetime_parts_preserve_local_fields_and_literals() {
    let blob = pack_base(&PackFilter {
        locales: Some(&["en-US", "fr-FR", "ja-JP"]),
        calendars: Some(&["gregory"]),
    })
    .unwrap();
    let mut engine = IbexEngine::new(EngineConfig::default())
        .unwrap()
        .with_fixed_now_ms(86_400_000)
        .with_intl_postcard(&blob)
        .unwrap();
    let module = compile_module(
        "datetime.js",
        r#"
        function parts(locale, options, date) {
            const f = new Intl.DateTimeFormat(locale, options);
            const result = f.formatToParts(date);
            if (result.map(p => p.value).join("") !== f.format(date)) {
                throw Error("parts differ from format");
            }
            return result.map(p => p.type + ":" + p.value).join("|");
        }

        export function check() {
            const utc = { timeZone: "UTC", weekday: "short" };
            const west = "America/Los_Angeles";
            return [
                parts("en-US", utc, new Date(0)),
                parts("en-US", utc),
                parts("en-US", { timeZone: west, weekday: "long" }, 0),
                parts("fr-FR", { timeZone: "UTC", weekday: "narrow" }, 0),
                parts("en-US", { month: "narrow", timeZone: "UTC" }, 0),
                parts("en-US", { weekday: "short", month: "long", day: "numeric" }, 0),
                parts("ja-JP", { weekday: "long", year: "numeric", month: "short", day: "numeric" }, 0),
                parts("en-US", { timeZone: west, dateStyle: "medium" }, 0),
                parts("fr-FR", { timeZone: "UTC", dateStyle: "full" }, 0),
                parts("en-US", { timeZone: "UTC", weekday: "short",
                    year: "numeric", month: "short", day: "numeric" }, 0),
                parts("en-US", { timeZone: west,
                    year: "numeric", month: "2-digit", day: "2-digit" }, 0),
                parts("en-US", { timeZone: "UTC" }, { valueOf() { return 0; } }),
                parts("fr-FR", { timeStyle: "short" }, 0),
                parts("en-US", { dateStyle: "full", timeStyle: "long",
                    timeZone: "America/New_York" }, 0),
            ].join("\n");
        }

        export function errors() {
            const f = new Intl.DateTimeFormat("en-US", { timeZone: "UTC" });
            return [
                () => f.formatToParts(new Date(NaN)),
                () => f.formatToParts(Infinity),
                () => new Intl.DateTimeFormat("en-US", { weekday: "medium" }),
                () => new Intl.DateTimeFormat("en-US", { dateStyle: "full", weekday: "short" }),
            ].map(fn => {
                try { fn(); return "ok"; } catch (e) { return e.name; }
            }).join("|");
        }
        "#,
    )
    .unwrap()
    .with_grants(StatelessGrants::CLOCK);
    let mut call = |name| {
        let out = engine.call_stateless(&module, name, &[], None).unwrap();
        Value::from_bytes(&out.value_bytes)
            .unwrap()
            .text()
            .to_owned()
    };
    assert_eq!(
        call("check"),
        [
            "weekday:Thu",
            "weekday:Fri",
            "weekday:Wednesday",
            "weekday:J",
            "month:J",
            "weekday:Thu|literal:, |month:January|literal: |day:1",
            "year:1970|literal:年|month:1|literal:月|day:1|literal:日|weekday:木曜日",
            "month:Dec|literal: |day:31|literal:, |year:1969",
            "weekday:jeudi|literal: |day:1|literal: |month:janvier|literal: |year:1970",
            "weekday:Thu|literal:, |month:Jan|literal: |day:1|literal:, |year:1970",
            "month:12|literal:/|day:31|literal:/|year:1969",
            "month:1|literal:/|day:1|literal:/|year:1970",
            "hour:00|literal::|minute:00",
            concat!(
                "weekday:Wednesday|literal:, |month:December|literal: |day:31|literal:, |",
                "year:1969|literal: at |hour:7|literal::|minute:00|literal::|second:00|",
                "literal:\u{202f}|dayPeriod:PM|literal: |timeZoneName:EST"
            ),
        ]
        .join("\n")
    );
    assert_eq!(call("errors"), "RangeError|RangeError|RangeError|TypeError");
}

/// An offset zone name is one `timeZoneName` part, as ECMA-402 gives one
/// part per pattern field. The answers are Node 24's (Chrome 159 differs
/// only in the space before the day period).
#[test]
fn an_offset_zone_name_is_one_part() {
    let text = zone_parts(&[
        ("en-US", r#"{ timeStyle: "long", timeZone: "Asia/Tokyo" }"#),
        (
            "en-US",
            r#"{ timeStyle: "long", timeZone: "Asia/Kolkata" }"#,
        ),
        ("en-US", r#"{ timeStyle: "long", timeZone: "Etc/GMT+5" }"#),
        ("de-DE", r#"{ timeStyle: "long", timeZone: "Asia/Tokyo" }"#),
        (
            "en-US",
            r#"{ timeStyle: "long", timeZone: "America/New_York" }"#,
        ),
    ]);
    let (am, pm) = (
        DAY_PERIOD.replace("{}", "AM"),
        DAY_PERIOD.replace("{}", "PM"),
    );
    assert_eq!(
        text,
        [
            format!("hour:9|literal::|minute:00|literal::|second:00|{am}|literal: |timeZoneName:GMT+9"),
            format!("hour:5|literal::|minute:30|literal::|second:00|{am}|literal: |timeZoneName:GMT+5:30"),
            format!("hour:7|literal::|minute:00|literal::|second:00|{pm}|literal: |timeZoneName:GMT-5"),
            "hour:09|literal::|minute:00|literal::|second:00|literal: |timeZoneName:GMT+9".to_owned(),
            format!("hour:7|literal::|minute:00|literal::|second:00|{pm}|literal: |timeZoneName:EST"),
        ]
        .join("\n")
    );
}

/// CLDR's long and full time styles name the zone and short and medium do
/// not, whether or not `timeZone` is given. The answers are Node 24's.
#[test]
fn time_styles_name_the_zone_by_their_length() {
    let text = zone_parts(&[
        ("en-US", r#"{ timeStyle: "short", timeZone: "UTC" }"#),
        (
            "en-US",
            r#"{ timeStyle: "medium", timeZone: "America/New_York" }"#,
        ),
        (
            "en-US",
            r#"{ dateStyle: "long", timeStyle: "short", timeZone: "America/Los_Angeles" }"#,
        ),
        (
            "de-DE",
            r#"{ timeStyle: "short", timeZone: "Europe/Berlin" }"#,
        ),
        ("en-US", r#"{ timeStyle: "long" }"#),
    ]);
    let (am, pm) = (
        DAY_PERIOD.replace("{}", "AM"),
        DAY_PERIOD.replace("{}", "PM"),
    );
    assert_eq!(
        text,
        [
            format!("hour:12|literal::|minute:00|{am}"),
            format!("hour:7|literal::|minute:00|literal::|second:00|{pm}"),
            format!("month:December|literal: |day:31|literal:, |year:1969|literal: at |hour:4|literal::|minute:00|{pm}"),
            "hour:01|literal::|minute:00".to_owned(),
            format!("hour:12|literal::|minute:00|literal::|second:00|{am}|literal: |timeZoneName:UTC"),
        ]
        .join("\n")
    );
}

const DAY_PERIOD: &str = "literal:\u{202f}|dayPeriod:{}";

/// `formatToParts(0)` for each locale and options literal, one line each.
fn zone_parts(cases: &[(&str, &str)]) -> String {
    let blob = pack_base(&PackFilter {
        locales: Some(&["en-US", "de-DE"]),
        calendars: Some(&["gregory"]),
    })
    .unwrap();
    let mut engine = IbexEngine::new(EngineConfig::default())
        .unwrap()
        .with_intl_postcard(&blob)
        .unwrap();
    let calls: Vec<_> = cases
        .iter()
        .map(|(locale, options)| format!("parts({locale:?}, {options})"))
        .collect();
    let source = format!(
        r#"
        function parts(locale, options) {{
            const f = new Intl.DateTimeFormat(locale, options);
            const result = f.formatToParts(0);
            if (result.map(p => p.value).join("") !== f.format(0)) {{
                throw Error("parts differ from format");
            }}
            return result.map(p => p.type + ":" + p.value).join("|");
        }}
        export function check() {{ return [{}].join("\n"); }}
        "#,
        calls.join(", ")
    );
    let module = compile_module("zones.js", &source).unwrap();
    let out = engine.call_stateless(&module, "check", &[], None).unwrap();
    Value::from_bytes(&out.value_bytes)
        .unwrap()
        .text()
        .to_owned()
}
