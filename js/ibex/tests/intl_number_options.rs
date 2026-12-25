#![cfg(feature = "intl")]
//! `Intl.NumberFormat` options against ECMA-402 (SetNumberFormatDigitOptions,
//! ComputeExponentForMagnitude, GetNumberFormatPattern). Expectations come from Node.

use exact_js_api::{EngineConfig, JsEngine};
use exact_js_ibex::IbexEngine;
use exact_js_ibex_compile::compile_module;
use exact_js_intl_pack::{pack_base, PackFilter};

const HELPERS: &str = r#"
function check(locale, options, value, expected) {
    const f = new Intl.NumberFormat(locale, options);
    const parts = f.formatToParts(value).map(p => p.value).join("");
    for (const actual of [f.format(value), parts]) {
        if (actual !== expected)
            throw Error(`${JSON.stringify(options)} of ${value}: ${actual}, not ${expected}`);
    }
}
function resolves(options, expected) {
    const o = new Intl.NumberFormat("en", options).resolvedOptions();
    const actual = Object.keys(expected).map(key => o[key]);
    if (JSON.stringify(actual) !== JSON.stringify(Object.values(expected)))
        throw Error(`${JSON.stringify(options)} resolves to ${JSON.stringify(actual)}`);
}
function rejects(options, error = RangeError) {
    try { new Intl.NumberFormat("en", options); }
    catch (e) {
        if (e instanceof error) return;
        throw e;
    }
    throw Error(`${JSON.stringify(options)} is accepted`);
}
"#;

fn run(body: &str) {
    let blob = pack_base(&PackFilter {
        locales: Some(&["en", "de", "fr", "nl", "pl", "ar-EG"]),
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
fn minimum_integer_digits_pads_the_rounded_number() {
    run(r#"
        check("en", { minimumIntegerDigits: 2 }, 5, "05");
        check("en", { minimumIntegerDigits: 2 }, 0, "00");
        check("en", { minimumIntegerDigits: 2 }, 123, "123");
        check("en", { minimumIntegerDigits: 3, maximumFractionDigits: 0 }, 9.5, "010");
        check("en", { minimumIntegerDigits: 5 }, -1.5, "-00,001.5");
        check("en", { minimumIntegerDigits: 5, useGrouping: false }, 1, "00001");
        check("en", { minimumIntegerDigits: 2, style: "percent" }, 0.05, "05%");
        check("en", { minimumIntegerDigits: 3, style: "currency", currency: "USD" }, 1.5, "$001.50");
        check("en", { minimumIntegerDigits: 2, notation: "compact" }, 1200, "01.2K");
        check("en", { minimumIntegerDigits: 2 }, Infinity, "∞");
        check("ar-EG", { minimumIntegerDigits: 2 }, 5, "٠٥");
        check("fr", { minimumIntegerDigits: 2, notation: "compact", compactDisplay: "long" }, 1000,
            "mille");
        check("en", { minimumIntegerDigits: "2" }, 5, "05");
        check("en", { minimumIntegerDigits: undefined }, 5, "5");
        resolves({ minimumIntegerDigits: 21 }, { minimumIntegerDigits: 21 });
        for (const minimumIntegerDigits of [0, 22, -1, NaN, null, "x"])
            rejects({ minimumIntegerDigits });
        const order = [];
        const read = (name, value) => { order.push(name); return value; };
        new Intl.NumberFormat("en", {
            get minimumIntegerDigits() {
                return { valueOf: () => read("convert integer", 1) };
            },
            get minimumFractionDigits() { return read("fraction", undefined); },
        });
        if (order.join() !== "convert integer,fraction") throw Error(order.join());
    "#);
}
