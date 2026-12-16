import ApplicationServices

// Read this process's own window once so AccessKit replaces its empty
// placeholder with the real controls before anyone else asks.
let pid = pid_t(CommandLine.arguments[1])!
let app = AXUIElementCreateApplication(pid)
func copy(_ element: AXUIElement, _ name: String) -> CFTypeRef? {
    var value: CFTypeRef?
    AXUIElementCopyAttributeValue(element, name as CFString, &value)
    return value
}
guard let windows = copy(app, kAXWindowsAttribute as String) as? [AXUIElement], let window = windows.first else {
    exit(0)
}
guard let children = copy(window, kAXChildrenAttribute as String) as? [AXUIElement] else {
    exit(0)
}
for child in children {
    _ = copy(child, kAXChildrenAttribute as String)
}
