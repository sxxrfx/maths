// Draws the MathsBar app icon: `swift make-icon.swift <out.png> [variant] [size]`.
// A macOS-style rounded square in the app's plum-to-magenta, a white integral sign,
// and a teal progress arc: maths, studied and tracked.
import AppKit
import SwiftUI

let args = CommandLine.arguments
let out = args.count > 1 ? args[1] : "icon.png"
let variant = args.count > 2 ? args[2] : "ring"
let size = args.count > 3 ? Int(args[3]) ?? 1024 : 1024

func hex(_ value: UInt32, _ alpha: CGFloat = 1) -> NSColor {
    NSColor(srgbRed: CGFloat((value >> 16) & 0xFF) / 255, green: CGFloat((value >> 8) & 0xFF) / 255,
            blue: CGFloat(value & 0xFF) / 255, alpha: alpha)
}

let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: size, pixelsHigh: size, bitsPerSample: 8,
                           samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
                           bytesPerRow: 0, bitsPerPixel: 0)!
NSGraphicsContext.saveGraphicsState()
NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
let ctx = NSGraphicsContext.current!.cgContext
let k = CGFloat(size) / 1024
ctx.scaleBy(x: k, y: k)

// The body: 824 points square on Apple's icon grid, with continuous (G2) corners: the
// curvature eases in from the straight sides instead of jumping, as a circular arc's does.
let body = CGRect(x: 100, y: 100, width: 824, height: 824)
let cornerRadius: CGFloat = 225
func squircle(_ rect: CGRect, _ radius: CGFloat) -> NSBezierPath {
    NSBezierPath(cgPath: RoundedRectangle(cornerRadius: radius, style: .continuous).path(in: rect).cgPath)
}
let shape = squircle(body, cornerRadius)

// A soft drop shadow under the body.
ctx.saveGState()
ctx.setShadow(offset: CGSize(width: 0, height: -12), blur: 28, color: NSColor.black.withAlphaComponent(0.35).cgColor)
hex(0x2A1B3D).setFill()
shape.fill()
ctx.restoreGState()

ctx.saveGState()
shape.addClip()
let background = NSGradient(colors: [hex(0x3A1F52), hex(0x7A2E6E), hex(0xC9457F)], atLocations: [0, 0.55, 1],
                            colorSpace: .sRGB)!
background.draw(in: body, angle: -55)
// A light sheen across the top, as on glass.
let sheen = NSGradient(colors: [NSColor.white.withAlphaComponent(0.16), NSColor.white.withAlphaComponent(0)])!
sheen.draw(in: CGRect(x: 100, y: 560, width: 824, height: 364), angle: -90)
ctx.restoreGState()

// A thin inner edge so the icon holds on dark backgrounds.
ctx.saveGState()
NSColor.white.withAlphaComponent(0.14).setStroke()
let edge = squircle(body.insetBy(dx: 2, dy: 2), cornerRadius - 2)
edge.lineWidth = 4
edge.stroke()
ctx.restoreGState()

let center = CGPoint(x: 512, y: 512)
let teal = hex(0x2CD4C0)

if variant == "ring" || variant == "ring-dots" {
    // The track, then three quarters of it done.
    let radius: CGFloat = 296
    ctx.setLineCap(.round)
    ctx.setLineWidth(54)
    ctx.setStrokeColor(NSColor.white.withAlphaComponent(0.13).cgColor)
    ctx.addArc(center: center, radius: radius, startAngle: 0, endAngle: .pi * 2, clockwise: false)
    ctx.strokePath()
    ctx.saveGState()
    ctx.setShadow(offset: .zero, blur: 24, color: teal.withAlphaComponent(0.6).cgColor)
    ctx.setStrokeColor(teal.cgColor)
    // From twelve o'clock, clockwise, to nine o'clock.
    ctx.addArc(center: center, radius: radius, startAngle: .pi / 2, endAngle: .pi, clockwise: true)
    ctx.strokePath()
    ctx.restoreGState()
}

// The integral sign, in the system serif.
let fontSize: CGFloat = variant == "plain" ? 640 : 500
let descriptor = NSFont.systemFont(ofSize: fontSize, weight: .heavy).fontDescriptor.withDesign(.serif)!
let font = NSFont(descriptor: descriptor, size: fontSize) ?? NSFont(name: "Times New Roman", size: fontSize)!
let text = NSAttributedString(string: "\u{222B}", attributes: [.font: font, .foregroundColor: NSColor.white])
let line = CTLineCreateWithAttributedString(text)
let bounds = CTLineGetBoundsWithOptions(line, .useGlyphPathBounds)
ctx.saveGState()
ctx.setShadow(offset: CGSize(width: 0, height: -8), blur: 18, color: NSColor.black.withAlphaComponent(0.3).cgColor)
ctx.textPosition = CGPoint(x: center.x - bounds.midX, y: center.y - bounds.midY)
CTLineDraw(line, ctx)
ctx.restoreGState()

if variant == "ring-dots" {
    for (i, x) in [380.0, 512.0, 644.0].enumerated() {
        (i == 2 ? NSColor.white.withAlphaComponent(0.35) : teal).setFill()
        NSBezierPath(ovalIn: CGRect(x: x - 22, y: 190, width: 44, height: 44)).fill()
    }
}

NSGraphicsContext.restoreGraphicsState()
try! rep.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: out))
print("wrote \(out)")
