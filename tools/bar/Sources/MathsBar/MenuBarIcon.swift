import AppKit

/// The menu bar icon, with no text beside it: the integral sign of the app icon inside a ring
/// that fills with the day's progress, or with a crescent moon on a day off.
/// A template image, so macOS draws it in the menu bar's own colour.
enum MenuBarIcon {
    private static var cache: [Int: NSImage] = [:]
    /// The ring moves in 48 steps, 7.5 degrees each, so few images are ever drawn.
    private static let steps = 48

    /// - Parameter progress: the share of today's work done, from 0 to 1; nil on a day with no blocks.
    static func image(progress: Double?) -> NSImage {
        let key = progress.map { Int(($0 * Double(steps)).rounded()) } ?? -1
        if let image = cache[key] { return image }
        let image = NSImage(size: NSSize(width: 18, height: 18), flipped: false) { _ in
            guard let ctx = NSGraphicsContext.current?.cgContext else { return false }
            let center = CGPoint(x: 9, y: 9)
            let radius: CGFloat = 7.7
            ctx.setLineWidth(1.7)
            ctx.setLineCap(.round)
            // The track is faint; macOS keeps a template image's transparency.
            ctx.setStrokeColor(NSColor.black.withAlphaComponent(0.3).cgColor)
            ctx.addArc(center: center, radius: radius, startAngle: 0, endAngle: .pi * 2, clockwise: false)
            ctx.strokePath()
            if key > 0 {
                let fraction = CGFloat(min(key, steps)) / CGFloat(steps)
                ctx.setStrokeColor(NSColor.black.cgColor)
                // From twelve o'clock, clockwise, as on the app icon.
                ctx.addArc(center: center, radius: radius, startAngle: .pi / 2,
                           endAngle: .pi / 2 - fraction * 2 * .pi, clockwise: true)
                ctx.strokePath()
            }
            let rest = key < 0
            drawIntegral(in: ctx, at: rest ? CGPoint(x: 8.3, y: 8.6) : center)
            if rest { drawMoon(in: ctx, at: CGPoint(x: 14.2, y: 14.2), radius: 4.4) }
            return true
        }
        image.isTemplate = true
        image.accessibilityDescription = progress.map {
            "MathsBar, \(Int(($0 * 100).rounded())) percent of today done"
        } ?? "MathsBar, a day off"
        cache[key] = image
        return image
    }

    private static func drawIntegral(in ctx: CGContext, at center: CGPoint) {
        let size: CGFloat = 12.5
        let descriptor = NSFont.systemFont(ofSize: size, weight: .heavy).fontDescriptor.withDesign(.serif)
        let font = descriptor.flatMap { NSFont(descriptor: $0, size: size) } ?? .systemFont(ofSize: size, weight: .heavy)
        let line = CTLineCreateWithAttributedString(NSAttributedString(
            string: "\u{222B}", attributes: [.font: font, .foregroundColor: NSColor.black]))
        let bounds = CTLineGetBoundsWithOptions(line, .useGlyphPathBounds)
        ctx.textPosition = CGPoint(x: center.x - bounds.midX, y: center.y - bounds.midY)
        CTLineDraw(line, ctx)
    }

    /// A crescent in a cleared disc, so it stands apart from the ring it overlaps.
    private static func drawMoon(in ctx: CGContext, at center: CGPoint, radius: CGFloat) {
        func disc(_ c: CGPoint, _ r: CGFloat) -> CGRect { CGRect(x: c.x - r, y: c.y - r, width: 2 * r, height: 2 * r) }
        ctx.setBlendMode(.clear)
        ctx.fillEllipse(in: disc(center, radius + 1.2))
        ctx.setBlendMode(.normal)
        ctx.setFillColor(NSColor.black.cgColor)
        ctx.fillEllipse(in: disc(center, radius))
        ctx.setBlendMode(.clear)
        ctx.fillEllipse(in: disc(CGPoint(x: center.x + 2.4, y: center.y + 1.6), radius))
        ctx.setBlendMode(.normal)
    }
}
