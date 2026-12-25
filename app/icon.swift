// Draws the app icon: the square that ends a proof, half earned. Run by hand when it changes:
//   swift app/icon.swift app/Maths.icns
import AppKit

let out = URL(fileURLWithPath: CommandLine.arguments[1])
let set = FileManager.default.temporaryDirectory.appendingPathComponent("Maths.iconset")
try? FileManager.default.removeItem(at: set)
try FileManager.default.createDirectory(at: set, withIntermediateDirectories: true)

func colour(_ hex: Int) -> NSColor {
    NSColor(srgbRed: Double(hex >> 16 & 255) / 255, green: Double(hex >> 8 & 255) / 255, blue: Double(hex & 255) / 255, alpha: 1)
}

func draw(_ pixels: Int) -> Data {
    let bitmap = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: pixels, pixelsHigh: pixels, bitsPerSample: 8,
                                  samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
                                  bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: bitmap)
    let scale = CGFloat(pixels) / 1024
    let zoom = NSAffineTransform()
    zoom.scale(by: scale)
    zoom.concat()
    // The body's size and place in the 1024-point square are the ones macOS icons share.
    let body = NSBezierPath(roundedRect: NSRect(x: 100, y: 100, width: 824, height: 824), xRadius: 186, yRadius: 186)
    colour(0xffffff).setFill()
    body.fill()
    colour(0xdfe1e5).setStroke()
    body.lineWidth = 6
    body.stroke()
    let square = NSRect(x: 322, y: 322, width: 380, height: 380)
    colour(0x1c43b8).setFill()
    NSRect(x: square.minX, y: square.minY, width: square.width, height: square.height / 2).fill()
    colour(0x17191e).setStroke()
    let outline = NSBezierPath(rect: square)
    outline.lineWidth = 44
    outline.lineJoinStyle = .miter
    outline.stroke()
    return bitmap.representation(using: .png, properties: [:])!
}

for size in [16, 32, 128, 256, 512] {
    try draw(size).write(to: set.appendingPathComponent("icon_\(size)x\(size).png"))
    try draw(size * 2).write(to: set.appendingPathComponent("icon_\(size)x\(size)@2x.png"))
}
let pack = Process()
pack.executableURL = URL(fileURLWithPath: "/usr/bin/iconutil")
pack.arguments = ["-c", "icns", set.path, "-o", out.path]
try pack.run()
pack.waitUntilExit()
try FileManager.default.removeItem(at: set)
