// Draws the disk image window background as background.png and
// background@2x.png in OUTPUT_DIR. dmgbuild combines the pair into one HiDPI
// TIFF. Positions are in points from the top left and match the icon spots in
// dmg-settings.py; keep the two files in step.
//
// usage: xcrun swift dmg-background.swift OUTPUT_DIR
import CoreGraphics
import CoreText
import Foundation
import ImageIO

let width = 660.0
let height = 480.0
let appCenter = CGPoint(x: 170, y: 175)
let applicationsCenter = CGPoint(x: 490, y: 175)
let iconHalf = 56.0

// Mid-luminance colours keep Finder's icon labels readable in both
// appearances: black labels in light mode, white ones in dark mode. The
// greens come from the app icon.
let base: UInt32 = 0x1f7a4d
let blobs: [(x: Double, y: Double, radius: Double, rgb: UInt32, alpha: Double)] = [
  (90, 60, 360, 0x3ddc84, 0.9),
  (600, 70, 330, 0x16a34a, 0.85),
  (470, 420, 380, 0x0f9b8e, 0.9),
  (60, 440, 300, 0x84cc16, 0.6),
  (330, 200, 260, 0x22c55e, 0.5),
  (640, 300, 220, 0xfacc15, 0.28),
]

func color(_ rgb: UInt32, _ alpha: Double = 1) -> CGColor {
  CGColor(
    srgbRed: CGFloat((rgb >> 16) & 0xff) / 255,
    green: CGFloat((rgb >> 8) & 0xff) / 255,
    blue: CGFloat(rgb & 0xff) / 255,
    alpha: CGFloat(alpha))
}

let space = CGColorSpace(name: CGColorSpace.sRGB)!

func glow(_ context: CGContext, center: CGPoint, radius: Double, rgb: UInt32, alpha: Double) {
  let colors = [color(rgb, alpha), color(rgb, alpha * 0.45), color(rgb, 0)] as CFArray
  let gradient = CGGradient(colorsSpace: space, colors: colors, locations: [0, 0.5, 1])!
  context.drawRadialGradient(
    gradient, startCenter: center, startRadius: 0, endCenter: center, endRadius: radius,
    options: [])
}

func text(
  _ context: CGContext, _ string: String, size: Double, emphasized: Bool, alpha: Double,
  baseline: Double, scale: Double
) {
  let font = CTFontCreateUIFontForLanguage(emphasized ? .emphasizedSystem : .system, size, nil)!
  let attributes: [NSAttributedString.Key: Any] = [
    NSAttributedString.Key(kCTFontAttributeName as String): font,
    NSAttributedString.Key(kCTForegroundColorAttributeName as String): color(0xffffff, alpha),
  ]
  let line = CTLineCreateWithAttributedString(
    NSAttributedString(string: string, attributes: attributes))
  let lineWidth = CTLineGetTypographicBounds(line, nil, nil, nil)
  context.saveGState()
  context.setShadow(
    offset: CGSize(width: 0, height: -1 * scale), blur: 8 * scale, color: color(0x032015, 0.5))
  context.textMatrix = CGAffineTransform(scaleX: 1, y: -1)
  context.textPosition = CGPoint(x: (width - lineWidth) / 2, y: baseline)
  CTLineDraw(line, context)
  context.restoreGState()
}

func arrow(_ context: CGContext, scale: Double) {
  let start = CGPoint(x: appCenter.x + iconHalf + 30, y: appCenter.y)
  let end = CGPoint(x: applicationsCenter.x - iconHalf - 30, y: applicationsCenter.y)
  let control = CGPoint(x: (start.x + end.x) / 2, y: appCenter.y - 34)
  let angle = atan2(end.y - control.y, end.x - control.x)
  let path = CGMutablePath()
  path.move(to: start)
  path.addQuadCurve(to: end, control: control)
  for side in [-1.0, 1.0] {
    let wing = angle + .pi + side * 0.55
    path.move(to: CGPoint(x: end.x + 15 * cos(wing), y: end.y + 15 * sin(wing)))
    path.addLine(to: end)
  }
  context.saveGState()
  context.setShadow(offset: .zero, blur: 14 * scale, color: color(0xffffff, 0.55))
  context.setStrokeColor(color(0xffffff, 0.92))
  context.setLineWidth(4)
  context.setLineCap(.round)
  context.setLineJoin(.round)
  context.addPath(path)
  context.strokePath()
  context.restoreGState()
}

