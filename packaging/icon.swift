// Draws the icon: the monitor of the game, with an aircraft on its radar.
// `icons.sh` runs it.
import AppKit

let side = 1024
let space = CGColorSpace(name: CGColorSpace.sRGB)!
let c = CGContext(data: nil, width: side, height: side, bitsPerComponent: 8, bytesPerRow: 0, space: space,
                  bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
// From the top left, like the sprites.
c.translateBy(x: 0, y: CGFloat(side))
c.scaleBy(x: 1, y: -1)

func rgb(_ r: Double, _ g: Double, _ b: Double, _ a: Double = 1) -> CGColor {
    CGColor(colorSpace: space, components: [r, g, b, a])!
}
func round(_ rect: CGRect, _ radius: CGFloat) -> CGPath {
    CGPath(roundedRect: rect, cornerWidth: radius, cornerHeight: radius, transform: nil)
}
func fade(_ path: CGPath, _ colors: [CGColor], from: CGPoint, to: CGPoint) {
    c.saveGState()
    c.addPath(path)
    c.clip()
    c.drawLinearGradient(CGGradient(colorsSpace: space, colors: colors as CFArray, locations: nil)!,
                         start: from, end: to, options: [])
    c.restoreGState()
}

// The casing, on the grid that macOS uses for icons.
let body = CGRect(x: 100, y: 100, width: 824, height: 824)
let casing = round(body, 186)
c.saveGState()
c.setShadow(offset: CGSize(width: 0, height: -12), blur: 24, color: rgb(0, 0, 0, 0.35))
c.addPath(casing)
c.setFillColor(rgb(0.13, 0.13, 0.15))
c.fillPath()
c.restoreGState()
fade(casing, [rgb(0.30, 0.30, 0.34), rgb(0.11, 0.11, 0.13)], from: CGPoint(x: 0, y: 100), to: CGPoint(x: 0, y: 924))
c.addPath(round(body.insetBy(dx: 4, dy: 4), 182))
c.setStrokeColor(rgb(1, 1, 1, 0.16))
c.setLineWidth(6)
c.strokePath()

// The glass bulges, so its sides do too.
let glass = CGMutablePath()
let (l, t, r, b, k, bulge) = (184.0, 184.0, 840.0, 756.0, 84.0, 16.0)
glass.move(to: CGPoint(x: l + k, y: t))
glass.addQuadCurve(to: CGPoint(x: r - k, y: t), control: CGPoint(x: 512, y: t - bulge))
glass.addQuadCurve(to: CGPoint(x: r, y: t + k), control: CGPoint(x: r, y: t))
glass.addQuadCurve(to: CGPoint(x: r, y: b - k), control: CGPoint(x: r + bulge, y: (t + b) / 2))
glass.addQuadCurve(to: CGPoint(x: r - k, y: b), control: CGPoint(x: r, y: b))
glass.addQuadCurve(to: CGPoint(x: l + k, y: b), control: CGPoint(x: 512, y: b + bulge))
glass.addQuadCurve(to: CGPoint(x: l, y: b - k), control: CGPoint(x: l, y: b))
glass.addQuadCurve(to: CGPoint(x: l, y: t + k), control: CGPoint(x: l - bulge, y: (t + b) / 2))
glass.addQuadCurve(to: CGPoint(x: l + k, y: t), control: CGPoint(x: l, y: t))
c.addPath(glass)
c.setStrokeColor(rgb(0.03, 0.03, 0.04))
c.setLineWidth(34)
c.strokePath()

let green = (0.27, 1.0, 0.72)
func lime(_ a: Double) -> CGColor { rgb(green.0, green.1, green.2, a) }
let middle = CGPoint(x: 512, y: 470)
c.saveGState()
c.addPath(glass)
c.clip()
c.drawRadialGradient(CGGradient(colorsSpace: space, colors: [rgb(0.04, 0.20, 0.17), rgb(0.01, 0.03, 0.045)] as CFArray,
                                locations: nil)!,
                     startCenter: middle, startRadius: 0, endCenter: middle, endRadius: 460, options: .drawsAfterEndLocation)
// The sweep, brightest where it is now.
c.setShouldAntialias(false)
for step in 0..<70 {
    let angle = -0.35 - Double(step) * 0.016
    c.move(to: middle)
    c.addArc(center: middle, radius: 520, startAngle: angle - 0.016, endAngle: angle, clockwise: false)
    c.setFillColor(lime(0.34 * pow(1 - Double(step) / 70, 1.6)))
    c.fillPath()
}
c.setShouldAntialias(true)
c.setLineWidth(7)
c.setStrokeColor(lime(0.42))
for radius in [120.0, 232.0, 344.0] {
    c.strokeEllipse(in: CGRect(x: middle.x - radius, y: middle.y - radius, width: 2 * radius, height: 2 * radius))
}
c.setLineWidth(4)
c.setStrokeColor(lime(0.25))
c.move(to: CGPoint(x: 0, y: middle.y)); c.addLine(to: CGPoint(x: 1024, y: middle.y))
c.move(to: CGPoint(x: middle.x, y: 0)); c.addLine(to: CGPoint(x: middle.x, y: 1024))
c.strokePath()

// The HEAVY of `src/sprite.rs`, whose right half mirrors the left.
let half = [
    ".........#", "........##", "........#o", "........##", "........##", "........##", ".......###",
    "......####", "....######", "..########", ".#########", "+##.##.###", "....#...##", "........##",
    "........##", ".......###", ".....#####", ".....##.##", ".........#",
]
let cell = 22.0
let left = middle.x - 9.5 * cell, top = middle.y - 9.5 * cell
func plane(_ paint: (Character, Int) -> CGColor?) {
    for (row, line) in half.enumerated() {
        let cells = Array(line)
        for column in 0..<19 {
            guard let color = paint(cells[column < 10 ? column : 18 - column], row) else { continue }
            c.setFillColor(color)
            c.fill(CGRect(x: left + Double(column) * cell, y: top + Double(row) * cell, width: cell + 0.5, height: cell + 0.5))
        }
    }
}
c.saveGState()
c.setShadow(offset: .zero, blur: 60, color: rgb(0.35, 0.65, 1.0, 1))
c.beginTransparencyLayer(auxiliaryInfo: nil)
plane { mark, _ in mark == "." ? nil : rgb(0.82, 0.92, 1.0) }
c.endTransparencyLayer()
c.restoreGState()
plane { mark, _ in mark == "o" ? rgb(0.10, 0.22, 0.42) : mark == "+" ? rgb(1.0, 0.45, 0.75) : nil }

// Scanlines, and light from a window on the glass.
c.setFillColor(rgb(0, 0, 0, 0.16))
for y in stride(from: 160.0, to: 790.0, by: 11.0) { c.fill(CGRect(x: 0, y: y, width: 1024, height: 4)) }
c.drawRadialGradient(CGGradient(colorsSpace: space, colors: [rgb(0.8, 0.9, 1, 0.22), rgb(0.8, 0.9, 1, 0)] as CFArray,
                                locations: nil)!,
                     startCenter: CGPoint(x: 290, y: 190), startRadius: 0, endCenter: CGPoint(x: 290, y: 190), endRadius: 330,
                     options: [])
c.restoreGState()

// The lamp, and the slots of the speaker.
c.saveGState()
c.setShadow(offset: .zero, blur: 34, color: lime(1))
c.setFillColor(lime(1))
c.fill(CGRect(x: 716, y: 826, width: 34, height: 34))
c.restoreGState()
c.setFillColor(rgb(0, 0, 0, 0.5))
for slot in 0..<6 { c.addPath(round(CGRect(x: 280 + Double(slot) * 34, y: 822, width: 14, height: 42), 7)) }
c.fillPath()

let image = NSBitmapImageRep(cgImage: c.makeImage()!)
try! image.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: CommandLine.arguments[1]))
