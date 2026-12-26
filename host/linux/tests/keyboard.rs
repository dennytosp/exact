//! Text entry on a keypad, through the system's keyboard (LLP 1231 D8).
mod support;
use exact_linux::{Direction, Host, Key, Keys, Typed};
use std::cell::RefCell;
use std::rc::Rc;
use support::{KEYPAD, SMALL};

const PAGE: &str = r#"component App
  state address = ""
  action edit(v: string)
    address = v
  view
    column gap=4 padding=8
      input value=address input=edit aria-label="Address" placeholder="Host" testId="field"
      text address testId="shown"
"#;

/// A keyboard that records what it was asked and keeps the text to give.
#[derive(Default)]
struct Asked {
    titles: Vec<(String, String)>,
    typed: Option<Typed>,
}

fn boot() -> (Host, Rc<RefCell<Asked>>) {
    boot_page(PAGE)
}

fn boot_page(page: &str) -> (Host, Rc<RefCell<Asked>>) {
    let plan = contract::compile(page).unwrap_or_else(|e| panic!("{e:?}"));
    let mut host: Host = Host::boot(plan, "/", (), (), SMALL).unwrap();
    host.keys_are(Keys::Keypad(KEYPAD));
    let asked = Rc::new(RefCell::new(Asked::default()));
    let record = asked.clone();
    host.keyboard_with(Box::new(move |title, text, typed| {
        let mut asked = record.borrow_mut();
        asked.titles.push((title.to_string(), text.to_string()));
        asked.typed = Some(typed);
    }));
    host.frame().unwrap();
    host.key(Key::Arrow(Direction::Down)).unwrap();
    host.frame().unwrap();
    assert_eq!(host.focus(), host.find("field"));
    (host, asked)
}

/// Put the keyboard away with `text`, from another thread, and show what follows.
fn put_away(host: &mut Host, asked: &Rc<RefCell<Asked>>, text: Option<&'static str>) {
    let typed = asked.borrow_mut().typed.take().unwrap();
    let worker = move || typed.give(text.map(str::to_string));
    std::thread::spawn(worker).join().unwrap();
    host.settle().unwrap();
    host.frame().unwrap();
}

#[test]
fn ok_on_a_field_asks_the_keyboard_and_types_what_it_gives() {
    let (mut host, asked) = boot();
    host.key(Key::Ok).unwrap();
    assert_eq!(
        asked.borrow().titles,
        [("Address".to_string(), String::new())]
    );
    host.key(Key::Ok).unwrap();
    assert_eq!(
        asked.borrow().titles.len(),
        1,
        "the keyboard is up: it is not asked again"
    );
    put_away(&mut host, &asked, Some("192.0.2.1"));
    assert_eq!(
        host.text("shown").as_deref(),
        Some("192.0.2.1"),
        "the page's handler ran"
    );
    host.key(Key::Ok).unwrap();
    let again = asked.borrow().titles[1].clone();
    assert_eq!(
        again,
        ("Address".to_string(), "192.0.2.1".to_string()),
        "it opens on the field's text"
    );
}

#[test]
fn a_keyboard_put_away_with_nothing_types_nothing() {
    let (mut host, asked) = boot();
    host.key(Key::Ok).unwrap();
    put_away(&mut host, &asked, None);
    assert_eq!(host.text("shown").unwrap_or_default(), "");
    host.key(Key::Ok).unwrap();
    drop(asked.borrow_mut().typed.take());
    host.settle().unwrap();
    host.key(Key::Ok).unwrap();
    assert_eq!(
        asked.borrow().titles.len(),
        3,
        "a keyboard that was dropped is put away too"
    );
}

#[test]
fn with_no_keyboard_ok_on_a_field_does_nothing() {
    let plan = contract::compile(PAGE).unwrap();
    let mut host: Host = Host::boot(plan, "/", (), (), SMALL).unwrap();
    host.keys_are(Keys::Keypad(KEYPAD));
    host.frame().unwrap();
    host.key(Key::Arrow(Direction::Down)).unwrap();
    host.key(Key::Ok).unwrap();
    assert_eq!(host.text("shown").unwrap_or_default(), "");
}

/// What the keyboard inserted is cut to the field's `maxlength`, counted in UTF-16 units.
/// A longer text that the app set can be shortened and takes no more.
#[test]
fn the_keyboards_text_keeps_the_fields_maxlength() {
    let limited = |value: &str| {
        PAGE.replace("address = \"\"", &format!("address = \"{value}\""))
            .replace("input=edit", "input=edit maxlength=4")
    };
    for (value, given, kept) in [
        ("", "abcdef", "abcd"),
        ("", "abc\u{1f98a}", "abc"),
        ("ad", "abbbd", "abbd"),
        ("abcdefgh", "abcdefg", "abcdefg"),
        ("abcdefgh", "abcdefghi", "abcdefgh"),
    ] {
        let (mut host, asked) = boot_page(&limited(value));
        host.key(Key::Ok).unwrap();
        put_away(&mut host, &asked, Some(given));
        assert_eq!(host.text("shown").as_deref(), Some(kept), "{given}");
        assert_eq!(host.field_text(host.find("field").unwrap()), kept);
    }
}
