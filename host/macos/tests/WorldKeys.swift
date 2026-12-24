import AppKit

func key(_ type: NSEvent.EventType, _ code: UInt16, _ flags: UInt = 0, _ chars: String = "")
  -> NSEvent
{
  NSEvent.keyEvent(
    with: type, location: .zero, modifierFlags: NSEvent.ModifierFlags(rawValue: flags),
    timestamp: 0, windowNumber: 0, context: nil, characters: chars,
    charactersIgnoringModifiers: chars, isARepeat: false, keyCode: code)!
}

let shift = NSEvent.ModifierFlags.shift.rawValue
let command = NSEvent.ModifierFlags.command.rawValue
let caps = NSEvent.ModifierFlags.capsLock.rawValue
let cases: [(NSEvent, String?, Bool)] = [
  (key(.flagsChanged, 56, shift | 0x2), "ShiftLeft", true),
  (key(.flagsChanged, 60, shift | 0x2 | 0x4), "ShiftRight", true),
  (key(.flagsChanged, 56, shift | 0x4), "ShiftLeft", false),
  (key(.flagsChanged, 54, command | 0x10), "MetaRight", true),
  (key(.flagsChanged, 59, 0), "ControlLeft", false),
  (key(.flagsChanged, 57, caps), "CapsLock", true),
  (key(.flagsChanged, 57, 0), "CapsLock", false),
  (key(.flagsChanged, 63, 0), nil, false),
  (key(.keyDown, 83, 0, "1"), "Numpad1", true),
  (key(.keyDown, 69, 0, "+"), "NumpadAdd", true),
  (key(.keyDown, 10, 0, "§"), "IntlBackslash", true),
  (key(.keyDown, 107, 0, "\u{F711}"), "F14", true),
  (key(.keyDown, 18, 0, "1"), "Digit1", true),
  (key(.keyDown, 14, 0, "e"), "KeyE", true),
]
for (event, code, down) in cases {
  let got = MacWorldView.worldKey(event, down: true)
  guard got?.0 == code, code == nil || got?.1 == down else {
    print("key \(event.keyCode): \(String(describing: got))")
    exit(1)
  }
}
print("world-keys-ok")
