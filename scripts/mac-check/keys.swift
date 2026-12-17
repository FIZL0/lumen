// Posts key presses on the Mac as if typed on its keyboard, for scripts/mac-check.sh.
// They enter at the HID event tap, so they pass through every session event tap (lumen's input grab
// included) and macOS's own shortcuts (Cmd+Tab) exactly as real key presses do.
//
// Usage: keys STEP...   (run over ssh; the ssh server needs the Accessibility permission)
//   down:CODE   press the key with macOS virtual key code CODE (decimal) and keep it down
//   up:CODE     release it
//   tap:CODE    press and release
//   type:TEXT   type TEXT as Unicode, one key press per character
//   wait:MS     wait MS milliseconds
// Modifier keys held with down: stay in the flags of the keys that follow, as on a real keyboard.
import CoreGraphics
import Foundation

let modifierFlags: [CGKeyCode: CGEventFlags] = [
    55: .maskCommand, 54: .maskCommand,
    56: .maskShift, 60: .maskShift,
    58: .maskAlternate, 61: .maskAlternate,
    59: .maskControl, 62: .maskControl,
]
var held: CGEventFlags = []
let source = CGEventSource(stateID: .hidSystemState)

func post(_ code: CGKeyCode, down: Bool) {
    if let flag = modifierFlags[code] {
        if down { held.insert(flag) } else { held.remove(flag) }
    }
    guard let event = CGEvent(keyboardEventSource: source, virtualKey: code, keyDown: down) else {
        FileHandle.standardError.write("keys: could not make the event for key \(code)\n".data(using: .utf8)!)
        exit(1)
    }
    event.flags = held
    event.post(tap: .cghidEventTap)
    usleep(40_000)
}

func code(_ text: Substring) -> CGKeyCode {
    guard let n = UInt16(text) else {
        FileHandle.standardError.write("keys: not a key code: \(text)\n".data(using: .utf8)!)
        exit(2)
    }
    return n
}

for step in CommandLine.arguments.dropFirst() {
    let parts = step.split(separator: ":", maxSplits: 1)
    guard parts.count == 2 else {
        FileHandle.standardError.write("keys: bad step \(step)\n".data(using: .utf8)!)
        exit(2)
    }
    switch parts[0] {
    case "down": post(code(parts[1]), down: true)
    case "up": post(code(parts[1]), down: false)
    case "tap":
        post(code(parts[1]), down: true)
        post(code(parts[1]), down: false)
    case "type":
        for ch in parts[1] {
            let units = Array(String(ch).utf16)
            for down in [true, false] {
                guard let e = CGEvent(keyboardEventSource: source, virtualKey: 0, keyDown: down) else { exit(1) }
                e.keyboardSetUnicodeString(stringLength: units.count, unicodeString: units)
                e.post(tap: .cghidEventTap)
                usleep(40_000)
            }
        }
    case "wait": usleep(UInt32(code(parts[1])) * 1000)
    default:
        FileHandle.standardError.write("keys: bad step \(step)\n".data(using: .utf8)!)
        exit(2)
    }
}
