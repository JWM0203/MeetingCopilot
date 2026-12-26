// Render a Retina-aware Finder background. The two actual icons and their
// localized labels are drawn by Finder, not baked into the image.
import AppKit

let width = 640, height = 380
let output = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)
let edition = CommandLine.arguments[2]
let blue = NSColor(srgbRed: 0.10, green: 0.38, blue: 0.89, alpha: 1)
let ink = NSColor(srgbRed: 0.055, green: 0.13, blue: 0.26, alpha: 1)
let muted = NSColor(srgbRed: 0.24, green: 0.33, blue: 0.47, alpha: 1)

func label(_ text: String, y: CGFloat, size: CGFloat, weight: NSFont.Weight, color: NSColor) {
    let line = NSAttributedString(string: text, attributes: [
        .font: NSFont.systemFont(ofSize: size, weight: weight), .foregroundColor: color
    ])
    let bounds = line.size()
    line.draw(at: NSPoint(x: (CGFloat(width) - bounds.width) / 2,
                          y: CGFloat(height) - y - bounds.height / 2))
}

for scale in [1, 2] {
    let bitmap = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: width * scale,
        pixelsHigh: height * scale, bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true,
        isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    let context = NSGraphicsContext(bitmapImageRep: bitmap)!
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = context
    context.cgContext.scaleBy(x: CGFloat(scale), y: CGFloat(scale))

    let canvas = NSRect(x: 0, y: 0, width: CGFloat(width), height: CGFloat(height))
    let ice = NSColor(srgbRed: 0.89, green: 0.93, blue: 1, alpha: 1)
    NSGradient(starting: ice, ending: .white)!.draw(in: canvas, angle: 90)
    // A pair of short waveforms echoes the application icon.
    let heights: [CGFloat] = [5, 9, 14, 7, 20, 32, 18, 41, 26, 12, 17, 8, 5]
    for (i, h) in heights.enumerated() {
        blue.withAlphaComponent(0.18 + CGFloat(i) * 0.035).setFill()
        let x = 62 + CGFloat(i) * 8
        for left in [x, CGFloat(width) - x - 4] {
            NSBezierPath(roundedRect: NSRect(x: left, y: 325 - h / 2, width: 4, height: h),
                         xRadius: 2, yRadius: 2).fill()
        }
    }
    label("MeetingCopilot", y: 44, size: 28, weight: .bold, color: ink)
    label(edition, y: 74, size: 13, weight: .medium, color: muted)

    let arrow = NSBezierPath()
    arrow.lineWidth = 5
    arrow.lineJoinStyle = .round
    arrow.lineCapStyle = .round
    arrow.move(to: NSPoint(x: 288, y: 202))
    arrow.line(to: NSPoint(x: 352, y: 202))
    arrow.move(to: NSPoint(x: 334, y: 220))
    arrow.line(to: NSPoint(x: 352, y: 202))
    arrow.line(to: NSPoint(x: 334, y: 184))
    blue.setStroke()
    arrow.stroke()

    label("将 MeetingCopilot 拖入「应用程序」", y: 309, size: 16, weight: .semibold, color: ink)
    label("Drag MeetingCopilot to Applications", y: 335, size: 14, weight: .regular, color: muted)
    NSGraphicsContext.restoreGraphicsState()
    let file = scale == 1 ? "install.png" : "install@2x.png"
    try bitmap.representation(using: .png, properties: [:])!.write(to: output.appendingPathComponent(file))
}
