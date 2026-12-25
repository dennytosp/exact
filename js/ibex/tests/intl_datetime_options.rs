#![cfg(feature = "intl")]
//! The time fields and the clock options of `Intl.DateTimeFormat`. Expectations come from
//! Node, apart from narrow no-break spaces before a day period.

use exact_js_api::{EngineConfig, JsEngine};
use exact_js_ibex::IbexEngine;
use exact_js_ibex_compile::compile_module;
use exact_js_intl_pack::{pack_base, PackFilter};

const HELPERS: &str = r#"
const DAWN = Date.UTC(2026, 0, 2, 9, 5, 7, 89);
const DUSK = Date.UTC(2026, 0, 2, 21, 5, 7, 89);
const NUMERIC = { year: "numeric", month: "numeric", day: "numeric" };
const PADDED = { year: "numeric", month: "2-digit", day: "2-digit" };
function check(locale, options, date, expected) {
    const f = new Intl.DateTimeFormat(locale, { timeZone: "UTC", ...options });
    const parts = f.formatToParts(date).map(p => p.value).join("");
    for (const text of [f.format(date), parts]) {
        const actual = text.replaceAll("\u202f", " ");
        if (actual !== expected)
            throw Error(`${locale} ${JSON.stringify(options)}: ${actual}, not ${expected}`);
    }
}
function resolves(locale, options, expected) {
    const o = new Intl.DateTimeFormat(locale, options).resolvedOptions();
    const actual = Object.keys(expected).map(key => o[key]);
    if (JSON.stringify(actual) !== JSON.stringify(Object.values(expected)))
        throw Error(`${JSON.stringify(options)} resolves to ${JSON.stringify(actual)}`);
}
function rejects(options, error = RangeError) {
    try { new Intl.DateTimeFormat("en", options); }
    catch (e) {
        if (e instanceof error) return;
        throw e;
    }
    throw Error(`${JSON.stringify(options)} is accepted`);
}
"#;

fn run(body: &str) {
    let blob = pack_base(&PackFilter {
        locales: Some(&["en-US", "de-DE", "ja-JP", "ar-EG"]),
        calendars: Some(&["gregory"]),
    })
    .unwrap();
    let mut engine = IbexEngine::new(EngineConfig::default())
        .unwrap()
        .with_intl_postcard(&blob)
        .unwrap();
    let source = format!("{HELPERS}\nexport function run() {{ {body} }}");
    let module = compile_module("options.js", &source).unwrap();
    engine.call_stateless(&module, "run", &[], None).unwrap();
}

