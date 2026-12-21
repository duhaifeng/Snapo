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

// A camera: body and hump wind clockwise, the lens ring counter-clockwise,
// so the lens is a hole and the inner dot is filled again.
func camera(_ path: CGMutablePath) {
    let (l, r, t, b, rad): (CGFloat, CGFloat, CGFloat, CGFloat, CGFloat) = (-170, 170, 72, -108, 40)
    path.move(to: CGPoint(x: l + rad, y: t))
    path.addArc(tangent1End: CGPoint(x: r, y: t), tangent2End: CGPoint(x: r, y: b), radius: rad)
    path.addArc(tangent1End: CGPoint(x: r, y: b), tangent2End: CGPoint(x: l, y: b), radius: rad)
    path.addArc(tangent1End: CGPoint(x: l, y: b), tangent2End: CGPoint(x: l, y: t), radius: rad)
    path.addArc(tangent1End: CGPoint(x: l, y: t), tangent2End: CGPoint(x: r, y: t), radius: rad)
    path.closeSubpath()
    path.move(to: CGPoint(x: -62, y: 116))
    path.addArc(tangent1End: CGPoint(x: 86, y: 116), tangent2End: CGPoint(x: 86, y: 42), radius: 24)
    path.addLine(to: CGPoint(x: 86, y: 42))
    path.addLine(to: CGPoint(x: -86, y: 42))
    path.addArc(tangent1End: CGPoint(x: -86, y: 116), tangent2End: CGPoint(x: -62, y: 116), radius: 24)
    path.closeSubpath()
    path.move(to: CGPoint(x: 62, y: -18))
    path.addArc(center: CGPoint(x: 0, y: -18), radius: 62, startAngle: 0, endAngle: .pi * 2, clockwise: false)
    path.closeSubpath()
    path.move(to: CGPoint(x: 34, y: -18))
    path.addArc(center: CGPoint(x: 0, y: -18), radius: 34, startAngle: .pi * 2, endAngle: 0, clockwise: true)
    path.closeSubpath()
}

func viewfinder(compact: Bool) -> CGPath {
    let corners = CGMutablePath()
    for i in 0..<4 {
        let t = CGAffineTransform(rotationAngle: .pi / 2 * CGFloat(i))
        corners.move(to: CGPoint(x: 93, y: 247), transform: t)
        corners.addLine(to: CGPoint(x: 164, y: 247), transform: t)
        corners.addCurve(to: CGPoint(x: 247, y: 164), control1: CGPoint(x: 222, y: 247),
                         control2: CGPoint(x: 247, y: 222), transform: t)
        corners.addLine(to: CGPoint(x: 247, y: 93), transform: t)
    }
    let mark = CGMutablePath()
    mark.addPath(corners.copy(strokingWithWidth: compact ? 82 : 68, lineCap: .round, lineJoin: .round, miterLimit: 1))
    let lens = CGMutablePath()
    camera(lens)
    mark.addPath(lens)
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
    shadow(-17, 29, color(0x060d34, 0.32))
    ctx.addPath(tile)
    ctx.setFillColor(color(0x3c38b9))
    ctx.fillPath()
    ctx.restoreGState()

    wash(tile, [color(0xab72ff), color(0x6643f2), color(0x354deb), color(0x168efa), color(0x40e4fc)],
         from: CGPoint(x: -260, y: 432), to: CGPoint(x: 285, y: -434))
    ctx.saveGState()
    ctx.addPath(tile)
    ctx.clip()
    let glow = CGPoint(x: 305, y: 390)
    ctx.drawRadialGradient(gradient([color(0xfa7bff, 0.65), color(0xb065ff, 0)]),
                           startCenter: glow, startRadius: 0, endCenter: glow, endRadius: 610, options: [])
    // A translucent sweep of reflected light across the lower-right corner.
    let reflection = CGMutablePath()
    reflection.move(to: CGPoint(x: -450, y: -280))
    reflection.addCurve(to: CGPoint(x: 450, y: 230), control1: CGPoint(x: 15, y: -223),
                        control2: CGPoint(x: 117, y: 104))
    reflection.addLine(to: CGPoint(x: 450, y: -450))
    reflection.addLine(to: CGPoint(x: -450, y: -450))
    reflection.closeSubpath()
    wash(reflection, [color(0xc7ffff, 0.26), color(0x35caff, 0)],
         from: CGPoint(x: 150, y: 110), to: CGPoint(x: 280, y: -280))
    let edge = tile.copy(strokingWithWidth: 14, lineCap: .round, lineJoin: .round, miterLimit: 1)
    wash(edge, [color(0xffffff, 0.55), color(0xd6eeff, 0.14), color(0x1b309d, 0.32)],
         from: CGPoint(x: -70, y: 410), to: CGPoint(x: 70, y: -410))
    ctx.restoreGState()

    let mark = viewfinder(compact: pixels <= 32)
    ctx.saveGState()
    shadow(-10, 16, color(0x191378, 0.48))
    ctx.translateBy(x: 0, y: -5)
    ctx.addPath(mark)
    ctx.setFillColor(color(0xbfd6ff))
    ctx.fillPath()
    ctx.restoreGState()
    wash(mark, [color(0xffffff), color(0xffffff), color(0xe6f6ff)],
         from: CGPoint(x: 0, y: 280), to: CGPoint(x: 0, y: -280))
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
