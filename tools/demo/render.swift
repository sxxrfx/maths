import AppKit

// Draws the demo video frame by frame from app snapshots: a desktop with a menu bar, the
// MathsBar panel under its ring icon, a cursor, a terminal and captions.
//
//   render <frames dir> <icon png> -              raw BGRA frames on stdout, for ffmpeg
//   render <frames dir> <icon png> <dir> t1,t2…   PNGs of single moments, to check the layout
//
// The frames dir holds the snapshots named in `pages` below (see make-demo.sh).

let args = CommandLine.arguments
let frames = args[1]
let icon = NSImage(contentsOfFile: args[2])!
let W = 1920, H = 1080
let fps = 30.0
let duration = 40.0

// MARK: Geometry

let panelScale: CGFloat = 1120 / 1760
let panelRect = CGRect(x: 760, y: 56, width: 1120, height: 1240 * panelScale)
/// A point on the panel, given in snapshot pixels.
func P(_ x: CGFloat, _ y: CGFloat) -> CGPoint {
    CGPoint(x: panelRect.minX + x * panelScale, y: panelRect.minY + y * panelScale)
}
let ring = CGPoint(x: 1566, y: 20)
let teal = NSColor(srgbRed: 0.18, green: 0.83, blue: 0.75, alpha: 1)
let pink = NSColor(srgbRed: 0.93, green: 0.42, blue: 0.66, alpha: 1)

// MARK: Timeline

struct Key { let t: Double; let p: CGPoint }
let cursorKeys: [Key] = [
    Key(t: 0, p: CGPoint(x: 1180, y: 660)),
    Key(t: 2.7, p: CGPoint(x: 1180, y: 660)),
    Key(t: 3.7, p: ring),
    Key(t: 4.5, p: ring),
    Key(t: 5.8, p: P(958, 501)),
    Key(t: 7.2, p: P(958, 501)),
    Key(t: 8.4, p: CGPoint(x: 1290, y: 975)),
    Key(t: 14.6, p: CGPoint(x: 1290, y: 975)),
    Key(t: 15.4, p: P(1065, 62)),
    Key(t: 17.8, p: P(1065, 62)),
    Key(t: 18.4, p: P(1137, 62)),
    Key(t: 21.0, p: P(1137, 62)),
    Key(t: 21.6, p: P(1209, 62)),
    Key(t: 24.2, p: P(1209, 62)),
    Key(t: 24.8, p: P(1281, 62)),
    Key(t: 27.4, p: P(1281, 62)),
    Key(t: 28.2, p: P(1297, 176)),
    Key(t: 31.0, p: P(1297, 176)),
    Key(t: 31.8, p: P(1376, 62)),
    Key(t: 34.6, p: P(1376, 62)),
    Key(t: 35.5, p: ring),
    Key(t: 40, p: ring),
]
let clicks: [Double] = [3.9, 6.6, 15.6, 18.6, 21.8, 25.0, 28.4, 32.0, 35.7]
let pages: [(t: Double, name: String)] = [
    (4.0, "s0"), (6.7, "s1"), (12.3, "s2"), (15.7, "calendar"), (18.7, "deadlines"),
    (21.9, "courses"), (25.1, "resources"), (28.5, "departments"), (32.1, "subject"),
]
let panelOpen = 4.0, panelClose = 35.8
/// Today's progress in the menu bar: 0, then a third, then two thirds.
let progressKeys: [(t: Double, p: Double)] = [(0, 0), (6.7, 0), (7.3, 1.0 / 3), (12.3, 1.0 / 3), (12.9, 2.0 / 3)]