#[test]
fn time_fields_print_a_time() {
    run(r#"
        check("en-US", { hour: "numeric" }, DAWN, "9 AM");
        check("en-US", { hour: "numeric", minute: "2-digit" }, DAWN, "9:05 AM");
        check("en-US", { hour: "2-digit", minute: "2-digit" }, DAWN, "09:05 AM");
        check("en-US", { hour: "numeric", minute: "2-digit" }, DUSK, "9:05 PM");
        check("en-US", { hour: "numeric", minute: "numeric", second: "numeric" }, DAWN, "9:05:07 AM");
        check("de-DE", { hour: "2-digit", minute: "2-digit" }, DAWN, "09:05");
        check("ja-JP", { hour: "2-digit", minute: "2-digit" }, DAWN, "09:05");
        check("ar-EG", { hour: "2-digit", minute: "2-digit" }, DAWN, "٠٩:٠٥ ص");
        const second = { hour: "numeric", minute: "2-digit", second: "2-digit" };
        check("en-US", { ...second, fractionalSecondDigits: 1 }, DAWN, "9:05:07.0 AM");
        check("en-US", { ...second, fractionalSecondDigits: 3 }, DAWN, "9:05:07.089 AM");
        check("de-DE", { ...second, hour: "2-digit", fractionalSecondDigits: 2 }, DAWN, "09:05:07,08");
        check("en-US", { ...second, fractionalSecondDigits: 3 }, -1, "11:59:59.999 PM");

        const types = new Intl.DateTimeFormat("en-US", { ...second, timeZone: "UTC" })
            .formatToParts(DAWN).map(p => p.type).join();
        if (types !== "hour,literal,minute,literal,second,literal,dayPeriod") throw Error(types);
        const fraction = new Intl.DateTimeFormat("de-DE",
            { ...second, fractionalSecondDigits: 3, timeZone: "UTC" })
            .formatToParts(DAWN).slice(-3).map(p => `${p.type}:${p.value}`).join();
        if (fraction !== "second:07,literal:,,fractionalSecond:089") throw Error(fraction);
        resolves("en-US", { hour: "2-digit", minute: "numeric", fractionalSecondDigits: 2 }, {
            year: undefined, hourCycle: "h12", hour12: true, hour: "2-digit", minute: "2-digit",
            second: "2-digit", fractionalSecondDigits: 2,
        });
        resolves("en-US", {}, { year: "numeric", hourCycle: undefined, hour: undefined });
        for (const options of [{ hour: "long" }, { minute: "short" }, { second: "1" },
            { fractionalSecondDigits: 0 }, { fractionalSecondDigits: 4 }]) rejects(options);
        for (const options of [{ hour: "numeric" }, { fractionalSecondDigits: 1 }])
            for (const style of ["dateStyle", "timeStyle"])
                rejects({ ...options, [style]: "short" }, TypeError);
    "#);
}

#[test]
fn date_and_time_fields_pad_independently() {
    run(r#"
        const minute = { minute: "2-digit" };
        check("en-US", { ...NUMERIC, hour: "numeric", ...minute }, DAWN, "1/2/2026, 9:05 AM");
        check("en-US", { ...NUMERIC, hour: "2-digit", ...minute }, DAWN, "1/2/2026, 09:05 AM");
        check("en-US", { ...PADDED, hour: "numeric", ...minute }, DAWN, "01/02/2026, 9:05 AM");
        check("en-US", { ...PADDED, hour: "2-digit", ...minute }, DAWN, "01/02/2026, 09:05 AM");
        check("en-US", { ...PADDED, day: "numeric" }, DAWN, "01/2/2026");
        check("en-US", { ...PADDED, month: "numeric" }, DAWN, "1/02/2026");
        check("ar-EG", { day: "2-digit" }, DAWN, "٠٢");
        check("en-US", { weekday: "long", hour: "numeric" }, DAWN, "Friday 9 AM");
        const evening = new Intl.DateTimeFormat("de-DE",
            { weekday: "long", hour: "numeric", timeZone: "UTC" }).formatToParts(DUSK);
        if (evening.find(p => p.type === "hour").value !== "21") throw Error("12-hour clock");
        resolves("en-US", { ...NUMERIC, hour: "2-digit" },
            { month: "numeric", day: "numeric", hour: "2-digit" });
        resolves("en-US", { ...PADDED, hour: "numeric" },
            { month: "2-digit", day: "2-digit", hour: "numeric" });
    "#);
}

#[test]
fn hour12_and_hour_cycle_choose_the_clock() {
    run(r#"
        const time = { hour: "numeric", minute: "2-digit" };
        const midnight = Date.UTC(2026, 0, 2, 0, 5);
        check("en-US", { ...time, hour12: false }, DUSK, "21:05");
        check("de-DE", { ...time, hour12: true }, DUSK, "9:05 PM");
        check("en-US", { ...time, hourCycle: "h23" }, midnight, "00:05");
        check("en-US", { ...time, hourCycle: "h12" }, midnight, "12:05 AM");
        check("en-US", { ...time, hourCycle: "h11" }, midnight, "0:05 AM");
        check("en-US", { ...time, hour12: true, hourCycle: "h23" }, DUSK, "9:05 PM");
        check("en-US", { timeStyle: "short", hour12: false }, DUSK, "21:05");
        check("en-US", { dateStyle: "short", timeStyle: "medium", hourCycle: "h23" }, DUSK,
            "1/2/26, 21:05:07");
        check("en-US-u-hc-h23", time, DUSK, "21:05");
        check("en-US-u-hc-h23", { ...time, hour12: true }, DUSK, "9:05 PM");
        // One locale keeps a formatter for each clock.
        check("en-US", time, DUSK, "9:05 PM");

        resolves("en-US", { ...time, hourCycle: "h23" },
            { locale: "en-US", hourCycle: "h23", hour12: false });
        resolves("en-US-u-hc-h23", { ...time, hourCycle: "h23" },
            { locale: "en-US-u-hc-h23", hourCycle: "h23" });
        resolves("en-US-u-hc-h23", { ...time, hourCycle: "h12" },
            { locale: "en-US", hourCycle: "h12" });
        resolves("en-US-u-hc-h23", { ...time, hour12: true }, { locale: "en-US", hour12: true });
        resolves("en-US", { hour12: false }, { hourCycle: undefined, hour12: undefined });
        rejects({ hourCycle: "24" });
    "#);
}

#[test]
fn time_zone_name_labels_the_zone() {
    run(r#"
        const east = { hour: "numeric", minute: "2-digit", timeZone: "America/New_York" };
        check("en-US", { ...east, timeZoneName: "short" }, DAWN, "4:05 AM EST");
        check("en-US", { ...east, timeZoneName: "shortOffset" }, DAWN, "4:05 AM GMT-5");
        check("en-US", { ...east, timeZoneName: "longOffset" }, DAWN, "4:05 AM GMT-05:00");
        const parts = new Intl.DateTimeFormat("en-US", { timeZoneName: "short", timeZone: "UTC" })
            .formatToParts(DAWN).map(p => `${p.type}:${p.value}`);
        if (!parts.includes("year:2026") || !parts.includes("timeZoneName:UTC"))
            throw Error(parts.join());
        resolves("en-US", { ...east, timeZoneName: "short" }, { timeZoneName: "short" });
        rejects({ timeZoneName: "narrow" });
        rejects({ timeZoneName: "short", timeStyle: "short" }, TypeError);
    "#);
}