// A soft equalizer strip along the bottom edge, fading out at both ends.
func waveform(_ context: CGContext) {
  let bars = 66
  let spacing = width / Double(bars)
  for index in 0..<bars {
    let t = Double(index) / Double(bars - 1)
    let envelope = sin(t * .pi)
    let wave = 0.55 + 0.45 * sin(t * 19 + 1.3) * cos(t * 7.1)
    let barHeight = 8 + 46 * envelope * wave
    let x = spacing * Double(index) + spacing * 0.3
    let rect = CGRect(x: x, y: 432 - barHeight, width: spacing * 0.4, height: barHeight)
    context.setFillColor(color(0xffffff, 0.08 + 0.12 * envelope))
    context.addPath(
      CGPath(roundedRect: rect, cornerWidth: spacing * 0.2, cornerHeight: spacing * 0.2, transform: nil))
    context.fillPath()
  }
}

// A little grain stops the soft gradients from banding.
func grain(_ context: CGContext) {
  guard let data = context.data else { return }
  let bytes = data.bindMemory(to: UInt8.self, capacity: context.bytesPerRow * context.height)
  var state: UInt32 = 0x9e37_79b9
  for row in 0..<context.height {
    for column in 0..<context.width {
      state = state &* 1_664_525 &+ 1_013_904_223
      let noise = Int((state >> 24) & 0x0f) / 2 - 4
      let offset = row * context.bytesPerRow + column * 4
      for channel in 0..<3 {
        bytes[offset + channel] = UInt8(clamping: Int(bytes[offset + channel]) + noise)
      }
    }
  }
}

func render(scale: Double, to url: URL) {
  let pixelsWide = Int(width * scale)
  let pixelsHigh = Int(height * scale)
  guard
    let context = CGContext(
      data: nil, width: pixelsWide, height: pixelsHigh, bitsPerComponent: 8, bytesPerRow: 0,
      space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
  else { fatalError("could not create a \(pixelsWide)x\(pixelsHigh) bitmap") }
  context.translateBy(x: 0, y: CGFloat(pixelsHigh))
  context.scaleBy(x: scale, y: -scale)

  context.setFillColor(color(base))
  context.fill(CGRect(x: 0, y: 0, width: width, height: height))
  for blob in blobs {
    glow(
      context, center: CGPoint(x: blob.x, y: blob.y), radius: blob.radius, rgb: blob.rgb,
      alpha: blob.alpha)
  }
  // Soft light pools behind the two icons, then a gentle edge vignette.
  for center in [appCenter, applicationsCenter] {
    glow(context, center: center, radius: 120, rgb: 0xffffff, alpha: 0.16)
  }
  let vignette = CGGradient(
    colorsSpace: space, colors: [color(0x04261a, 0), color(0x04261a, 0.35)] as CFArray,
    locations: [0.55, 1])!
  let middle = CGPoint(x: width / 2, y: height / 2 - 20)
  context.drawRadialGradient(
    vignette, startCenter: middle, startRadius: 0, endCenter: middle, endRadius: width * 0.62,
    options: [.drawsAfterEndLocation])

  text(context, "Spotifast", size: 30, emphasized: true, alpha: 1, baseline: 58, scale: scale)
  text(
    context, "Drag Spotifast to Applications to install", size: 14, emphasized: false,
    alpha: 0.82, baseline: 86, scale: scale)
  arrow(context, scale: scale)

  context.setStrokeColor(color(0xffffff, 0.22))
  context.setLineWidth(1)
  context.move(to: CGPoint(x: 200, y: 280.5))
  context.addLine(to: CGPoint(x: 460, y: 280.5))
  context.strokePath()

  waveform(context)
  grain(context)

  guard let image = context.makeImage(),
    let destination = CGImageDestinationCreateWithURL(url as CFURL, "public.png" as CFString, 1, nil)
  else { fatalError("could not encode \(url.path)") }
  let dpi = 72 * scale
  let properties = [kCGImagePropertyDPIWidth: dpi, kCGImagePropertyDPIHeight: dpi] as CFDictionary
  CGImageDestinationAddImage(destination, image, properties)
  guard CGImageDestinationFinalize(destination) else { fatalError("could not write \(url.path)") }
}

guard CommandLine.arguments.count == 2 else {
  FileHandle.standardError.write("usage: dmg-background.swift OUTPUT_DIR\n".data(using: .utf8)!)
  exit(2)
}
let directory = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)
render(scale: 1, to: directory.appendingPathComponent("background.png"))
render(scale: 2, to: directory.appendingPathComponent("background@2x.png"))