struct Caption { let start, end: Double; let step, title, body: String }
let captions: [Caption] = [
    Caption(start: 2.8, end: 6.1, step: "01", title: "Your day, in the menu bar",
            body: "A ring around the integral sign fills as you finish today's study blocks."),
    Caption(start: 6.1, end: 9.4, step: "02", title: "Tick off a block",
            body: "Each block lists its reading, its exercises and a lecture. Complete it and the ring moves."),
    Caption(start: 9.4, end: 14.6, step: "03", title: "Your AI tutor keeps it current",
            body: "Everything the app shows, the maths CLI can change, so an agent can log your work as you go."),
    Caption(start: 14.6, end: 18.0, step: "04", title: "Plan the month",
            body: "Skip a day, move it, or push the plan back; every later day moves along."),
    Caption(start: 18.0, end: 21.2, step: "05", title: "Tests and homework",
            body: "Finishing a chapter schedules its test. Homework deadlines sit beside it."),
    Caption(start: 21.2, end: 24.4, step: "06", title: "42 courses, five phases",
            body: "From first proofs to the graduate core, matched to Harvard's course lists."),
    Caption(start: 24.4, end: 27.8, step: "07", title: "Every book you need",
            body: "The books each course uses, which are on this Mac, and which are still missing."),
    Caption(start: 27.8, end: 31.4, step: "08", title: "What ten departments assign",
            body: "MIT, Harvard, Princeton, Stanford, Berkeley, Chicago, Yale, Cambridge, Oxford and ETH."),
    Caption(start: 31.4, end: 35.4, step: "09", title: "Every section, every exercise",
            body: "Progress, tutor levels and lectures for each subject."),
]
let command = "maths log la 75 --block 2"
let terminalIn = 9.6, terminalOut = 14.6, typingStart = 10.1, enterAt = 12.0

// MARK: Easing and helpers

func clamp(_ x: Double) -> Double { min(1, max(0, x)) }
func ease(_ x: Double) -> Double {
    let t = clamp(x)
    return t < 0.5 ? 4 * t * t * t : 1 - pow(-2 * t + 2, 3) / 2
}
func mix(_ a: CGFloat, _ b: CGFloat, _ t: Double) -> CGFloat { a + (b - a) * CGFloat(t) }
func mix(_ a: CGPoint, _ b: CGPoint, _ t: Double) -> CGPoint { CGPoint(x: mix(a.x, b.x, t), y: mix(a.y, b.y, t)) }
/// 0 before `start`, 1 after `start + length`, eased between.
func ramp(_ t: Double, _ start: Double, _ length: Double) -> Double { ease((t - start) / length) }
/// Fades in at `start` and out at `end`.
func window(_ t: Double, _ start: Double, _ end: Double, _ fade: Double = 0.35) -> Double {
    min(ramp(t, start, fade), 1 - ramp(t, end - fade, fade))
}

func cursor(at t: Double) -> CGPoint {
    for (a, b) in zip(cursorKeys, cursorKeys.dropFirst()) where t >= a.t && t <= b.t {
        return mix(a.p, b.p, ease((t - a.t) / (b.t - a.t)))
    }
    return cursorKeys.last!.p
}

func progress(at t: Double) -> Double {
    var value = 0.0
    for (a, b) in zip(progressKeys, progressKeys.dropFirst()) where t >= a.t {
        value = t >= b.t ? b.p : a.p + (b.p - a.p) * ease((t - a.t) / (b.t - a.t))
    }
    return value
}

var imageCache: [String: NSImage] = [:]
func page(_ name: String) -> NSImage {
    if let image = imageCache[name] { return image }
    let image = NSImage(contentsOfFile: "\(frames)/\(name).png")!
    image.size = NSSize(width: 1760, height: 1240)
    imageCache[name] = image
    return image
}

func tinted(_ image: NSImage, _ color: NSColor) -> NSImage {
    NSImage(size: image.size, flipped: false) { rect in
        image.draw(in: rect)
        color.set()
        rect.fill(using: .sourceAtop)
        return true
    }
}

func symbol(_ name: String, _ size: CGFloat) -> NSImage {
    let config = NSImage.SymbolConfiguration(pointSize: size, weight: .medium)
    return tinted(NSImage(systemSymbolName: name, accessibilityDescription: nil)!.withSymbolConfiguration(config)!, .white)
}

