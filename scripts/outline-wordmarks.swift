// SPDX-License-Identifier: MIT
import CoreGraphics
import CoreText
import Foundation

let input = CommandLine.arguments
guard input.count == 7,
      let size = Double(input[2]), let weight = Double(input[3]),
      let x = Double(input[4]), let y = Double(input[5]),
      let descriptor = (CTFontManagerCreateFontDescriptorsFromURL(
          URL(fileURLWithPath: input[1]) as CFURL
      ) as? [CTFontDescriptor])?.first
else {
    fatalError("Usage: swift outline-wordmarks.swift font size weight x y text")
}

// The OpenType weight axis is identified by its four-byte 'wght' tag.
let weighted = CTFontDescriptorCreateCopyWithVariation(descriptor, NSNumber(value: 0x77676874), weight)
let font = CTFontCreateWithFontDescriptor(weighted, size, nil)
let key = NSAttributedString.Key(kCTFontAttributeName as String)
let attributed = NSAttributedString(string: input[6], attributes: [key: font])
let line = CTLineCreateWithAttributedString(attributed)
let origin = x < 0 ? -x - CTLineGetTypographicBounds(line, nil, nil, nil) / 2 : x

func point(_ point: CGPoint, offset: CGPoint) -> String {
    String(format: "%.3f %.3f", origin + point.x + offset.x, y - point.y - offset.y)
}

for run in CTLineGetGlyphRuns(line) as! [CTRun] {
    for index in 0..<CTRunGetGlyphCount(run) {
        var glyph: CGGlyph = 0
        var offset = CGPoint.zero
        CTRunGetGlyphs(run, CFRange(location: index, length: 1), &glyph)
        CTRunGetPositions(run, CFRange(location: index, length: 1), &offset)
        guard let outline = CTFontCreatePathForGlyph(font, glyph, nil), !outline.isEmpty else {
            continue
        }
        var commands: [String] = []
        outline.applyWithBlock { element in
            let path = element.pointee
            switch path.type {
            case .moveToPoint: commands.append("M" + point(path.points[0], offset: offset))
            case .addLineToPoint: commands.append("L" + point(path.points[0], offset: offset))
            case .addQuadCurveToPoint:
                commands.append("Q" + point(path.points[0], offset: offset) + " " + point(path.points[1], offset: offset))
            case .addCurveToPoint:
                commands.append("C" + (0..<3).map { point(path.points[$0], offset: offset) }.joined(separator: " "))
            case .closeSubpath: commands.append("Z")
            @unknown default: fatalError("Unknown glyph path element")
            }
        }
        print(commands.joined())
    }
}
