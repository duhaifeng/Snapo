import Foundation
import CoreGraphics

func post(_ type: CGEventType, _ x: Double, _ y: Double, _ button: CGMouseButton = .left, flags: CGEventFlags = []) {
    let e = CGEvent(mouseEventSource: nil, mouseType: type, mouseCursorPosition: CGPoint(x: x, y: y), mouseButton: button)
    e?.flags = flags
    e?.post(tap: .cghidEventTap)
    usleep(15000)
}
let a = CommandLine.arguments
guard a.count >= 3 else { print("usage: mouse click|move|dblclick|rclick x y | drag x1 y1 x2 y2 | key code [shift|cmd] | type text | scroll dy"); exit(1) }
let cmd = a[1]
func d(_ i: Int) -> Double { Double(a[i])! }
switch cmd {
case "move": post(.mouseMoved, d(2), d(3))
case "click":
    post(.mouseMoved, d(2), d(3)); post(.leftMouseDown, d(2), d(3)); post(.leftMouseUp, d(2), d(3))
case "dblclick":
    post(.mouseMoved, d(2), d(3))
    for n in 1...2 {
        let dn = CGEvent(mouseEventSource: nil, mouseType: .leftMouseDown, mouseCursorPosition: CGPoint(x: d(2), y: d(3)), mouseButton: .left)
        dn?.setIntegerValueField(.mouseEventClickState, value: Int64(n)); dn?.post(tap: .cghidEventTap)
        let up = CGEvent(mouseEventSource: nil, mouseType: .leftMouseUp, mouseCursorPosition: CGPoint(x: d(2), y: d(3)), mouseButton: .left)
        up?.setIntegerValueField(.mouseEventClickState, value: Int64(n)); up?.post(tap: .cghidEventTap)
        usleep(40000)
    }
case "rclick":
    post(.mouseMoved, d(2), d(3)); post(.rightMouseDown, d(2), d(3), .right); post(.rightMouseUp, d(2), d(3), .right)
case "drag":
    let x1 = d(2), y1 = d(3), x2 = d(4), y2 = d(5)
    post(.mouseMoved, x1, y1); post(.leftMouseDown, x1, y1)
    let steps = Int(ProcessInfo.processInfo.environment["STEPS"] ?? "24") ?? 24
    for i in 1...steps { let t = Double(i)/Double(steps); post(.leftMouseDragged, x1+(x2-x1)*t, y1+(y2-y1)*t); usleep(UInt32(ProcessInfo.processInfo.environment["STEP_US"] ?? "0") ?? 0) }
    post(.leftMouseUp, x2, y2)
case "scroll":
    let e = CGEvent(scrollWheelEvent2Source: nil, units: .pixel, wheelCount: 1, wheel1: Int32(d(2)), wheel2: 0, wheel3: 0)
    e?.post(tap: .cghidEventTap)
case "key":
    let code = CGKeyCode(Int(a[2])!)
    let mods: [(String, CGKeyCode, CGEventFlags)] = [("cmd",55,.maskCommand),("shift",56,.maskShift),("alt",58,.maskAlternate),("ctrl",59,.maskControl)]
    var f: CGEventFlags = []
    var held: [(CGKeyCode, CGEventFlags)] = []
    if a.count > 3 { for m in a[3...] { if let t = mods.first(where: { $0.0 == m }) { f.insert(t.2); held.append((t.1, f))
        let e = CGEvent(keyboardEventSource: nil, virtualKey: t.1, keyDown: true); e?.type = .flagsChanged; e?.flags = f; e?.post(tap: .cghidEventTap); usleep(20000) } } }
    let dn = CGEvent(keyboardEventSource: nil, virtualKey: code, keyDown: true); dn?.flags = f; dn?.post(tap: .cghidEventTap); usleep(30000)
    let up = CGEvent(keyboardEventSource: nil, virtualKey: code, keyDown: false); up?.flags = f; up?.post(tap: .cghidEventTap); usleep(20000)
    for (k, _) in held.reversed() { f = []; let e = CGEvent(keyboardEventSource: nil, virtualKey: k, keyDown: false); e?.type = .flagsChanged; e?.flags = f; e?.post(tap: .cghidEventTap); usleep(20000) }
case "type":
    for ch in a[2].utf16 {
        var c = ch
        let dn = CGEvent(keyboardEventSource: nil, virtualKey: 0, keyDown: true); dn?.keyboardSetUnicodeString(stringLength: 1, unicodeString: &c); dn?.post(tap: .cghidEventTap)
        let up = CGEvent(keyboardEventSource: nil, virtualKey: 0, keyDown: false); up?.keyboardSetUnicodeString(stringLength: 1, unicodeString: &c); up?.post(tap: .cghidEventTap)
        usleep(20000)
    }
default: print("unknown")
}
