// SPDX-License-Identifier: MIT
import AppKit
import CoreML
import ScreenCaptureKit
import Vision

private let languageTags: [UInt8: String] = [1: "en-US", 2: "it-IT"]
private let outputLimit = 64 * 1024

private func recognitionRequest() -> VNRecognizeTextRequest {
    let request = VNRecognizeTextRequest()
    request.revision = VNRecognizeTextRequestRevision3
    // The fast revision is CPU-backed. Accurate-mode model initialization stalled on the lab Mac.
    request.recognitionLevel = .fast
    return request
}

@_cdecl("forgetoys_ocr_languages")
public func lduOcrLanguages() -> UInt8 {
    guard let supported = try? recognitionRequest().supportedRecognitionLanguages() else { return 0 }
    return languageTags.reduce(0) { mask, entry in
        supported.contains(entry.value) ? mask | (1 << entry.key) : mask
    }
}

func validOcrSize(_ width: Int, _ height: Int) -> Bool {
    width > 0 && height > 0 && width <= 4096 && height <= 4096 && width * height <= 8_000_000
}

public typealias LduOcrStop = @convention(c) (UnsafeRawPointer?) -> Bool

private func recognize(_ image: CGImage, _ tag: String, _ context: UnsafeRawPointer?, _ stop: LduOcrStop) throws -> String {
    let request = recognitionRequest()
    request.recognitionLanguages = [tag]
    request.usesLanguageCorrection = true
    for (stage, devices) in try request.supportedComputeStageDevices {
        guard let cpu = devices.first(where: { if case .cpu = $0 { return true }; return false })
        else { throw OcrBridgeError.computeUnavailable }
        request.setComputeDevice(cpu, for: stage)
    }
    let monitorQueue = DispatchQueue(label: "ForgeToys.OCR.cancel")
    let monitor = DispatchSource.makeTimerSource(queue: monitorQueue)
    monitor.schedule(deadline: .now(), repeating: .milliseconds(25))
    monitor.setEventHandler {
        if stop(context) { request.cancel() }
    }
    monitor.resume()
    defer {
        monitor.cancel()
        // The synchronous bridge owns the context until this queue is drained.
        monitorQueue.sync {}
    }

    try VNImageRequestHandler(cgImage: image).perform([request])
    var text = ""
    for observation in request.results ?? [] {
        guard let line = observation.topCandidates(1).first?.string else { continue }
        let separator = text.isEmpty ? "" : "\n"
        guard text.utf8.count + separator.utf8.count + line.utf8.count <= outputLimit else {
            throw OcrBridgeError.outputLimit
        }
        text += separator + line
    }
    return text
}

private enum OcrBridgeError: Error { case outputLimit, computeUnavailable }

/// Gray raster and cancellation context are borrowed only for this synchronous call.
/// Returns UTF-8 bytes in the caller's fixed buffer and never owns the caller's pointers.
@_cdecl("forgetoys_ocr_recognize")
public func lduOcrRecognize(_ bytes: UnsafePointer<UInt8>, _ width: Int, _ height: Int, _ language: UInt8,
                            _ context: UnsafeRawPointer?, _ stop: LduOcrStop,
                            _ output: UnsafeMutablePointer<UInt8>, _ capacity: Int,
                            _ count: UnsafeMutablePointer<Int>) -> UInt8 {
    count.pointee = 0
    guard validOcrSize(width, height), capacity == outputLimit else { return 2 }
    guard let tag = languageTags[language], lduOcrLanguages() & (1 << language) != 0 else { return 1 }
    guard !stop(context),
          let provider = CGDataProvider(data: Data(bytes: bytes, count: width * height) as CFData),
          let image = CGImage(width: width, height: height, bitsPerComponent: 8, bitsPerPixel: 8,
                              bytesPerRow: width, space: CGColorSpaceCreateDeviceGray(),
                              bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.none.rawValue),
                              provider: provider, decode: nil, shouldInterpolate: false, intent: .defaultIntent)
    else { return 2 }
    do {
        let text = try recognize(image, tag, context, stop)
        let utf8 = Array(text.utf8)
        utf8.withUnsafeBufferPointer { source in
            if let base = source.baseAddress { output.update(from: base, count: utf8.count) }
        }
        count.pointee = utf8.count
        return 0
    } catch OcrBridgeError.outputLimit {
        return 3
    } catch {
        return 2
    }
}

