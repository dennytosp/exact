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
        locales: Some(&["en", "de", "fr", "nl", "es", "pl", "ar-EG"]),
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

#[test]
fn significant_digits_round_and_pad_in_place_of_fraction_digits() {
    run(r#"
        check("en", { maximumSignificantDigits: 3 }, 123456, "123,000");
        check("en", { maximumSignificantDigits: 3 }, 0.00012345, "0.000123");
        check("en", { maximumSignificantDigits: 2 }, 0.0996, "0.1");
        check("en", { minimumSignificantDigits: 3 }, 1, "1.00");
        check("en", { minimumSignificantDigits: 3 }, 0, "0.00");
        check("en", { minimumSignificantDigits: 2 }, 1234.56789, "1,234.56789");
        check("en", { minimumSignificantDigits: 3, maximumSignificantDigits: 3 }, 9.999, "10.0");
        check("en", { maximumSignificantDigits: 2, roundingMode: "floor" }, -1.21, "-1.3");
        check("en", { minimumSignificantDigits: 4, trailingZeroDisplay: "stripIfInteger" }, 5, "5");
        check("en", { style: "percent", maximumSignificantDigits: 2 }, 0.12345, "12%");
        check("en", { style: "currency", currency: "USD", maximumSignificantDigits: 2 }, 1234.5,
            "$1,200");
        check("en", { notation: "compact", maximumSignificantDigits: 3 }, 1234567, "1.23M");
        check("en", { notation: "compact", maximumSignificantDigits: 3 }, 999950, "1M");
        check("en", { notation: "compact", minimumSignificantDigits: 3 }, 1000, "1.00K");
        check("fr", { notation: "compact", compactDisplay: "long", minimumSignificantDigits: 3 },
            1000, "mille");
        check("de", { maximumSignificantDigits: 5, maximumFractionDigits: 1 }, 1.23456, "1,2346");
        resolves({ maximumSignificantDigits: 3, minimumFractionDigits: 2 }, {
            minimumFractionDigits: undefined, maximumFractionDigits: undefined,
            minimumSignificantDigits: 1, maximumSignificantDigits: 3, roundingPriority: "auto",
        });
        // Limits that do not apply are read but never converted.
        check("en", { maximumSignificantDigits: 1, maximumFractionDigits: 500 }, 12, "10");
        for (const digits of [0, 22, NaN]) {
            rejects({ minimumSignificantDigits: digits });
            rejects({ maximumSignificantDigits: digits });
        }
        rejects({ minimumSignificantDigits: 3, maximumSignificantDigits: 2 });
    "#);
}

#[test]
fn rounding_priority_chooses_between_fraction_and_significant_digits() {
    run(r#"
        const both = { maximumFractionDigits: 2, maximumSignificantDigits: 2 };
        for (const [value, more, less] of [
            [4.321, "4.32", "4.3"],
            [0.004321, "0.0043", "0"],
            [54.321, "54.32", "54"],
            [0, "0", "0"],
            [99.999, "100", "100"],
        ]) {
            check("en", { ...both, roundingPriority: "morePrecision" }, value, more);
            check("en", { ...both, roundingPriority: "lessPrecision" }, value, less);
        }
        // On a tie more precision pads significant digits and less precision fraction digits.
        const tie = { minimumFractionDigits: 2, maximumFractionDigits: 2, maximumSignificantDigits: 3 };
        check("en", { ...tie, roundingPriority: "morePrecision" }, 1, "1");
        check("en", { ...tie, roundingPriority: "lessPrecision" }, 1, "1.00");
        check("en", { roundingPriority: "morePrecision" }, 1.23456, "1.23456");
        check("en", { roundingPriority: "lessPrecision" }, 1.23456, "1.235");
        check("en", { roundingPriority: "lessPrecision", notation: "compact" }, 1234, "1.234K");
        resolves({ roundingPriority: "morePrecision" }, {
            minimumFractionDigits: 0, maximumFractionDigits: 3,
            minimumSignificantDigits: 1, maximumSignificantDigits: 21,
            roundingPriority: "morePrecision",
        });
        resolves({ notation: "compact" }, {
            minimumFractionDigits: 0, maximumFractionDigits: 0,
            minimumSignificantDigits: 1, maximumSignificantDigits: 2,
            roundingPriority: "morePrecision",
        });
        rejects({ roundingPriority: "both" });
        rejects({ roundingPriority: "morePrecision", maximumFractionDigits: 101 });
    "#);
}

#[test]
fn sign_display_selects_which_numbers_carry_a_sign() {
    run(r#"
        const values = [5, -5, 0, -0, 0.4, -0.4, NaN, Infinity, -Infinity];
        for (const [signDisplay, expected] of [
            ["auto", ["5", "-5", "0", "-0", "0", "-0", "NaN", "∞", "-∞"]],
            ["never", ["5", "5", "0", "0", "0", "0", "NaN", "∞", "∞"]],
            ["always", ["+5", "-5", "+0", "-0", "+0", "-0", "+NaN", "+∞", "-∞"]],
            ["exceptZero", ["+5", "-5", "0", "0", "0", "0", "NaN", "+∞", "-∞"]],
            ["negative", ["5", "-5", "0", "0", "0", "0", "NaN", "∞", "-∞"]],
        ]) {
            const options = { signDisplay, maximumFractionDigits: 0 };
            values.forEach((value, i) => check("en", options, value, expected[i]));
            const percent = { ...options, style: "percent" };
            values.forEach((value, i) => check("en", percent, value / 100, expected[i] + "%"));
            const euro = { ...options, style: "currency", currency: "EUR" };
            values.forEach((value, i) =>
                check("en", euro, value, expected[i].replace(/[^+-]/, "€$&")));
            resolves({ signDisplay }, { signDisplay });
        }
        const always = { signDisplay: "always" };
        check("en", { ...always, notation: "compact" }, 1200, "+1.2K");
        check("de", { ...always, style: "percent" }, 0.12, "+12\u00a0%");
        check("de", { ...always, style: "currency", currency: "EUR" }, 5, "+5,00\u00a0€");
        check("nl", { ...always, style: "currency", currency: "EUR" }, 5, "€\u00a0+5,00");
        check("ar-EG", always, 5, "\u061c+٥");
        for (const [locale, options, expected] of [
            ["en", {}, "plusSign:+ integer:5"],
            ["ar-EG", {}, "literal:\u061c plusSign:+ integer:٥"],
            ["en", { style: "percent" }, "plusSign:+ integer:500 percentSign:%"],
            ["nl", { style: "currency", currency: "EUR", maximumFractionDigits: 0 },
                "currency:€ literal:\u00a0 plusSign:+ integer:5"],
        ]) {
            const actual = new Intl.NumberFormat(locale, { ...always, ...options })
                .formatToParts(5).map(p => `${p.type}:${p.value}`).join(" ");
            if (actual !== expected) throw Error(actual);
        }
        rejects({ signDisplay: "positive" });
    "#);
}

#[test]
fn use_grouping_overrides_the_locale_minimum() {
    run(r#"
        // Spanish and Polish leave four digits together unless grouping is always on.
        for (const [useGrouping, en, es, pl, compact, resolved] of [
            [undefined, "1,234.5", "1234,5", "1234,5", "1234T", "auto"],
            ["auto", "1,234.5", "1234,5", "1234,5", "1234T", "auto"],
            ["true", "1,234.5", "1234,5", "1234,5", "1234T", "auto"],
            ["false", "1,234.5", "1234,5", "1234,5", "1234T", "auto"],
            [true, "1,234.5", "1.234,5", "1\u00a0234,5", "1,234T", "always"],
            ["always", "1,234.5", "1.234,5", "1\u00a0234,5", "1,234T", "always"],
            ["min2", "1234.5", "1234,5", "1234,5", "1234T", "min2"],
            [false, "1234.5", "1234,5", "1234,5", "1234T", false],
            [null, "1234.5", "1234,5", "1234,5", "1234T", false],
            ["", "1234.5", "1234,5", "1234,5", "1234T", false],
            [0, "1234.5", "1234,5", "1234,5", "1234T", false],
            [0n, "1234.5", "1234,5", "1234,5", "1234T", false],
        ]) {
            check("en", { useGrouping }, 1234.5, en);
            check("es", { useGrouping }, 1234.5, es);
            check("pl", { useGrouping }, 1234.5, pl);
            check("en", { useGrouping, notation: "compact" }, 1234e12, compact);
            check("en", { useGrouping, minimumFractionDigits: 0 }, 12345,
                resolved === false ? "12345" : "12,345");
            resolves({ useGrouping }, { useGrouping: resolved });
        }
        check("es", { useGrouping: true, style: "currency", currency: "EUR" }, 1234.5,
            "1.234,50\u00a0€");
        check("es", { useGrouping: true, style: "percent" }, 12.34, "1.234\u00a0%");
        resolves({ notation: "compact" }, { useGrouping: "min2" });
        for (const useGrouping of ["on", 1, {}]) rejects({ useGrouping });
    "#);
}

#[test]
fn plural_rules_select_after_the_digit_options() {
    run(r#"
        for (const [locale, options, value, expected] of [
            ["en", {}, 1, "one"],
            ["en", { minimumFractionDigits: 1 }, 1, "other"],
            ["en", { minimumFractionDigits: 1, trailingZeroDisplay: "stripIfInteger" }, 1, "one"],
            ["en", { minimumSignificantDigits: 2 }, 1, "other"],
            ["en", { minimumIntegerDigits: 2 }, 1, "one"],
            ["en", { maximumFractionDigits: 0 }, 1.2, "one"],
            ["en", { maximumSignificantDigits: 1 }, 1.4, "one"],
            ["en", { maximumFractionDigits: 0, roundingMode: "floor" }, 1.9, "one"],
            ["en", { maximumFractionDigits: 0, type: "ordinal" }, 2.6, "few"],
            ["pl", { minimumFractionDigits: 1 }, 2, "other"],
            ["pl", { maximumFractionDigits: 0 }, 2.4, "few"],
        ]) {
            const actual = new Intl.PluralRules(locale, options).select(value);
            if (actual !== expected)
                throw Error(`${locale} ${JSON.stringify(options)} of ${value}: ${actual}`);
        }
        for (const options of [{ maximumFractionDigits: 101 }, { minimumSignificantDigits: 0 }]) {
            let refused = false;
            try { new Intl.PluralRules("en", options); } catch (e) { refused = e instanceof RangeError; }
            if (!refused) throw Error(`${JSON.stringify(options)} is accepted`);
        }
    "#);
}