func text(_ string: String, _ font: NSFont, _ color: NSColor, at point: CGPoint, width: CGFloat? = nil,
          alpha: Double = 1, lineHeight: CGFloat? = nil, center: Bool = false) {
    let style = NSMutableParagraphStyle()
    if let lineHeight { style.minimumLineHeight = lineHeight; style.maximumLineHeight = lineHeight }
    if center { style.alignment = .center }
    let attributed = NSAttributedString(string: string, attributes: [
        .font: font, .foregroundColor: color.withAlphaComponent(color.alphaComponent * alpha), .paragraphStyle: style,
    ])
    if let width {
        attributed.draw(with: CGRect(x: point.x, y: point.y, width: width, height: 400),
                        options: [.usesLineFragmentOrigin, .usesFontLeading])
    } else {
        attributed.draw(at: point)
    }
}

func height(_ string: String, _ font: NSFont, width: CGFloat, lineHeight: CGFloat) -> CGFloat {
    let style = NSMutableParagraphStyle()
    style.minimumLineHeight = lineHeight
    style.maximumLineHeight = lineHeight
    return NSAttributedString(string: string, attributes: [.font: font, .paragraphStyle: style])
        .boundingRect(with: CGSize(width: width, height: 1000), options: [.usesLineFragmentOrigin, .usesFontLeading]).height
}

/// The macOS pointer: black with a white edge, its tip at `tip`.
func drawArrow(at tip: CGPoint, scale: Double, alpha: Double) {
    guard alpha > 0 else { return }
    let points: [(CGFloat, CGFloat)] = [(0, 0), (0, 17.5), (4.2, 13.7), (7.1, 20.3), (9.8, 19.2), (7.0, 12.7), (12.5, 12.7)]
    let path = NSBezierPath()
    for (i, (x, y)) in points.enumerated() {
        let point = CGPoint(x: tip.x + x * CGFloat(scale), y: tip.y + y * CGFloat(scale))
        if i == 0 { path.move(to: point) } else { path.line(to: point) }
    }
    path.close()
    path.lineJoinStyle = .round
    NSGraphicsContext.saveGraphicsState()
    let shadow = NSShadow()
    shadow.shadowColor = NSColor(white: 0, alpha: 0.45 * alpha)
    shadow.shadowBlurRadius = 6
    shadow.shadowOffset = NSSize(width: 0, height: -2)
    shadow.set()
    NSColor(white: 1, alpha: alpha).setStroke()
    path.lineWidth = 2.4
    path.stroke()
    NSGraphicsContext.restoreGraphicsState()
    NSColor(white: 0, alpha: alpha).setFill()
    path.fill()
}

// MARK: Wallpaper

let wallpaper: CGImage = {
    let ctx = CGContext(data: nil, width: W, height: H, bitsPerComponent: 8, bytesPerRow: W * 4,
                        space: CGColorSpace(name: CGColorSpace.sRGB)!,
                        bitmapInfo: CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)!
    ctx.setFillColor(NSColor(srgbRed: 0.055, green: 0.04, blue: 0.075, alpha: 1).cgColor)
    ctx.fill(CGRect(x: 0, y: 0, width: W, height: H))
    // CG's origin is bottom left here.
    let glows: [(CGPoint, CGFloat, NSColor)] = [
        (CGPoint(x: 260, y: 120), 1150, NSColor(srgbRed: 0.45, green: 0.15, blue: 0.38, alpha: 0.9)),
        (CGPoint(x: 1650, y: 1000), 950, NSColor(srgbRed: 0.22, green: 0.13, blue: 0.42, alpha: 0.85)),
        (CGPoint(x: 1500, y: 60), 820, NSColor(srgbRed: 0.06, green: 0.34, blue: 0.32, alpha: 0.75)),
        (CGPoint(x: 700, y: 900), 600, NSColor(srgbRed: 0.30, green: 0.10, blue: 0.30, alpha: 0.5)),
    ]
    for (center, radius, color) in glows {
        let gradient = CGGradient(colorsSpace: CGColorSpace(name: CGColorSpace.sRGB)!,
                                  colors: [color.cgColor, color.withAlphaComponent(0).cgColor] as CFArray,
                                  locations: [0, 1])!
        ctx.drawRadialGradient(gradient, startCenter: center, startRadius: 0, endCenter: center, endRadius: radius, options: [])
    }
    return ctx.makeImage()!
}()

