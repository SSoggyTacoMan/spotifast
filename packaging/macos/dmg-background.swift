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
// appearances: black labels in light mode, white ones in dark mode.
let base: UInt32 = 0x6a3fd0
let blobs: [(x: Double, y: Double, radius: Double, rgb: UInt32, alpha: Double)] = [
  (110, 70, 340, 0xff4d8d, 0.95),
  (580, 90, 320, 0xff8a3d, 0.85),
  (430, 400, 380, 0x7c4dff, 0.9),
  (70, 430, 300, 0x1fb6d9, 0.75),
  (330, 215, 240, 0xd946ef, 0.55),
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
    offset: CGSize(width: 0, height: -1 * scale), blur: 8 * scale, color: color(0x1a0b3d, 0.45))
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
    colorsSpace: space, colors: [color(0x120626, 0), color(0x120626, 0.32)] as CFArray,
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
