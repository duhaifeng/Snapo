import AVFoundation
import AppKit
import CoreMedia

let args = CommandLine.arguments
guard args.count >= 2 else {
    fputs("usage: media info|frame|thumbs|samples|join|export|serve\n", stderr)
    exit(1)
}

func loadAsset(_ path: String) -> AVURLAsset {
    let item = AVURLAsset(url: URL(fileURLWithPath: path))
    let wait = DispatchSemaphore(value: 0)
    item.loadValuesAsynchronously(forKeys: ["duration", "tracks"]) { wait.signal() }
    wait.wait()
    return item
}

func fourcc(_ desc: CMFormatDescription) -> String {
    let sub = CMFormatDescriptionGetMediaSubType(desc)
    var chars = [UInt8](repeating: 0, count: 4)
    chars[0] = UInt8((sub >> 24) & 0xff)
    chars[1] = UInt8((sub >> 16) & 0xff)
    chars[2] = UInt8((sub >> 8) & 0xff)
    chars[3] = UInt8(sub & 0xff)
    return String(bytes: chars, encoding: .ascii) ?? "unknown"
}

func writePNG(_ image: CGImage, _ path: String) throws {
    let rep = NSBitmapImageRep(cgImage: image)
    guard let data = rep.representation(using: .png, properties: [:]) else {
        throw NSError(domain: "media", code: 1, userInfo: [NSLocalizedDescriptionKey: "could not encode the frame"])
    }
    try data.write(to: URL(fileURLWithPath: path))
}

func frameAt(_ item: AVAsset, _ seconds: Double, _ path: String, _ maxW: Int) throws {
    let gen = AVAssetImageGenerator(asset: item)
    gen.appliesPreferredTrackTransform = true
    gen.requestedTimeToleranceBefore = CMTime(seconds: 0.05, preferredTimescale: 600)
    gen.requestedTimeToleranceAfter = CMTime(seconds: 0.05, preferredTimescale: 600)
    if maxW > 0, let track = item.tracks(withMediaType: .video).first {
        let box = track.naturalSize.applying(track.preferredTransform)
        let w = abs(box.width)
        if w > CGFloat(maxW) {
            let scale = CGFloat(maxW) / w
            gen.maximumSize = CGSize(width: CGFloat(maxW), height: abs(box.height) * scale)
        }
    }
    let image = try gen.copyCGImage(at: CMTime(seconds: max(0, seconds), preferredTimescale: 600), actualTime: nil)
    try writePNG(image, path)
}

func preset(_ name: String) -> String {
    switch name {
    case "low": return AVAssetExportPresetLowQuality
    case "medium": return AVAssetExportPresetMediumQuality
    default: return AVAssetExportPresetHighestQuality
    }
}

func exportComposition(_ comp: AVMutableComposition, _ outPath: String, _ presetName: String, _ fileType: AVFileType, _ retry: Bool) {
    let url = URL(fileURLWithPath: outPath)
    try? FileManager.default.removeItem(at: url)
    guard let exp = AVAssetExportSession(asset: comp, presetName: presetName) else {
        fputs("could not open an export session\n", stderr)
        exit(1)
    }
    exp.outputURL = url
    exp.outputFileType = fileType
    exp.exportAsynchronously {}
    let started = Date()
    while exp.status == .waiting || exp.status == .exporting || exp.status == .unknown {
        if Date().timeIntervalSince(started) > 120 { break }
        print(String(format: "progress %.3f", exp.progress))
        fflush(stdout)
        RunLoop.current.run(until: Date().addingTimeInterval(0.12))
    }
    if exp.status != .completed {
        if retry && presetName == AVAssetExportPresetPassthrough {
            exportComposition(comp, outPath, AVAssetExportPresetHighestQuality, fileType, false)
            return
        }
        fputs((exp.error?.localizedDescription ?? "export failed") + "\n", stderr)
        exit(1)
    }
    print("done")
    fflush(stdout)
}

