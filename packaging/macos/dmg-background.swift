// Draws the disk image window background as background.png and
// background@2x.png in OUTPUT_DIR. dmgbuild combines the pair into one HiDPI
// TIFF. Positions are in points from the top left and match the icon spots in
// dmg-settings.py; keep the two files in step.
//
// usage: xcrun swift dmg-background.swift OUTPUT_DIR
import AppKit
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
// Elliptical colour pools, smeared through a slow warp field like the
// Kawarp backdrop behind the lyrics.
let blobs:
  [(x: Double, y: Double, rx: Double, ry: Double, angle: Double, rgb: UInt32, alpha: Double)] = [
    (90, 60, 380, 250, 0.5, 0x3ddc84, 0.9),
    (600, 70, 340, 230, -0.4, 0x16a34a, 0.85),
    (470, 420, 400, 260, 0.25, 0x0f9b8e, 0.9),
    (60, 440, 320, 220, -0.6, 0x84cc16, 0.6),
    (330, 210, 300, 150, 0.15, 0x22c55e, 0.5),
    (640, 300, 240, 170, 1.1, 0xfacc15, 0.26),
    (250, 330, 260, 120, -0.2, 0x0b5d3b, 0.35),
    (380, 40, 220, 110, 0.0, 0xa7f3d0, 0.22),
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

func roundedFont(size: Double, weight: NSFont.Weight) -> CTFont {
  let plain = NSFont.systemFont(ofSize: size, weight: weight)
  guard let descriptor = plain.fontDescriptor.withDesign(.rounded),
    let rounded = NSFont(descriptor: descriptor, size: size)
  else { return plain as CTFont }
  return rounded as CTFont
}

func text(
  _ context: CGContext, _ string: String, size: Double, weight: NSFont.Weight, tracking: Double,
  alpha: Double, baseline: Double, scale: Double
) {
  let attributes: [NSAttributedString.Key: Any] = [
    NSAttributedString.Key(kCTFontAttributeName as String): roundedFont(size: size, weight: weight),
    NSAttributedString.Key(kCTForegroundColorAttributeName as String): color(0xffffff, alpha),
    NSAttributedString.Key(kCTKernAttributeName as String): tracking,
  ]
  let line = CTLineCreateWithAttributedString(
    NSAttributedString(string: string, attributes: attributes))
  // The kern also follows the last glyph; leave it out when centring.
  let lineWidth = CTLineGetTypographicBounds(line, nil, nil, nil) - tracking
  context.saveGState()
  context.setShadow(
    offset: CGSize(width: 0, height: -1.5 * scale), blur: 10 * scale, color: color(0x032015, 0.45))
  context.textMatrix = CGAffineTransform(scaleX: 1, y: -1)
  context.textPosition = CGPoint(x: (width - lineWidth) / 2, y: baseline)
  CTLineDraw(line, context)
  context.restoreGState()
}

// A curved stroke that thickens and brightens towards a rounded, filled head.
func arrow(_ context: CGContext, scale: Double) {
  let start = CGPoint(x: appCenter.x + iconHalf + 30, y: appCenter.y + 4)
  let tip = CGPoint(x: applicationsCenter.x - iconHalf - 26, y: applicationsCenter.y + 4)
  let control = CGPoint(x: (start.x + tip.x) / 2, y: appCenter.y - 40)
  let tangentAngle = atan2(tip.y - control.y, tip.x - control.x)
  let headLength = 17.0
  let end = CGPoint(
    x: tip.x - headLength * 0.8 * cos(tangentAngle), y: tip.y - headLength * 0.8 * sin(tangentAngle))

  func point(_ t: Double) -> CGPoint {
    let u = 1 - t
    return CGPoint(
      x: u * u * start.x + 2 * u * t * control.x + t * t * end.x,
      y: u * u * start.y + 2 * u * t * control.y + t * t * end.y)
  }
  let steps = 64
  var left: [CGPoint] = []
  var right: [CGPoint] = []
  for index in 0...steps {
    let t = Double(index) / Double(steps)
    let here = point(t)
    let ahead = point(min(t + 0.01, 1))
    let behind = point(max(t - 0.01, 0))
    let angle = atan2(ahead.y - behind.y, ahead.x - behind.x)
    let half = 1.2 + 1.6 * t
    left.append(CGPoint(x: here.x - half * sin(angle), y: here.y + half * cos(angle)))
    right.append(CGPoint(x: here.x + half * sin(angle), y: here.y - half * cos(angle)))
  }
  let body = CGMutablePath()
  body.addLines(between: left + right.reversed())
  body.closeSubpath()

  let head = CGMutablePath()
  head.move(to: tip)
  for side in [-1.0, 1.0] {
    let wing = tangentAngle + .pi + side * 0.5
    head.addLine(to: CGPoint(x: tip.x + headLength * cos(wing), y: tip.y + headLength * sin(wing)))
  }
  head.closeSubpath()

  context.saveGState()
  context.setShadow(offset: .zero, blur: 16 * scale, color: color(0xffffff, 0.6))
  context.beginTransparencyLayer(auxiliaryInfo: nil)
  context.setFillColor(color(0xffffff))
  context.setStrokeColor(color(0xffffff))
  context.addPath(body)
  context.fillPath()
  context.setLineWidth(3.5)
  context.setLineJoin(.round)
  context.addPath(head)
  context.drawPath(using: .fillStroke)
  // Fade the tail in so the arrow reads as moving towards Applications.
  context.setBlendMode(.sourceIn)
  let fade = CGGradient(
    colorsSpace: space, colors: [color(0xffffff, 0.2), color(0xffffff, 0.95)] as CFArray,
    locations: [0, 0.7])!
  context.drawLinearGradient(
    fade, start: CGPoint(x: start.x, y: 0), end: CGPoint(x: tip.x, y: 0),
    options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
  context.endTransparencyLayer()
  context.restoreGState()
}

// Paints the colour pools pixel by pixel, sampling each pixel at a warped
// position so the pools bend into each other instead of sitting as circles.
func kawarp(_ context: CGContext, scale: Double) {
  guard let data = context.data else { return }
  let bytes = data.bindMemory(to: UInt8.self, capacity: context.bytesPerRow * context.height)
  func channels(_ rgb: UInt32) -> (Double, Double, Double) {
    (Double((rgb >> 16) & 0xff), Double((rgb >> 8) & 0xff), Double(rgb & 0xff))
  }
  let pools = blobs.map { blob in
    (blob.x, blob.y, 1 / blob.rx, 1 / blob.ry, cos(blob.angle), sin(blob.angle),
     channels(blob.rgb), blob.alpha)
  }
  let background = channels(base)
  for row in 0..<context.height {
    let y = (Double(row) + 0.5) / scale
    for column in 0..<context.width {
      let x = (Double(column) + 0.5) / scale
      let wx = x + 42 * sin(y * 0.010 + 1.7) + 16 * sin((x + y) * 0.021 + 0.4)
      let wy = y + 36 * cos(x * 0.008 + 0.6) + 14 * sin((x - y) * 0.018 + 2.1)
      var (r, g, b) = background
      for (px, py, irx, iry, c, s, rgb, alpha) in pools {
        let dx = wx - px
        let dy = wy - py
        let u = (dx * c + dy * s) * irx
        let v = (dy * c - dx * s) * iry
        let distance = u * u + v * v
        if distance > 2.2 { continue }
        let weight = alpha * exp(-3 * distance)
        r += (rgb.0 - r) * weight
        g += (rgb.1 - g) * weight
        b += (rgb.2 - b) * weight
      }
      let offset = row * context.bytesPerRow + column * 4
      bytes[offset] = UInt8(clamping: Int(r.rounded()))
      bytes[offset + 1] = UInt8(clamping: Int(g.rounded()))
      bytes[offset + 2] = UInt8(clamping: Int(b.rounded()))
      bytes[offset + 3] = 255
    }
  }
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
  kawarp(context, scale: scale)
  context.translateBy(x: 0, y: CGFloat(pixelsHigh))
  context.scaleBy(x: scale, y: -scale)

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

  text(
    context, "Spotifast", size: 34, weight: .heavy, tracking: -0.6, alpha: 1, baseline: 60,
    scale: scale)
  text(
    context, "Drag Spotifast to Applications to install", size: 14, weight: .medium,
    tracking: 0.1, alpha: 0.85, baseline: 88, scale: scale)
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
