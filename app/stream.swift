import CoreGraphics
import CoreMedia
import CoreVideo
import Foundation
import ScreenCaptureKit

// Streams BGRA frames of one display sub-rectangle to stdout as raw RGBA bytes:
//   [u32 width_le][u32 height_le][width * height * 4 RGBA bytes]
// Stops cleanly on SIGINT/SIGTERM or when stdin closes.

func die(_ msg: String) -> Never {
    FileHandle.standardError.write(Data((msg + "\n").utf8))
    exit(1)
}

@available(macOS 12.3, *)
final class FrameSink: NSObject, SCStreamOutput, SCStreamDelegate, @unchecked Sendable {
    private let outFd = STDOUT_FILENO
    private let expectedW: Int
    private let expectedH: Int
    private var rgbaBuf: [UInt8]
    private var lastSample: [UInt8] = []
    private var closed = false
    private let onError: (String) -> Void

    init(width: Int, height: Int, onError: @escaping (String) -> Void) {
        self.expectedW = width
        self.expectedH = height
        self.rgbaBuf = [UInt8](repeating: 0, count: width * height * 4)
        self.onError = onError
    }

    func markClosed() {
        closed = true
    }

    func stream(_ stream: SCStream, didStopWithError error: Error) {
        if !closed {
            onError(error.localizedDescription)
        }
    }

    func stream(_ stream: SCStream, didOutputSampleBuffer sampleBuffer: CMSampleBuffer, of type: SCStreamOutputType) {
        guard !closed, type == .screen else { return }
        guard let attachments = CMSampleBufferGetSampleAttachmentsArray(sampleBuffer, createIfNecessary: false) as? [[SCStreamFrameInfo: Any]],
              let statusRaw = attachments.first?[.status] as? Int,
              let status = SCFrameStatus(rawValue: statusRaw),
              status == .complete
        else {
            return
        }
        guard let pixelBuf = CMSampleBufferGetImageBuffer(sampleBuffer) else { return }

        let w = min(CVPixelBufferGetWidth(pixelBuf), expectedW)
        let h = min(CVPixelBufferGetHeight(pixelBuf), expectedH)
        guard w > 0, h > 0 else { return }

        CVPixelBufferLockBaseAddress(pixelBuf, .readOnly)
        defer { CVPixelBufferUnlockBaseAddress(pixelBuf, .readOnly) }
        guard let base = CVPixelBufferGetBaseAddress(pixelBuf) else { return }
        let bpr = CVPixelBufferGetBytesPerRow(pixelBuf)
        let src = base.assumingMemoryBound(to: UInt8.self)

        // Quick coarse check to skip frames that are visually identical (e.g. compositor repaint).
        let stepY = max(h / 48, 1)
        let stepX = max(w / 48, 1)
        var sample: [UInt8] = []
        sample.reserveCapacity(48 * 48 * 3)
        var diffSum = 0
        var idx = 0
        var y = 0
        while y < h {
            let row = src.advanced(by: y * bpr)
            var x = 0
            while x < w {
                let p = x * 4
                let b = row[p]
                let g = row[p + 1]
                let r = row[p + 2]
                if idx + 2 < lastSample.count {
                    diffSum += abs(Int(r) - Int(lastSample[idx]))
                    diffSum += abs(Int(g) - Int(lastSample[idx + 1]))
                    diffSum += abs(Int(b) - Int(lastSample[idx + 2]))
                }
                sample.append(r)
                sample.append(g)
                sample.append(b)
                idx += 3
                x += stepX
            }
            y += stepY
        }
        if !lastSample.isEmpty && lastSample.count == sample.count {
            let avg = Double(diffSum) / Double(max(sample.count, 1))
            if avg < 0.25 {
                return
            }
        }
        lastSample = sample

        // Convert BGRA -> RGBA and drop row padding.
        let outBytes = w * h * 4
        if rgbaBuf.count < outBytes {
            rgbaBuf = [UInt8](repeating: 0, count: outBytes)
        }
        rgbaBuf.withUnsafeMutableBufferPointer { dstPtr in
            guard let dst = dstPtr.baseAddress else { return }
            for rowIdx in 0..<h {
                let sRow = src.advanced(by: rowIdx * bpr)
                let dRow = dst.advanced(by: rowIdx * w * 4)
                var x = 0
                while x < w * 4 {
                    dRow[x] = sRow[x + 2]
                    dRow[x + 1] = sRow[x + 1]
                    dRow[x + 2] = sRow[x]
                    dRow[x + 3] = 255
                    x += 4
                }
            }
        }

        var header = [UInt32(w).littleEndian, UInt32(h).littleEndian]
        let okHeader = header.withUnsafeBytes { writeAll($0.baseAddress!, 8) }
        if !okHeader {
            closed = true
            return
        }
        let okBody = rgbaBuf.withUnsafeBytes { writeAll($0.baseAddress!, outBytes) }
        if !okBody {
            closed = true
        }
    }

