use exact_js_admit::*;

fn admit(src: &str, origin: ModuleOrigin) -> AdmissionReport {
    admit_source(src, origin, GrantedCapabilities::default())
}

fn refuses_eval(src: &str) {
    for origin in [ModuleOrigin::AppAuthored, ModuleOrigin::NodeModules] {
        let report = admit(src, origin);
        assert!(
            report.findings.iter().any(|f| f.symbol == "eval"),
            "{origin:?} hides eval in {src}: {report:?}"
        );
    }
}

#[test]
fn a_private_name_spelled_as_a_keyword_is_an_operand() {
    for name in ["return", "typeof", "in", "void", "delete", "case"] {
        refuses_eval(&format!(
            "class A {{ #{name} = 4; m() {{ return this.#{name} / eval(\"2\") / 1; }} }}"
        ));
        refuses_eval(&format!(
            "class A {{ #{name} = 4; m() {{ return this.#{name}++ / eval(\"2\") / 1; }} }}"
        ));
    }
    for name in ["if", "while", "for", "with"] {
        refuses_eval(&format!(
            "class A {{ #{name}() {{ return 1; }} m() {{ return this.#{name}(1) / eval(\"2\") / 1; }} }}"
        ));
    }
    refuses_eval("class A { #x = 4; m() { return this.#x / eval(\"2\") / 1; } }");
    for origin in [ModuleOrigin::AppAuthored, ModuleOrigin::NodeModules] {
        let report = admit(
            "export class A { #return = 4; m() { return this.#return / 2; } }",
            origin,
        );
        assert!(report.passed(), "{origin:?}: {report:?}");
    }
}