func buildComposition(_ paths: [String], _ ranges: [(Double, Double)], _ speed: Double) -> AVMutableComposition? {
    let comp = AVMutableComposition()
    guard let video = comp.addMutableTrack(withMediaType: .video, preferredTrackID: kCMPersistentTrackID_Invalid) else { return nil }
    var audio = comp.addMutableTrack(withMediaType: .audio, preferredTrackID: kCMPersistentTrackID_Invalid)
    var cursor = CMTime.zero
    var heard = false
    for path in paths {
        let item = loadAsset(path)
        let pieces = ranges.isEmpty ? [(0.0, CMTimeGetSeconds(item.duration))] : ranges
        guard let vtrack = item.tracks(withMediaType: .video).first else { continue }
        video.preferredTransform = vtrack.preferredTransform
        let atrack = item.tracks(withMediaType: .audio).first
        for (start, end) in pieces {
            let length = max(0.01, end - start)
            let range = CMTimeRange(start: CMTime(seconds: start, preferredTimescale: 600), duration: CMTime(seconds: length, preferredTimescale: 600))
            do {
                try video.insertTimeRange(range, of: vtrack, at: cursor)
            } catch {
                fputs("could not add a piece: \(error.localizedDescription)\n", stderr)
                return nil
            }
            if let atrack, let audio {
                if (try? audio.insertTimeRange(range, of: atrack, at: cursor)) != nil { heard = true }
            }
            cursor = CMTimeAdd(cursor, CMTime(seconds: length, preferredTimescale: 600))
        }
    }
    if !heard, let audio {
        comp.removeTrack(audio)
    }
    if speed > 0.05 && abs(speed - 1) > 0.05 {
        let scaled = CMTime(seconds: CMTimeGetSeconds(cursor) / speed, preferredTimescale: 600)
        video.scaleTimeRange(CMTimeRange(start: .zero, duration: cursor), toDuration: scaled)
        if heard { audio?.scaleTimeRange(CMTimeRange(start: .zero, duration: cursor), toDuration: scaled) }
    }
    return comp
}

func parseRanges(_ text: String) -> [(Double, Double)] {
    if text == "all" || text.isEmpty { return [] }
    return text.split(separator: ",").compactMap { part in
        let bits = part.split(separator: "-")
        guard bits.count == 2, let a = Double(bits[0]), let b = Double(bits[1]), b > a else { return nil }
        return (a, b)
    }
}