    private func writeAll(_ ptr: UnsafeRawPointer, _ count: Int) -> Bool {
        var offset = 0
        while offset < count {
            let n = write(outFd, ptr.advanced(by: offset), count - offset)
            if n <= 0 {
                if errno == EINTR { continue }
                return false
            }
            offset += n
        }
        return true
    }
}

signal(SIGPIPE, SIG_IGN)

let args = CommandLine.arguments
if args.count != 9 {
    die("usage: stream <display_index> <x> <y> <w> <h> <out_w> <out_h> <exclude_pid>")
}
guard let displayIndex = Int(args[1]), displayIndex >= 1,
      let rx = Double(args[2]),
      let ry = Double(args[3]),
      let rw = Double(args[4]), rw > 1,
      let rh = Double(args[5]), rh > 1,
      let outW = Int(args[6]), outW > 0,
      let outH = Int(args[7]), outH > 0,
      let excludePid = Int32(args[8])
else {
    die("invalid arguments")
}

guard #available(macOS 12.3, *) else {
    die("ScreenCaptureKit requires macOS 12.3 or later")
}

// Match the 1-based display index from displays.swift.
var ids = [CGDirectDisplayID](repeating: 0, count: 16)
var idCount: UInt32 = 0
var targetId: CGDirectDisplayID? = nil
if CGGetActiveDisplayList(16, &ids, &idCount) == .success, displayIndex <= Int(idCount) {
    targetId = ids[displayIndex - 1]
}

let stopSem = DispatchSemaphore(value: 0)
let stopOnce = NSLock()
var stopped = false
func triggerStop(_ err: String? = nil) {
    stopOnce.lock()
    let already = stopped
    stopped = true
    stopOnce.unlock()
    if !already {
        if let err = err {
            FileHandle.standardError.write(Data((err + "\n").utf8))
        }
        stopSem.signal()
    }
}

// Exit when stdin closes (parent dropped pipe or asked us to stop).
DispatchQueue.global(qos: .utility).async {
    var byte: UInt8 = 0
    while true {
        let n = read(STDIN_FILENO, &byte, 1)
        if n <= 0 {
            if n < 0 && errno == EINTR { continue }
            // Brief grace period so any in-flight final frame flushes when the user clicks Done.
            Thread.sleep(forTimeInterval: 0.06)
            triggerStop()
            break
        }
    }
}

signal(SIGINT, SIG_IGN)
signal(SIGTERM, SIG_IGN)
let sigInt = DispatchSource.makeSignalSource(signal: SIGINT, queue: .global())
sigInt.setEventHandler { triggerStop() }
sigInt.resume()
let sigTerm = DispatchSource.makeSignalSource(signal: SIGTERM, queue: .global())
sigTerm.setEventHandler { triggerStop() }
sigTerm.resume()

var activeStream: SCStream? = nil
let sink = FrameSink(width: outW, height: outH) { err in
    triggerStop(err)
}

let _ = Task {
    do {
        let content = try await SCShareableContent.excludingDesktopWindows(false, onScreenWindowsOnly: true)
        let display: SCDisplay
        if let tid = targetId, let found = content.displays.first(where: { $0.displayID == tid }) {
            display = found
        } else if let first = content.displays.first {
            display = first
        } else {
            triggerStop("no display found")
            return
        }

        let excludedApps = content.applications.filter { $0.processID == excludePid }
        let filter = SCContentFilter(display: display, excludingApplications: excludedApps, exceptingWindows: [])

        let cfg = SCStreamConfiguration()
        let dw = Double(display.width)
        let dh = Double(display.height)
        let cx = max(0.0, min(rx, dw - 1.0))
        let cy = max(0.0, min(ry, dh - 1.0))
        let cw = max(1.0, min(rw, dw - cx))
        let ch = max(1.0, min(rh, dh - cy))
        cfg.sourceRect = CGRect(x: cx, y: cy, width: cw, height: ch)
        cfg.width = outW
        cfg.height = outH
        cfg.scalesToFit = true
        cfg.pixelFormat = kCVPixelFormatType_32BGRA
        cfg.showsCursor = false
        cfg.minimumFrameInterval = CMTime(value: 1, timescale: 20)
        cfg.queueDepth = 4

        let stream = SCStream(filter: filter, configuration: cfg, delegate: sink)
        let q = DispatchQueue(label: "snapo.scroll.stream", qos: .userInteractive)
        try stream.addStreamOutput(sink, type: .screen, sampleHandlerQueue: q)
        try await stream.startCapture()
        activeStream = stream
    } catch {
        triggerStop(error.localizedDescription)
    }
}

stopSem.wait()
sink.markClosed()
if let stream = activeStream {
    let done = DispatchSemaphore(value: 0)
    let _ = Task {
        try? await stream.stopCapture()
        done.signal()
    }
    _ = done.wait(timeout: .now() + 0.3)
}