public typealias LduRegionResult = @convention(c) (UInt64, UInt8, Int, Int, UnsafePointer<UInt8>?) -> Void

// Cocoa and ScreenCaptureKit coordinates are in points here. The overlay uses a top-left origin.
func ocrRegion(from start: CGPoint, to end: CGPoint, display: CGRect, scale: CGFloat) -> (CGRect, Int, Int)? {
    let rectangle = CGRect(x: min(start.x, end.x), y: min(start.y, end.y),
                           width: abs(end.x - start.x), height: abs(end.y - start.y)).intersection(display)
    guard !rectangle.isEmpty, scale.isFinite, scale > 0 else { return nil }
    let left = ceil(rectangle.minX * scale)
    let top = ceil(rectangle.minY * scale)
    let pixels = CGRect(x: left, y: top,
                        width: floor(rectangle.maxX * scale) - left,
                        height: floor(rectangle.maxY * scale) - top)
    guard pixels.width >= 8, pixels.height >= 8, pixels.width <= 4096, pixels.height <= 4096,
          validOcrSize(Int(pixels.width), Int(pixels.height)) else { return nil }
    return (CGRect(x: pixels.minX / scale, y: pixels.minY / scale,
                   width: pixels.width / scale, height: pixels.height / scale),
            Int(pixels.width), Int(pixels.height))
}

private class SelectionPanel: NSPanel {
    override var canBecomeKey: Bool { true }
    override func cancelOperation(_ sender: Any?) {
        cancel?()
    }
    var cancel: (() -> Void)?
}

private class RegionView: NSView {
    override var isFlipped: Bool { true }
    private var start: CGPoint?
    private var current: CGPoint?
    var selected: ((CGPoint, CGPoint) -> Void)?

    private func point(_ event: NSEvent) -> CGPoint {
        convert(event.locationInWindow, from: nil)
    }

    override func mouseDown(with event: NSEvent) { start = point(event); current = start }
    override func mouseDragged(with event: NSEvent) { current = point(event); needsDisplay = true }
    override func mouseUp(with event: NSEvent) {
        if let start { selected?(start, point(event)) }
    }

    override func draw(_ dirtyRect: NSRect) {
        NSColor.black.withAlphaComponent(0.24).setFill()
        dirtyRect.fill(using: .copy)
        if let start, let current {
            let rect = CGRect(x: min(start.x, current.x), y: min(start.y, current.y),
                              width: abs(current.x - start.x), height: abs(current.y - start.y))
            NSColor.selectedControlColor.withAlphaComponent(0.36).setFill()
            rect.fill()
            NSColor.selectedControlColor.setStroke()
            NSBezierPath(rect: rect).stroke()
        }
    }
}

@MainActor
private final class RegionCapture {
    let ticket: UInt64
    private let callback: LduRegionResult
    private var panel: SelectionPanel?
    private var task: Task<Void, Never>?
    private var cancelled = false

    init(_ ticket: UInt64, _ callback: @escaping LduRegionResult) {
        self.ticket = ticket
        self.callback = callback
    }

