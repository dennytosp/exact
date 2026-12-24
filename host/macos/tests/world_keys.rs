//! AppKit modifier and keypad keys reach an embedded world by their W3C codes.
#![cfg(target_os = "macos")]
use std::{fs, path::Path, process::Command};

fn between<'a>(source: &'a str, start: &str, end: &str) -> &'a str {
    let from = source.find(start).unwrap();
    &source[from..from + source[from..].find(end).unwrap()]
}

fn run(input: &str, world: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = tempfile::tempdir().unwrap();
    let table = between(input, "private let macKeyCodeTable", "\nextension NSWindow");
    let keys = between(world, "  static func worldKey", "\n  func drainOutputs");
    let lib = dir.path().join("Keys.swift");
    fs::write(
        &lib,
        format!("import AppKit\n{table}\nenum MacWorldView {{\n{keys}}}\n"),
    )
    .unwrap();
    let main = dir.path().join("main.swift");
    fs::copy(root.join("tests/WorldKeys.swift"), &main).unwrap();
    let binary = dir.path().join("keys");
    let status = Command::new("xcrun")
        .args(["swiftc", "-swift-version", "5"])
        .args([&lib, &main])
        .arg("-o")
        .arg(&binary)
        .status()
        .unwrap();
    assert!(status.success());
    let out = Command::new(binary).output().unwrap();
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn seeded_world_keys_name_modifiers_and_the_keypad() {
    let input = include_str!("../swift/Input.swift");
    let world = include_str!("../swift/WorldView.swift");
    assert!(run(input, world).contains("world-keys-ok"));
    for (from, to, failure) in [
        ("\"Numpad\\(i)\"", "\"Digit\\(i)\"", "key 83"),
        ("flags.rawValue & bit != 0", "true", "key 56"),
        ("flags.contains(.capsLock)", "true", "key 57"),
    ] {
        let seeded = input.replace(from, to);
        let seeded_world = world.replace(from, to);
        assert!(seeded != input || seeded_world != world, "{from}");
        assert!(run(&seeded, &seeded_world).contains(failure), "{from}");
    }
}
