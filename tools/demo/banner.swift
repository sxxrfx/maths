import AppKit

// Draws the 2400×1280 banner used on the GitHub profile and as the site's social preview.
//   banner <home screenshot png> <icon png> <out png>

let args = CommandLine.arguments
let shot = NSImage(contentsOfFile: args[1])!
let icon = NSImage(contentsOfFile: args[2])!
let W: CGFloat = 2400, H: CGFloat = 1280
let teal = NSColor(srgbRed: 0.18, green: 0.83, blue: 0.75, alpha: 1)

let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: Int(W), pixelsHigh: Int(H), bitsPerSample: 8,
                           samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
                           bytesPerRow: 0, bitsPerPixel: 0)!
let ns = NSGraphicsContext(bitmapImageRep: rep)!
let flipped = NSGraphicsContext(cgContext: ns.cgContext, flipped: true)
NSGraphicsContext.current = flipped
let ctx = flipped.cgContext
ctx.translateBy(x: 0, y: H)
ctx.scaleBy(x: 1, y: -1)

func text(_ string: String, _ font: NSFont, _ color: NSColor, _ point: CGPoint, width: CGFloat = 2000, line: CGFloat? = nil) {
    let style = NSMutableParagraphStyle()
    if let line { style.minimumLineHeight = line; style.maximumLineHeight = line }
    NSAttributedString(string: string, attributes: [.font: font, .foregroundColor: color, .paragraphStyle: style])
        .draw(with: CGRect(x: point.x, y: point.y, width: width, height: 600), options: [.usesLineFragmentOrigin, .usesFontLeading])
}
func width(_ string: String, _ font: NSFont) -> CGFloat { (string as NSString).size(withAttributes: [.font: font]).width }

// Background: rounded, dark, with the app's pink and teal glows.
let frame = NSBezierPath(roundedRect: CGRect(x: 0, y: 0, width: W, height: H), xRadius: 44, yRadius: 44)
frame.addClip()
NSColor(srgbRed: 0.045, green: 0.035, blue: 0.06, alpha: 1).setFill()
frame.fill()
for (center, radius, color) in [
    (CGPoint(x: 150, y: 80), 1300.0, NSColor(srgbRed: 0.42, green: 0.14, blue: 0.36, alpha: 0.75)),
    (CGPoint(x: 2300, y: 1250), 1100.0, NSColor(srgbRed: 0.05, green: 0.36, blue: 0.33, alpha: 0.6)),
    (CGPoint(x: 1700, y: 0), 900.0, NSColor(srgbRed: 0.25, green: 0.15, blue: 0.48, alpha: 0.5)),
] as [(CGPoint, CGFloat, NSColor)] {
    let gradient = CGGradient(colorsSpace: CGColorSpace(name: CGColorSpace.sRGB)!,
                              colors: [color.cgColor, color.withAlphaComponent(0).cgColor] as CFArray, locations: [0, 1])!
    ctx.drawRadialGradient(gradient, startCenter: center, startRadius: 0, endCenter: center, endRadius: radius, options: [])
}

// Screenshot on the right, running off the edge, with a menu bar item above it.
let panel = CGRect(x: 1400, y: 250, width: 1500, height: 1500 * 1240 / 1760)
NSGraphicsContext.saveGraphicsState()
let shadow = NSShadow()
shadow.shadowColor = NSColor(white: 0, alpha: 0.65)
shadow.shadowBlurRadius = 70
shadow.shadowOffset = NSSize(width: 0, height: -30)
shadow.set()
shot.draw(in: panel, from: .zero, operation: .sourceOver, fraction: 1, respectFlipped: true, hints: nil)
NSGraphicsContext.restoreGraphicsState()

let bar = CGRect(x: 1600, y: 96, width: 720, height: 96)
NSColor(white: 0.1, alpha: 0.85).setFill()
NSBezierPath(roundedRect: bar, xRadius: 48, yRadius: 48).fill()
NSColor(white: 1, alpha: 0.12).setStroke()
let barLine = NSBezierPath(roundedRect: bar.insetBy(dx: 1, dy: 1), xRadius: 47, yRadius: 47)
barLine.lineWidth = 2
barLine.stroke()
NSColor(white: 1, alpha: 0.18).setFill()
NSBezierPath(roundedRect: CGRect(x: bar.minX + 28, y: bar.minY + 14, width: 112, height: 68), xRadius: 20, yRadius: 20).fill()
let ring = NSImage(size: NSSize(width: 18, height: 18), flipped: false) { rect in
    MenuBarIcon.image(progress: 1.0 / 3).draw(in: rect)
    NSColor.white.set()
    rect.fill(using: .sourceAtop)
    return true
}
ring.draw(in: CGRect(x: bar.minX + 56, y: bar.minY + 20, width: 56, height: 56), from: .zero, operation: .sourceOver,
          fraction: 1, respectFlipped: true, hints: nil)
