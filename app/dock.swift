// Source artwork for both the running application's Dock tile and AppIcon.icns.
// All coordinates are in a 1024-point square, with the origin at bottom left.
import CoreGraphics
import Foundation
import ImageIO

let space = CGColorSpace(name: CGColorSpace.sRGB)!

func color(_ hex: Int, _ alpha: CGFloat = 1) -> CGColor {
    let rgb = [16, 8, 0].map { CGFloat((hex >> $0) & 255) / 255 }
    return CGColor(colorSpace: space, components: rgb + [alpha])!
}

func gradient(_ colors: [CGColor]) -> CGGradient {
    CGGradient(colorsSpace: space, colors: colors as CFArray, locations: nil)!
}

// One continuous corner, repeated around the centre, with a 10% clear margin.
func tilePath() -> CGPath {
    let path = CGMutablePath()
    path.move(to: CGPoint(x: 0, y: 410))
    for i in 0..<4 {
        let t = CGAffineTransform(rotationAngle: -.pi / 2 * CGFloat(i))
        func point(_ x: CGFloat, _ y: CGFloat) -> CGPoint { CGPoint(x: x, y: y).applying(t) }
        path.addLine(to: point(145, 410))
        path.addCurve(to: point(351, 351), control1: point(263, 410), control2: point(308, 394))
        path.addCurve(to: point(410, 145), control1: point(394, 308), control2: point(410, 263))
        path.addLine(to: point(410, 0))
    }
    path.closeSubpath()
    return path
}

// A camera as one outline, so the hump cannot cut into the lens. Filled
// even-odd: the lens ring is a hole and the inner dot is filled again.
func camera(_ path: CGMutablePath) {
    let outline: [(x: CGFloat, y: CGFloat, radius: CGFloat)] = [
        (-160, 82, 50), (-100, 82, 18), (-68, 128, 26), (68, 128, 26), (100, 82, 18),
        (160, 82, 50), (160, -122, 50), (-160, -122, 50),
    ]
    path.move(to: CGPoint(x: -160, y: -20))
    for (i, p) in outline.enumerated() {
        let next = outline[(i + 1) % outline.count]
        path.addArc(tangent1End: CGPoint(x: p.x, y: p.y), tangent2End: CGPoint(x: next.x, y: next.y), radius: p.radius)
    }
    path.closeSubpath()
    for r: CGFloat in [68, 38] {
        path.addEllipse(in: CGRect(x: -r, y: -20 - r, width: r * 2, height: r * 2))
    }
}

// The same geometry as `draw_mark` in src/brand.rs and assets/snapo.svg.
func viewfinder(compact: Bool) -> CGPath {
    let corners = CGMutablePath()
    for i in 0..<4 {
        let t = CGAffineTransform(rotationAngle: .pi / 2 * CGFloat(i))
        corners.move(to: CGPoint(x: 112, y: 252), transform: t)
        corners.addArc(tangent1End: CGPoint(x: 252, y: 252), tangent2End: CGPoint(x: 252, y: 112), radius: 112, transform: t)
        corners.addLine(to: CGPoint(x: 252, y: 112), transform: t)
    }
    let mark = CGMutablePath()
    mark.addPath(corners.copy(strokingWithWidth: compact ? 66 : 46, lineCap: .round, lineJoin: .round, miterLimit: 1))
    camera(mark)
    return mark
}

func render(_ pixels: Int) -> CGImage {
    let scale = CGFloat(pixels) / 1024
    let ctx = CGContext(data: nil, width: pixels, height: pixels, bitsPerComponent: 8,
                        bytesPerRow: 0, space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    ctx.scaleBy(x: scale, y: scale)
    ctx.translateBy(x: 512, y: 512)
    // Quartz measures shadows in device pixels, unlike the vector paths.
    func shadow(_ dy: CGFloat, _ blur: CGFloat, _ ink: CGColor) {
        ctx.setShadow(offset: CGSize(width: 0, height: dy * scale), blur: blur * scale, color: ink)
    }
    func wash(_ path: CGPath, _ inks: [CGColor], from: CGPoint, to: CGPoint) {
        ctx.saveGState()
        ctx.addPath(path)
        ctx.clip()
        ctx.drawLinearGradient(gradient(inks), start: from, end: to,
                               options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
        ctx.restoreGState()
    }
    let tile = tilePath()
    ctx.saveGState()
    shadow(-12, 26, color(0x0a1030, 0.28))
    ctx.addPath(tile)
    ctx.setFillColor(color(0x4a5cf0))
    ctx.fillPath()
    ctx.restoreGState()
    wash(tile, [color(0x7c5cff), color(0x4b7bfa), color(0x22c3ee)],
         from: CGPoint(x: -300, y: 410), to: CGPoint(x: 300, y: -410))
    wash(tile, [color(0xffffff, 0.14), color(0xffffff, 0)],
         from: CGPoint(x: 0, y: 410), to: CGPoint(x: 0, y: 40))

    ctx.saveGState()
    shadow(-6, 18, color(0x1b2a8a, 0.28))
    ctx.addPath(viewfinder(compact: pixels <= 32))
    ctx.setFillColor(color(0xffffff))
    ctx.fillPath(using: .evenOdd)
    ctx.restoreGState()
    return ctx.makeImage()!
}

func write(_ pixels: Int, to url: URL) {
    let png = CGImageDestinationCreateWithURL(url as CFURL, "public.png" as CFString, 1, nil)!
    CGImageDestinationAddImage(png, render(pixels), nil)
    precondition(CGImageDestinationFinalize(png), "Cannot write \(url.path)")
}

let output = URL(fileURLWithPath: CommandLine.arguments[1])
if output.pathExtension == "iconset" {
    for size in [16, 32, 128, 256, 512] {
        write(size, to: output.appendingPathComponent("icon_\(size)x\(size).png"))
        write(size * 2, to: output.appendingPathComponent("icon_\(size)x\(size)@2x.png"))
    }
} else {
    write(512, to: output)
}