switch args[1] {
case "info":
    guard args.count == 3 else { fputs("usage: media info <file>\n", stderr); exit(1) }
    let item = loadAsset(args[2])
    let url = URL(fileURLWithPath: args[2])
    var width = 0, height = 0
    var codec = "none"
    var fps = 0.0
    if let track = item.tracks(withMediaType: .video).first {
        let box = track.naturalSize.applying(track.preferredTransform)
        width = Int(abs(box.width).rounded())
        height = Int(abs(box.height).rounded())
        fps = Double(track.nominalFrameRate)
        if let desc = track.formatDescriptions.first {
            codec = fourcc(desc as! CMFormatDescription)
        }
    }
    var audio = "none"
    if let track = item.tracks(withMediaType: .audio).first, let desc = track.formatDescriptions.first {
        audio = fourcc(desc as! CMFormatDescription)
    }
    print("duration \(CMTimeGetSeconds(item.duration))")
    print("width \(width)")
    print("height \(height)")
    print("codec \(codec)")
    print("fps \(fps)")
    print("container \(url.pathExtension.lowercased())")
    print("audio \(audio)")
case "frame":
    guard args.count >= 5, let seconds = Double(args[3]) else {
        fputs("usage: media frame <file> <seconds> <png> [maxw]\n", stderr); exit(1)
    }
    let maxW = args.count >= 6 ? Int(args[5]) ?? 0 : 0
    do { try frameAt(loadAsset(args[2]), seconds, args[4], maxW) }
    catch { fputs("could not read a frame: \(error.localizedDescription)\n", stderr); exit(1) }
case "thumbs":
    guard args.count == 5, let count = Int(args[4]), count > 0 else {
        fputs("usage: media thumbs <file> <dir> <count>\n", stderr); exit(1)
    }
    let item = loadAsset(args[2])
    try? FileManager.default.createDirectory(atPath: args[3], withIntermediateDirectories: true)
    let dur = max(0.1, CMTimeGetSeconds(item.duration))
    for i in 0..<count {
        let t = dur * (Double(i) + 0.5) / Double(count)
        let path = (args[3] as NSString).appendingPathComponent(String(format: "%03d.png", i))
        do { try frameAt(item, t, path, 160) } catch { fputs("thumb failed\n", stderr); exit(1) }
    }
    print("done \(count)")
case "samples":
    guard args.count >= 6, let fps = Double(args[4]), fps > 0 else {
        fputs("usage: media samples <file> <dir> <fps> <ranges> [maxw]\n", stderr); exit(1)
    }
    let item = loadAsset(args[2])
    try? FileManager.default.createDirectory(atPath: args[3], withIntermediateDirectories: true)
    let ranges = parseRanges(args[5])
    let pieces = ranges.isEmpty ? [(0.0, CMTimeGetSeconds(item.duration))] : ranges
    let maxW = args.count >= 7 ? Int(args[6]) ?? 480 : 480
    var index = 0
    var total = 0.0
    for (a, b) in pieces { total += b - a }
    let step = 1.0 / fps
    var written = 0
    for (a, b) in pieces {
        var t = a
        while t < b - 0.01 && written < 80 {
            let path = (args[3] as NSString).appendingPathComponent(String(format: "%03d.png", index))
            do { try frameAt(item, t, path, maxW) } catch { break }
            index += 1
            written += 1
            t += step
        }
    }
    print("done \(written)")
case "join":
    guard args.count >= 4 else { fputs("usage: media join <out.mp4> <in>...\n", stderr); exit(1) }
    guard let comp = buildComposition(Array(args.dropFirst(3)), [], 1) else { fputs("could not build the movie\n", stderr); exit(1) }
    exportComposition(comp, args[2], AVAssetExportPresetPassthrough, .mp4, true)
case "pad":
    // screencapture writes a frame only when the picture changes, so a still tail is
    // missing from the file. Re-encode the frames at their own times and add one copy of
    // the last frame at the end, so the movie is `seconds` long and the picture is held.
    guard args.count == 5, let total = Double(args[4]) else { fputs("usage: media pad <in> <out> <seconds>\n", stderr); exit(1) }
    let item = loadAsset(args[2])
    guard let source = item.tracks(withMediaType: .video).first else { fputs("no video to pad\n", stderr); exit(1) }
    let outURL = URL(fileURLWithPath: args[3])
    try? FileManager.default.removeItem(at: outURL)
    do {
        let size = source.naturalSize
        let reader = try AVAssetReader(asset: item)
        let from = AVAssetReaderTrackOutput(track: source, outputSettings: [kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32BGRA])
        reader.add(from)
        let writer = try AVAssetWriter(outputURL: outURL, fileType: .mov)
        let into = AVAssetWriterInput(mediaType: .video, outputSettings: [
            AVVideoCodecKey: AVVideoCodecType.h264,
            AVVideoWidthKey: Int(size.width),
            AVVideoHeightKey: Int(size.height),
            AVVideoCompressionPropertiesKey: [
                AVVideoAverageBitRateKey: Int(size.width * size.height * 3),
                AVVideoAllowFrameReorderingKey: false,
                AVVideoMaxKeyFrameIntervalKey: 120,
            ],
        ])
        into.transform = source.preferredTransform
        writer.add(into)
        guard reader.startReading(), writer.startWriting() else { throw writer.error ?? reader.error ?? NSError(domain: "media", code: 2) }
        writer.startSession(atSourceTime: .zero)
        var last: CMSampleBuffer?
        while reader.status == .reading {
            if !into.isReadyForMoreMediaData { usleep(1000); continue }
            guard let sample = from.copyNextSampleBuffer() else { break }
            // The reader ends with empty marker buffers that have no picture or time.
            guard CMSampleBufferGetImageBuffer(sample) != nil, CMTimeGetSeconds(CMSampleBufferGetPresentationTimeStamp(sample)).isFinite else { continue }
            into.append(sample)
            last = sample
        }
        if let last, let image = CMSampleBufferGetImageBuffer(last) {
            let at = CMSampleBufferGetPresentationTimeStamp(last)
            let held = CMTime(seconds: total - 1.0 / 30.0, preferredTimescale: 600)
            if CMTimeCompare(held, CMTimeAdd(at, CMTime(seconds: 0.1, preferredTimescale: 600))) > 0 {
                var format: CMVideoFormatDescription?
                CMVideoFormatDescriptionCreateForImageBuffer(allocator: nil, imageBuffer: image, formatDescriptionOut: &format)
                var timing = CMSampleTimingInfo(duration: CMTime(seconds: 1.0 / 30.0, preferredTimescale: 600), presentationTimeStamp: held, decodeTimeStamp: .invalid)
                var copy: CMSampleBuffer?
                if let format {
                    CMSampleBufferCreateReadyWithImageBuffer(allocator: nil, imageBuffer: image, formatDescription: format, sampleTiming: &timing, sampleBufferOut: &copy)
                }
                while !into.isReadyForMoreMediaData { usleep(1000) }
                if let copy { into.append(copy) }
            }
        }
        into.markAsFinished()
        writer.endSession(atSourceTime: CMTime(seconds: total, preferredTimescale: 600))
        let done = DispatchSemaphore(value: 0)
        writer.finishWriting { done.signal() }
        done.wait()
        if writer.status != .completed { throw writer.error ?? NSError(domain: "media", code: 3) }
        print("done")
    } catch {
        fputs("could not pad the movie: \(error.localizedDescription)\n", stderr)
        exit(1)
    }
case "export":
    guard args.count >= 6, let speed = Double(args[4]) else {
        fputs("usage: media export <in> <out> <speed> <ranges> [quality]\n", stderr); exit(1)
    }
    let quality = args.count >= 7 ? args[6] : "high"
    guard let comp = buildComposition([args[2]], parseRanges(args[5]), speed) else { fputs("could not build the movie\n", stderr); exit(1) }
    exportComposition(comp, args[3], preset(quality), .mp4, false)
case "serve":
    guard args.count == 3 else { fputs("usage: media serve <file>\n", stderr); exit(1) }
    let item = loadAsset(args[2])
    let player = AVPlayer(url: URL(fileURLWithPath: args[2]))
    print("ready")
    fflush(stdout)
    while let line = readLine() {
        let bits = line.split(separator: " ").map(String.init)
        guard let cmd = bits.first else { continue }
        switch cmd {
        case "frame":
            if bits.count >= 3, let t = Double(bits[1]) {
                do { try frameAt(item, t, bits[2], 0); print("ok") }
                catch { print("err \(error.localizedDescription)") }
            } else { print("err usage") }
        case "seek":
            if bits.count >= 2, let t = Double(bits[1]) {
                player.seek(to: CMTime(seconds: t, preferredTimescale: 600), toleranceBefore: .zero, toleranceAfter: .zero)
            }
            print("ok")
        case "play":
            if bits.count >= 2, let rate = Float(bits[1]) { player.rate = rate } else { player.play() }
            print("ok")
        case "pause":
            player.pause()
            print("ok")
        case "quit":
            print("ok")
            fflush(stdout)
            exit(0)
        default:
            print("err unknown")
        }
        fflush(stdout)
    }
default:
    fputs("unknown media command\n", stderr)
    exit(1)
}
