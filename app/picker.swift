import CoreGraphics
import Foundation
import ImageIO
import ScreenCaptureKit
import UniformTypeIdentifiers

// Lists the on-screen windows, then the editor shows them in a grid at once.
// Poll returns 1 while the list is being taken, 2 when manifest.txt is ready, 4 on failure.
// Thumbnails are taken afterwards, side by side, and appear in the folder one by one;
// a file named "done" is written when the last one is finished.

private enum Phase {
    static let idle = 0
    static let running = 1
    static let ok = 2
    static let cancel = 3
    static let failed = 4
}

private let gate = NSLock()
private var phase = Phase.idle
private var generation = 0
private var errorText = ""

private func writePNG(_ image: CGImage, to path: String) -> Bool {
    let url = URL(fileURLWithPath: path)
    guard let dest = CGImageDestinationCreateWithURL(url as CFURL, UTType.png.identifier as CFString, 1, nil) else {
        return false
    }
    CGImageDestinationAddImage(dest, image, nil)
    return CGImageDestinationFinalize(dest)
}

private func clean(_ text: String) -> String {
    text.replacingOccurrences(of: "\t", with: " ")
        .replacingOccurrences(of: "\n", with: " ")
        .replacingOccurrences(of: "\r", with: " ")
}

private func current(_ token: Int) -> Bool {
    gate.lock()
    let ok = token == generation
    gate.unlock()
    return ok
}

private func finish(token: Int, next: Int, message: String) {
    gate.lock()
    if phase == Phase.running && token == generation {
        phase = next
        errorText = message
    }
    gate.unlock()
}

@available(macOS 14.0, *)
private func wanted(_ window: SCWindow, me: Int32) -> Bool {
    let frame = window.frame
    if frame.width < 80 || frame.height < 80 { return false }
    let owner = window.owningApplication?.applicationName ?? ""
    let pid = window.owningApplication?.processID ?? 0
    if pid == me || owner == "Dock" || owner == "Window Server" || owner == "Control Center" || owner == "Notification Center" {
        return false
    }
    if owner.isEmpty && (window.title ?? "").isEmpty { return false }
    return true
}

@available(macOS 14.0, *)
private func captureThumb(_ window: SCWindow, token: Int, dir: String, done: @escaping () -> Void) {
    guard current(token) else { return done() }
    let frame = window.frame
    let config = SCStreamConfiguration()
    let maxW: CGFloat = 480
    config.width = Int(maxW)
    config.height = max(Int((frame.height * maxW / max(frame.width, 1)).rounded()), 1)
    config.showsCursor = false
    config.ignoreShadowsSingleWindow = true
    config.ignoreGlobalClipSingleWindow = true
    config.includeChildWindows = true
    let filter = SCContentFilter(desktopIndependentWindow: window)
    let folder = URL(fileURLWithPath: dir)
    SCScreenshotManager.captureImage(contentFilter: filter, configuration: config) { image, _ in
        // Written under another name first, so the editor never reads half a file.
        let part = folder.appendingPathComponent("\(window.windowID).part").path
        if current(token), let image, writePNG(image, to: part) {
            try? FileManager.default.moveItem(atPath: part, toPath: folder.appendingPathComponent("\(window.windowID).png").path)
        }
        done()
    }
}

@_cdecl("snapo_window_gallery_start")
public func snapo_window_gallery_start(_ pid: Int32, _ dir: UnsafePointer<CChar>?) -> Int32 {
    guard let dir else { return 1 }
    let folder = String(cString: dir)
    gate.lock()
    if phase == Phase.running {
        gate.unlock()
        return 2
    }
    generation += 1
    let token = generation
    phase = Phase.running
    errorText = ""
    gate.unlock()

    guard #available(macOS 14.0, *) else {
        finish(token: token, next: Phase.failed, message: "window capture needs macOS 14")
        return 0
    }
    SCShareableContent.getExcludingDesktopWindows(true, onScreenWindowsOnly: true) { content, error in
        if let error {
            finish(token: token, next: Phase.failed, message: error.localizedDescription)
            return
        }
        // Every window is listed, even one whose picture cannot be taken.
        let windows = (content?.windows ?? []).filter { wanted($0, me: pid) }
        let lines = windows.map { w in
            "\(w.windowID)\t\(clean(w.owningApplication?.applicationName ?? ""))\t\(clean(w.title ?? ""))\t\(w.windowID).png"
        }
        try? lines.joined(separator: "\n").write(to: URL(fileURLWithPath: folder).appendingPathComponent("manifest.txt"), atomically: true, encoding: .utf8)
        finish(token: token, next: Phase.ok, message: "")
        // Thumbnails, six at a time, front windows first.
        let slots = DispatchSemaphore(value: 6)
        let all = DispatchGroup()
        DispatchQueue.global(qos: .userInitiated).async {
            for window in windows {
                slots.wait()
                all.enter()
                captureThumb(window, token: token, dir: folder) {
                    slots.signal()
                    all.leave()
                }
            }
            all.wait()
            if current(token) {
                try? "".write(to: URL(fileURLWithPath: folder).appendingPathComponent("done"), atomically: true, encoding: .utf8)
            }
        }
    }
    return 0
}

@_cdecl("snapo_window_gallery_poll")
public func snapo_window_gallery_poll(_ errorOut: UnsafeMutablePointer<CChar>?, _ errorCap: Int32) -> Int32 {
    gate.lock()
    let current = phase
    let message = errorText
    if current == Phase.ok || current == Phase.cancel || current == Phase.failed {
        phase = Phase.idle
    }
    gate.unlock()
    if current == Phase.failed, let errorOut, errorCap > 1 {
        let limit = Int(errorCap) - 1
        var count = 0
        for byte in message.utf8 {
            if count >= limit { break }
            errorOut[count] = CChar(bitPattern: byte)
            count += 1
        }
        errorOut[count] = 0
    }
    return Int32(current)
}

@_cdecl("snapo_window_gallery_cancel")
public func snapo_window_gallery_cancel() {
    gate.lock()
    generation += 1
    phase = Phase.idle
    gate.unlock()
}
