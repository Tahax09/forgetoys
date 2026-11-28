// SPDX-License-Identifier: MIT
// Compile alongside native/VisionText.swift. Optional --generate-fixtures renders expected.json.
import AppKit
import CoreText
import ImageIO
import UniformTypeIdentifiers

private let width = 1440
private let height = 360
private let outputCapacity = 64 * 1024
private let names: [UInt8: String] = [1: "english", 2: "italian", 3: "arabic"]
private let running: LduOcrStop = { _ in false }
private let cancelled: LduOcrStop = { _ in true }

private func generate(_ directory: URL, expected: [String: String]) throws {
    for (name, content) in expected {
        let ctx = CGContext(data: nil, width: width, height: height, bitsPerComponent: 8,
                            bytesPerRow: width, space: CGColorSpaceCreateDeviceGray(),
                            bitmapInfo: CGImageAlphaInfo.none.rawValue)!
        ctx.setFillColor(gray: 1, alpha: 1)
        ctx.fill(CGRect(x: 0, y: 0, width: width, height: height))
        let rtl = name == "arabic"
        let font = CTFontCreateWithName((rtl ? "Geeza Pro" : "Helvetica Neue") as CFString, 58, nil)
        let paragraph = NSMutableParagraphStyle()
        paragraph.baseWritingDirection = rtl ? .rightToLeft : .leftToRight
        for (index, line) in content.split(separator: "\n").enumerated() {
            let attributed = NSAttributedString(string: String(line), attributes: [
                NSAttributedString.Key(kCTFontAttributeName as String): font,
                .foregroundColor: NSColor.black,
                .paragraphStyle: paragraph,
            ])
            let ctLine = CTLineCreateWithAttributedString(attributed)
            let length = CTLineGetTypographicBounds(ctLine, nil, nil, nil)
            precondition(length < Double(width) - 120)
            let x = rtl ? CGFloat(Double(width) - 60 - length) : 60
            let y = CGFloat(238 - 108 * index)
            ctx.textPosition = CGPoint(x: x, y: y)
            CTLineDraw(ctLine, ctx)
        }
        let destination = CGImageDestinationCreateWithURL(directory.appendingPathComponent(name + ".png") as CFURL,
                                                          UTType.png.identifier as CFString, 1, nil)!
        CGImageDestinationAddImage(destination, ctx.makeImage()!, nil)
        precondition(CGImageDestinationFinalize(destination))
    }
}

@main
struct OcrVerification {
    static func main() throws {
        var args = Array(CommandLine.arguments.dropFirst())
        let directory = URL(fileURLWithPath: args.removeFirst(), isDirectory: true)
        let expected = try JSONDecoder().decode([String: String].self, from: Data(contentsOf: directory.appendingPathComponent("expected.json")))
        if args.contains("--generate-fixtures") {
            try generate(directory, expected: expected)
            return
        }
        let rtl = ocrRegion(from: CGPoint(x: 14.2, y: 21.5), to: CGPoint(x: -11, y: 0),
                            display: CGRect(x: 0, y: 0, width: 200, height: 120), scale: 2)!
        precondition(rtl.0 == CGRect(x: 0, y: 0, width: 14, height: 21.5) && rtl.1 == 28 && rtl.2 == 43)
        precondition(ocrRegion(from: .zero, to: CGPoint(x: 2000, y: 2000),
                               display: CGRect(x: 0, y: 0, width: 2000, height: 2000), scale: 2) == nil)
        precondition(ocrRegion(from: .zero, to: CGPoint(x: 2, y: 3),
                               display: CGRect(x: 0, y: 0, width: 200, height: 200), scale: 1) == nil)
        if !CGPreflightScreenCaptureAccess() {
            lduOcrRegion(1) { _, code, _, _, bytes in
                precondition(code == 1 && bytes == nil)
            }
            print("region-permission-denied=true")
        } else {
            print("region-permission-denied=untested (already allowed)")
        }

        let language = UInt8(args.first ?? "1")!
        let repetitions = Int(args.dropFirst().first ?? "1")!
        let name = names[language]!
        let mask = lduOcrLanguages()
        precondition(mask & (1 << language) != 0)
        let source = CGImageSourceCreateWithURL(directory.appendingPathComponent(name + ".png") as CFURL, nil)!
        let image = CGImageSourceCreateImageAtIndex(source, 0, nil)!
        precondition(image.width == width && image.height == height && image.bitsPerPixel == 8 && image.bytesPerRow == width)
        var data = image.dataProvider!.data! as Data
        let padded = args.contains("--max-raster")
        let rasterWidth = padded ? 3200 : width
        let rasterHeight = padded ? 2500 : height
        if padded {
            var page = Data(repeating: 255, count: rasterWidth * rasterHeight)
            for row in 0..<height {
                let target = row * rasterWidth
                let source = row * width
                page.replaceSubrange(target..<(target + width), with: data[source..<(source + width)])
            }
            data = page
        }
        var buffer = [UInt8](repeating: 0, count: outputCapacity)
        var count = 0
        let halted = data.withUnsafeBytes {
            lduOcrRecognize($0.bindMemory(to: UInt8.self).baseAddress!, rasterWidth, rasterHeight, language, nil,
                            cancelled, &buffer, outputCapacity, &count)
        }
        precondition(halted != 0 && count == 0)
        var timings: [Double] = []
        var text = ""
        for _ in 0..<repetitions {
            let start = DispatchTime.now().uptimeNanoseconds
            let code = data.withUnsafeBytes {
                lduOcrRecognize($0.bindMemory(to: UInt8.self).baseAddress!, rasterWidth, rasterHeight, language, nil,
                                running, &buffer, outputCapacity, &count)
            }
            timings.append(Double(DispatchTime.now().uptimeNanoseconds - start) / 1_000_000)
            precondition(code == 0)
            text = String(decoding: buffer.prefix(count), as: UTF8.self)
        }
        var usage = rusage()
        getrusage(RUSAGE_SELF, &usage)
        let result: [String: Any] = [
            "language": name, "reference": expected[name]!, "actual": text,
            "latency_ms": timings, "peak_rss_bytes": usage.ru_maxrss, "pixels": rasterWidth * rasterHeight
        ]
        print(String(decoding: try JSONSerialization.data(withJSONObject: result, options: [.sortedKeys]), as: UTF8.self))
    }
}
