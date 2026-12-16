import CoreGraphics
import Foundation

let args = CommandLine.arguments
guard args.count >= 4 else {
    fputs("usage: scroll x y dy [pixel|line]\n", stderr)
    exit(1)
}
guard let x = Double(args[1]), let y = Double(args[2]), let dy = Int32(args[3]) else {
    fputs("scroll coordinates were not numbers\n", stderr)
    exit(1)
}
let unit: CGScrollEventUnit = (args.count > 4 && args[4] == "line") ? .line : .pixel
let point = CGPoint(x: x, y: y)
if CGWarpMouseCursorPosition(point) != .success {
    fputs("could not move the pointer to the page\n", stderr)
    exit(1)
}
if dy == 0 {
    exit(0)
}
usleep(20000)
guard let event = CGEvent(scrollWheelEvent2Source: nil, units: unit, wheelCount: 1, wheel1: dy, wheel2: 0, wheel3: 0) else {
    fputs("could not create a scroll event\n", stderr)
    exit(1)
}
event.location = point
event.post(tap: .cghidEventTap)