let menuSymbols: [(String, CGFloat)] = [("battery.75percent", 1656), ("wifi", 1702), ("magnifyingglass", 1740), ("switch.2", 1778)]
let menuImages = menuSymbols.map { (symbol($0.0, 15), $0.1) }

// MARK: Frame

func draw(_ t: Double, in ctx: CGContext) {
    ctx.saveGState()
    ctx.translateBy(x: 0, y: CGFloat(H))
    ctx.scaleBy(x: 1, y: -1)
    ctx.draw(wallpaper, in: CGRect(x: 0, y: 0, width: W, height: H))
    ctx.restoreGState()

    let ns = NSGraphicsContext(cgContext: ctx, flipped: true)
    NSGraphicsContext.current = ns
    ctx.saveGState()
    ctx.translateBy(x: 0, y: CGFloat(H))
    ctx.scaleBy(x: 1, y: -1)
    ctx.interpolationQuality = .high

    // Menu bar
    NSColor(white: 0.07, alpha: 0.6).setFill()
    CGRect(x: 0, y: 0, width: W, height: 40).fill()
    text("Tue 19 Jan  9:41", .systemFont(ofSize: 15, weight: .medium), .white, at: CGPoint(x: 1800, y: 10))
    for (image, x) in menuImages {
        image.draw(in: CGRect(x: x - image.size.width / 2, y: 20 - image.size.height / 2,
                              width: image.size.width, height: image.size.height),
                   from: .zero, operation: .sourceOver, fraction: 1, respectFlipped: true, hints: nil)
    }
    let open = window(t, panelOpen - 0.1, panelClose + 0.25, 0.25)
    if open > 0 {
        NSColor(white: 1, alpha: 0.18 * open).setFill()
        NSBezierPath(roundedRect: CGRect(x: ring.x - 22, y: 4, width: 44, height: 32), xRadius: 8, yRadius: 8).fill()
    }
    let ringImage = tinted(MenuBarIcon.image(progress: progress(at: t)), .white)
    ringImage.draw(in: CGRect(x: ring.x - 13, y: ring.y - 13, width: 26, height: 26),
                   from: .zero, operation: .sourceOver, fraction: 1, respectFlipped: true, hints: nil)

    // Panel
    let shown = ramp(t, panelOpen, 0.28) * (1 - ramp(t, panelClose, 0.25))
    if shown > 0 {
        let scale = mix(0.965, 1, shown)
        let rect = CGRect(x: panelRect.midX - panelRect.width * scale / 2, y: panelRect.minY - (1 - shown) * 10,
                          width: panelRect.width * scale, height: panelRect.height * scale)
        ctx.saveGState()
        ctx.setAlpha(CGFloat(shown))
        ctx.beginTransparencyLayer(auxiliaryInfo: nil)
        let shadow = NSShadow()
        shadow.shadowColor = NSColor(white: 0, alpha: 0.6)
        shadow.shadowBlurRadius = 50
        shadow.shadowOffset = NSSize(width: 0, height: -18)
        NSGraphicsContext.saveGraphicsState()
        shadow.set()
        let current = pages.last { $0.t <= t } ?? pages[0]
        page(current.name).draw(in: rect, from: .zero, operation: .sourceOver, fraction: 1, respectFlipped: true, hints: nil)
        NSGraphicsContext.restoreGraphicsState()
        if let index = pages.firstIndex(where: { $0.t == current.t }), index > 0 {
            let fade = ramp(t, current.t, 0.2)
            if fade < 1 {
                // The page before stays on top while it fades out.
                page(pages[index - 1].name).draw(in: rect, from: .zero, operation: .sourceOver,
                                                 fraction: 1 - fade, respectFlipped: true, hints: nil)
            }
        }
        ctx.endTransparencyLayer()
        ctx.restoreGState()
    }

    // Captions
    for caption in captions {
        let a = window(t, caption.start, caption.end)
        guard a > 0 else { continue }
        let rise = (1 - ramp(t, caption.start, 0.45)) * 18
        let top: CGFloat = 330 + rise
        text(caption.step, .monospacedSystemFont(ofSize: 18, weight: .semibold), teal, at: CGPoint(x: 96, y: top), alpha: a)
        let titleHeight = height(caption.title, .systemFont(ofSize: 52, weight: .bold), width: 600, lineHeight: 58)
        text(caption.title, .systemFont(ofSize: 52, weight: .bold), .white, at: CGPoint(x: 96, y: top + 34),
             width: 600, alpha: a, lineHeight: 58)
        text(caption.body, .systemFont(ofSize: 25, weight: .regular), NSColor(white: 1, alpha: 0.66),
             at: CGPoint(x: 96, y: top + 34 + titleHeight + 18), width: 590, alpha: a, lineHeight: 36)
    }

    // Terminal
    let term = window(t, terminalIn, terminalOut, 0.3)
    if term > 0 {
        let rect = CGRect(x: 96, y: 640 + (1 - ramp(t, terminalIn, 0.4)) * 24, width: 600, height: 210)
        ctx.saveGState()
        ctx.setAlpha(CGFloat(term))
        ctx.beginTransparencyLayer(auxiliaryInfo: nil)
        let shape = NSBezierPath(roundedRect: rect, xRadius: 14, yRadius: 14)
        NSGraphicsContext.saveGraphicsState()
        let shadow = NSShadow()
        shadow.shadowColor = NSColor(white: 0, alpha: 0.5)
        shadow.shadowBlurRadius = 30
        shadow.set()
        NSColor(srgbRed: 0.05, green: 0.045, blue: 0.065, alpha: 0.96).setFill()
        shape.fill()
        NSGraphicsContext.restoreGraphicsState()
        NSColor(white: 1, alpha: 0.12).setStroke()
        shape.lineWidth = 1
        shape.stroke()
        for (i, color) in [NSColor.systemRed, .systemYellow, .systemGreen].enumerated() {
            color.setFill()
            NSBezierPath(ovalIn: CGRect(x: rect.minX + 18 + CGFloat(i) * 20, y: rect.minY + 14, width: 12, height: 12)).fill()
        }
        text("zsh", .systemFont(ofSize: 14, weight: .medium), NSColor(white: 1, alpha: 0.45),
             at: CGPoint(x: rect.midX - 12, y: rect.minY + 11))
        let mono = NSFont.monospacedSystemFont(ofSize: 21, weight: .regular)
        let typed = Int(max(0, min(Double(command.count), (t - typingStart) * 17)))
        let line1 = CGPoint(x: rect.minX + 24, y: rect.minY + 56)
        text("~/maths ❯", mono, teal, at: line1)
        let promptWidth = ("~/maths ❯ " as NSString).size(withAttributes: [.font: mono]).width
        let shownCommand = String(command.prefix(typed))
        text(shownCommand, mono, .white, at: CGPoint(x: line1.x + promptWidth, y: line1.y))
        let blink = Int(t * 2) % 2 == 0
        if t < enterAt {
            if blink || (t > typingStart && typed < command.count) {
                let width = (shownCommand as NSString).size(withAttributes: [.font: mono]).width
                NSColor(white: 1, alpha: 0.8).setFill()
                CGRect(x: line1.x + promptWidth + width + 1, y: line1.y + 3, width: 11, height: 23).fill()
            }
        } else {
            text("logged 75 min of la on 2027-01-19", mono, NSColor(white: 1, alpha: 0.6),
                 at: CGPoint(x: line1.x, y: line1.y + 34), alpha: ramp(t, enterAt + 0.1, 0.15))
            if t > enterAt + 0.3 {
                let line3 = CGPoint(x: line1.x, y: line1.y + 68)
                text("~/maths ❯", mono, teal, at: line3)
                if blink {
                    NSColor(white: 1, alpha: 0.8).setFill()
                    CGRect(x: line3.x + promptWidth, y: line3.y + 3, width: 11, height: 23).fill()
                }
            }
        }
        ctx.endTransparencyLayer()
        ctx.restoreGState()
    }

    // Cursor and clicks
    let point = cursor(at: t)
    for click in clicks where t >= click && t < click + 0.45 {
        let k = (t - click) / 0.45
        let radius = mix(6, 30, ease(k))
        NSColor(white: 1, alpha: 0.7 * (1 - k)).setStroke()
        let ripple = NSBezierPath(ovalIn: CGRect(x: point.x - radius, y: point.y - radius, width: radius * 2, height: radius * 2))
        ripple.lineWidth = 2.5
        ripple.stroke()
    }
    let press = clicks.contains { t >= $0 - 0.08 && t < $0 + 0.12 } ? 0.88 : 1.0
    drawArrow(at: point, scale: 1.7 * press, alpha: 1 - ramp(t, 36.4, 0.4))

    // Title and end cards
    let intro = 1 - ramp(t, 2.1, 0.5)
    let outro = ramp(t, 36.4, 0.6)
    for (alpha, lines) in [(intro, ["Maths", "A study planner for pure mathematics, from first proofs to the graduate core."]),
                           (outro, ["Maths", "Free and open source  ·  github.com/sxxrfx/maths"])] where alpha > 0 {
        NSColor(srgbRed: 0.03, green: 0.02, blue: 0.045, alpha: 0.72 * alpha).setFill()
        CGRect(x: 0, y: 0, width: W, height: H).fill()
        let size: CGFloat = 200
        icon.draw(in: CGRect(x: CGFloat(W) / 2 - size / 2, y: 290, width: size, height: size),
                  from: .zero, operation: .sourceOver, fraction: alpha, respectFlipped: true, hints: nil)
        text(lines[0], .systemFont(ofSize: 92, weight: .heavy), .white, at: CGPoint(x: 0, y: 500),
             width: CGFloat(W), alpha: alpha, center: true)
        text(lines[1], .systemFont(ofSize: 30, weight: .regular), NSColor(white: 1, alpha: 0.7),
             at: CGPoint(x: 0, y: 625), width: CGFloat(W), alpha: alpha, center: true)
    }

    ctx.restoreGState()
    NSGraphicsContext.current = nil
}

// MARK: Output

let context = CGContext(data: nil, width: W, height: H, bitsPerComponent: 8, bytesPerRow: W * 4,
                        space: CGColorSpace(name: CGColorSpace.sRGB)!,
                        bitmapInfo: CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)!

if args[3] == "-" {
    let out = FileHandle.standardOutput
    let count = Int(duration * fps)
    for frame in 0..<count {
        autoreleasepool {
            context.clear(CGRect(x: 0, y: 0, width: W, height: H))
            draw(Double(frame) / fps, in: context)
            out.write(Data(bytes: context.data!, count: W * H * 4))
        }
    }
} else {
    for moment in args[4].split(separator: ",").compactMap({ Double($0) }) {
        context.clear(CGRect(x: 0, y: 0, width: W, height: H))
        draw(moment, in: context)
        let rep = NSBitmapImageRep(cgImage: context.makeImage()!)
        try! rep.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: "\(args[3])/t\(moment).png"))
    }
}