    func show(on screen: NSScreen) {
        guard let screenId = screen.deviceDescription[NSDeviceDescriptionKey("NSScreenNumber")] as? NSNumber
        else { finish(2); return }
        let panel = SelectionPanel(contentRect: screen.frame, styleMask: [.borderless],
                                   backing: .buffered, defer: false, screen: screen)
        panel.setFrame(screen.frame, display: false)
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.level = .screenSaver
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary]
        panel.isReleasedWhenClosed = false
        let view = RegionView(frame: CGRect(origin: .zero, size: screen.frame.size))
        view.selected = { [weak self] start, end in
            self?.capture(from: start, to: end, bounds: view.bounds,
                          scale: screen.backingScaleFactor, screenId: screenId.uint32Value)
        }
        panel.contentView = view
        panel.cancel = { [weak self] in self?.cancel() }
        self.panel = panel
        panel.makeKeyAndOrderFront(nil)
    }

    func cancel() {
        cancelled = true
        if let task { task.cancel() } else { finish(3) }
    }

    private func closePanel() {
        (panel?.contentView as? RegionView)?.selected = nil
        panel?.orderOut(nil)
        panel = nil
    }

    private func capture(from start: CGPoint, to end: CGPoint, bounds: CGRect, scale: CGFloat, screenId: UInt32) {
        closePanel()
        guard let (rectangle, width, height) = ocrRegion(from: start, to: end, display: bounds, scale: scale)
        else { finish(4); return }
        task = Task { @MainActor in
            do {
                let content = try await SCShareableContent.excludingDesktopWindows(false, onScreenWindowsOnly: true)
                try Task.checkCancellation()
                guard let display = content.displays.first(where: { $0.displayID == screenId })
                else { finish(2); return }
                let filter = SCContentFilter(display: display, excludingWindows: [])
                guard filter.contentRect.size == bounds.size, CGFloat(filter.pointPixelScale) == scale
                else { finish(2); return }
                let configuration = SCStreamConfiguration()
                configuration.sourceRect = rectangle
                configuration.width = width
                configuration.height = height
                configuration.showsCursor = false
                configuration.capturesAudio = false
                let image = try await SCScreenshotManager.captureImage(contentFilter: filter, configuration: configuration)
                try Task.checkCancellation()
                guard image.width == width, image.height == height else { finish(2); return }
                var gray = [UInt8](repeating: 0, count: width * height)
                let drawn = gray.withUnsafeMutableBytes { storage in
                    guard let raster = CGContext(data: storage.baseAddress, width: width, height: height,
                                                bitsPerComponent: 8, bytesPerRow: width,
                                                space: CGColorSpaceCreateDeviceGray(),
                                                bitmapInfo: CGImageAlphaInfo.none.rawValue) else { return false }
                    raster.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
                    return true
                }
                guard drawn else { finish(2); return }
                finish(0, width, height, gray)
            } catch {
                finish(cancelled ? 3 : (CGPreflightScreenCaptureAccess() ? 2 : 1))
            }
        }
    }

    private func finish(_ code: UInt8, _ width: Int = 0, _ height: Int = 0, _ data: [UInt8] = []) {
        closePanel()
        task = nil
        activeRegion = nil
        data.withUnsafeBufferPointer { callback(ticket, code, width, height, $0.baseAddress) }
    }
}

@MainActor private var activeRegion: RegionCapture?

@_cdecl("forgetoys_ocr_region")
@MainActor
public func lduOcrRegion(_ ticket: UInt64, _ callback: @escaping LduRegionResult) {
    guard activeRegion == nil else { callback(ticket, 2, 0, 0, nil); return }
    guard CGPreflightScreenCaptureAccess() else { callback(ticket, 1, 0, 0, nil); return }
    guard let screen = NSScreen.screens.first(where: { $0.frame.contains(NSEvent.mouseLocation) })
    else { callback(ticket, 2, 0, 0, nil); return }
    let capture = RegionCapture(ticket, callback)
    activeRegion = capture
    capture.show(on: screen)
}

@_cdecl("forgetoys_ocr_cancel_region")
@MainActor
public func lduOcrCancelRegion(_ ticket: UInt64) {
    if activeRegion?.ticket == ticket { activeRegion?.cancel() }
}
