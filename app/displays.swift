import CoreGraphics

var ids = [CGDirectDisplayID](repeating: 0, count: 16)
var count: UInt32 = 0
if CGGetActiveDisplayList(16, &ids, &count) != .success {
    exit(0)
}
for i in 0..<Int(count) {
    let id = ids[i]
    let b = CGDisplayBounds(id)
    let pw = CGDisplayPixelsWide(id)
    let ph = CGDisplayPixelsHigh(id)
    print("\(i + 1) \(b.origin.x) \(b.origin.y) \(b.size.width) \(b.size.height) \(pw) \(ph)")
}