let barFont = NSFont.systemFont(ofSize: 40, weight: .semibold)
text("1 of 3 blocks done", barFont, .white, CGPoint(x: bar.minX + 172, y: bar.minY + 22))

// Left column.
icon.draw(in: CGRect(x: 104, y: 92, width: 132, height: 132), from: .zero, operation: .sourceOver, fraction: 1,
          respectFlipped: true, hints: nil)
text("Maths", .systemFont(ofSize: 64, weight: .bold), teal, CGPoint(x: 252, y: 118))

let headline = NSFont.systemFont(ofSize: 124, weight: .heavy)
text("Pure maths,", headline, .white, CGPoint(x: 120, y: 280))
text("in your", headline, .white, CGPoint(x: 120, y: 410))
text("menu bar.", headline, teal, CGPoint(x: 120 + width("in your ", headline), y: 410))

text("A study planner for self-taught pure mathematics, with a CLI your AI tutor can drive.",
     .systemFont(ofSize: 44, weight: .regular), NSColor(white: 1, alpha: 0.62), CGPoint(x: 122, y: 588), width: 1080, line: 62)

// Steps.
let stepFont = NSFont.systemFont(ofSize: 40, weight: .semibold)
var x: CGFloat = 120
for (i, step) in ["Open the ring", "Study the block", "Tick it off"].enumerated() {
    let w = width(step, stepFont) + 136
    let rect = CGRect(x: x, y: 760, width: w, height: 104)
    NSColor(white: 1, alpha: 0.06).setFill()
    NSBezierPath(roundedRect: rect, xRadius: 30, yRadius: 30).fill()
    NSColor(white: 1, alpha: 0.13).setStroke()
    let line = NSBezierPath(roundedRect: rect.insetBy(dx: 1, dy: 1), xRadius: 29, yRadius: 29)
    line.lineWidth = 2
    line.stroke()
    teal.withAlphaComponent(0.9).setFill()
    NSBezierPath(ovalIn: CGRect(x: x + 24, y: 784, width: 56, height: 56)).fill()
    text("\(i + 1)", .systemFont(ofSize: 34, weight: .bold), NSColor(white: 0.05, alpha: 1),
         CGPoint(x: x + 52 - width("\(i + 1)", .systemFont(ofSize: 34, weight: .bold)) / 2, y: 790))
    text(step, stepFont, .white, CGPoint(x: x + 100, y: 786))
    x += w
    if i < 2 {
        text("→", .systemFont(ofSize: 40, weight: .medium), NSColor(white: 1, alpha: 0.4), CGPoint(x: x + 12, y: 784))
        x += 60
    }
}

// Facts.
let facts = [("42 courses, 407 books", "From first proofs to the graduate core"),
             ("10 departments", "What MIT, Cambridge and ETH assign"),
             ("Driven by a CLI", "Agents log your work as you go"),
             ("Free and open source", "Rust and SwiftUI, MIT")]
for (i, fact) in facts.enumerated() {
    let origin = CGPoint(x: 120 + CGFloat(i % 2) * 560, y: 950 + CGFloat(i / 2) * 128)
    teal.withAlphaComponent(0.16).setFill()
    NSBezierPath(roundedRect: CGRect(x: origin.x, y: origin.y + 4, width: 52, height: 52), xRadius: 14, yRadius: 14).fill()
    let check = NSBezierPath()
    check.move(to: CGPoint(x: origin.x + 14, y: origin.y + 31))
    check.line(to: CGPoint(x: origin.x + 23, y: origin.y + 40))
    check.line(to: CGPoint(x: origin.x + 39, y: origin.y + 21))
    check.lineWidth = 5
    check.lineCapStyle = .round
    check.lineJoinStyle = .round
    teal.setStroke()
    check.stroke()
    text(fact.0, .systemFont(ofSize: 38, weight: .semibold), .white, CGPoint(x: origin.x + 76, y: origin.y))
    text(fact.1, .systemFont(ofSize: 31, weight: .regular), NSColor(white: 1, alpha: 0.55), CGPoint(x: origin.x + 76, y: origin.y + 50))
}

NSGraphicsContext.current = nil
try! rep.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: args[3]))
