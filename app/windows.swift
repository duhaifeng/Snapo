import CoreGraphics
import Foundation

// On-screen app windows, front to back, as "x y w h owner" in global display points.
// argv[1] is the pid to leave out (Snapo itself).
let me = CommandLine.arguments.count > 1 ? Int(CommandLine.arguments[1]) ?? 0 : 0
let opts: CGWindowListOption = [.optionOnScreenOnly, .excludeDesktopElements]
guard let list = CGWindowListCopyWindowInfo(opts, kCGNullWindowID) as? [[String: Any]] else {
    exit(0)
}
for w in list {
    guard (w[kCGWindowLayer as String] as? Int) == 0,
          (w[kCGWindowAlpha as String] as? Double ?? 1) > 0,
          (w[kCGWindowOwnerPID as String] as? Int) != me,
          let dict = w[kCGWindowBounds as String] as? NSDictionary,
          let b = CGRect(dictionaryRepresentation: dict as CFDictionary) else { continue }
    let owner = w[kCGWindowOwnerName as String] as? String ?? ""
    if owner == "Window Server" || owner == "Dock" || b.width < 40 || b.height < 40 { continue }
    print("\(b.origin.x) \(b.origin.y) \(b.size.width) \(b.size.height) \(owner)")
}
