// SPDX-License-Identifier: MIT
import AppKit

public typealias LduRulerEvent = @convention(c) (UInt64, UInt8, UnsafePointer<Double>?) -> Void

final class RulerCanvas: NSView {
    override var isFlipped: Bool { true }
    override var acceptsFirstResponder: Bool { true }
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    var anchor: CGPoint?
    var cursor: CGPoint
    var didSelect: ((CGPoint, CGPoint) -> Void)?
    var didCancel: (() -> Void)?
    private let mode: UInt8
    private let step: CGSize

    init(size: CGSize, backing: CGSize, mode: UInt8) {
        cursor = CGPoint(x: size.width / 2, y: size.height / 2)
        self.mode = mode
        step = CGSize(width: size.width / backing.width, height: size.height / backing.height)
        super.init(frame: CGRect(origin: .zero, size: size))
        setAccessibilityElement(true)
        setAccessibilityRole(.group)
        setAccessibilityLabel("Screen Ruler selection")
        setAccessibilityHelp("Move with arrow keys. Hold Shift to move ten backing pixels. Press Space or Return to set each point. Escape cancels.")
        updateAccessibility()
    }

    required init?(coder: NSCoder) { nil }

    override func resetCursorRects() { addCursorRect(bounds, cursor: .crosshair) }

    private func updateAccessibility() {
        let x = Int((cursor.x / step.width).rounded())
        let y = Int((cursor.y / step.height).rounded())
        let next = anchor == nil ? "First point" : "Second point"
        setAccessibilityValue("\(next), x \(x), y \(y) backing pixels")
    }

    override func keyDown(with event: NSEvent) {
        let multiplier: CGFloat = event.modifierFlags.contains(.shift) ? 10 : 1
        switch event.keyCode {
        case 53: didCancel?(); return
        case 36, 49, 76:
            if let anchor { didSelect?(anchor, cursor); return }
            anchor = cursor
        case 123: cursor.x -= multiplier * step.width
        case 124: cursor.x += multiplier * step.width
        case 125: cursor.y += multiplier * step.height
        case 126: cursor.y -= multiplier * step.height
        default: super.keyDown(with: event); return
        }
        cursor.x = min(max(cursor.x, bounds.minX), bounds.maxX)
        cursor.y = min(max(cursor.y, bounds.minY), bounds.maxY)
        updateAccessibility()
        NSAccessibility.post(element: self, notification: .valueChanged)
        needsDisplay = true
    }

    override func cancelOperation(_ sender: Any?) { didCancel?() }

    private func point(_ event: NSEvent) -> CGPoint { convert(event.locationInWindow, from: nil) }

    override func mouseDown(with event: NSEvent) {
        cursor = point(event)
        anchor = cursor
        needsDisplay = true
    }

    override func mouseDragged(with event: NSEvent) {
        cursor = point(event)
        needsDisplay = true
    }

    override func mouseUp(with event: NSEvent) {
        if let anchor { didSelect?(anchor, point(event)) }
    }

    override func draw(_ dirtyRect: CGRect) {
        NSColor.black.withAlphaComponent(0.08).setFill()
        dirtyRect.fill(using: .copy)
        let path = NSBezierPath()
        path.move(to: CGPoint(x: cursor.x - 8, y: cursor.y))
        path.line(to: CGPoint(x: cursor.x + 8, y: cursor.y))
        path.move(to: CGPoint(x: cursor.x, y: cursor.y - 8))
        path.line(to: CGPoint(x: cursor.x, y: cursor.y + 8))
        if let anchor {
            if mode == 2 {
                path.appendRect(CGRect(x: min(anchor.x, cursor.x), y: min(anchor.y, cursor.y),
                                       width: abs(anchor.x - cursor.x), height: abs(anchor.y - cursor.y)))
            } else {
                let end: CGPoint
                switch mode {
                case 0: end = CGPoint(x: cursor.x, y: anchor.y)
                case 1: end = CGPoint(x: anchor.x, y: cursor.y)
                default: end = cursor
                }
                path.move(to: anchor)
                path.line(to: end)
            }
        }
        NSColor.black.setStroke()
        path.lineWidth = 3
        path.stroke()
        NSColor.white.setStroke()
        path.lineWidth = 1
        path.stroke()
    }
}

final class RulerPanel: NSPanel {
    override var canBecomeKey: Bool { true }
}

@MainActor
final class ScreenRulerOverlay: NSObject, NSWindowDelegate {
    static private(set) var active: ScreenRulerOverlay?

    let ticket: UInt64
    let panel: RulerPanel
    let canvas: RulerCanvas
    private let frame: CGRect
    private let backing: CGSize
    private let displayID: CGDirectDisplayID
    private let rotation: Double
    private let emit: LduRulerEvent
    private weak var previous: NSWindow?
    private var timer: Timer?
    private var focusTimer: Timer?
    private var prepared = false
    private var opened = false

    private init(ticket: UInt64, mode: UInt8, screen: NSScreen, displayID: CGDirectDisplayID,
                 backing: CGSize, emit: @escaping LduRulerEvent) {
        self.ticket = ticket
        self.emit = emit
        self.displayID = displayID
        self.rotation = CGDisplayRotation(displayID)
        self.frame = screen.frame
        self.backing = backing
        previous = NSApp.keyWindow
        panel = RulerPanel(contentRect: frame, styleMask: [.borderless], backing: .buffered, defer: false, screen: screen)
        canvas = RulerCanvas(size: frame.size, backing: backing, mode: mode)
        super.init()
        panel.setFrame(frame, display: false)
        panel.contentView = canvas
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.level = .statusBar
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary]
        panel.isReleasedWhenClosed = false
        panel.isMovable = false
        panel.setAccessibilityLabel("Screen Ruler")
        panel.hidesOnDeactivate = true
        panel.delegate = self
        canvas.didCancel = { [weak self] in self?.finish(2) }
        canvas.didSelect = { [weak self] start, end in self?.complete(start, end) }
    }

    static private func id(_ screen: NSScreen) -> CGDirectDisplayID? {
        (screen.deviceDescription[NSDeviceDescriptionKey("NSScreenNumber")] as? NSNumber)?.uint32Value
    }

    static private func backingSize(_ screen: NSScreen) -> CGSize {
        screen.convertRectToBacking(CGRect(origin: .zero, size: screen.frame.size)).size
    }

    static func open(ticket: UInt64, mode: UInt8, maxEdge: Double, maxPixels: Double,
                     timeout: TimeInterval = 30, emit: @escaping LduRulerEvent) {
        guard active == nil else { emit(ticket, 3, nil); return }
        guard mode <= 3, let screen = NSScreen.screens.first(where: { $0.frame.contains(NSEvent.mouseLocation) }),
              let id = self.id(screen) else { emit(ticket, 4, nil); return }
        let backing = backingSize(screen)
        guard backing.width.isFinite, backing.height.isFinite, backing.width >= 1, backing.height >= 1,
              screen.frame.width >= 1, screen.frame.height >= 1 else { emit(ticket, 4, nil); return }
        guard backing.width <= maxEdge, backing.height <= maxEdge, screen.frame.width <= maxEdge,
              screen.frame.height <= maxEdge, backing.width * backing.height <= maxPixels
        else { emit(ticket, 5, nil); return }
        let session = ScreenRulerOverlay(ticket: ticket, mode: mode, screen: screen, displayID: id, backing: backing, emit: emit)
        active = session
        session.present(timeout: timeout)
    }

    private func present(timeout: TimeInterval) {
        NotificationCenter.default.addObserver(self, selector: #selector(displayChanged),
                                               name: NSApplication.didChangeScreenParametersNotification, object: nil)
        NotificationCenter.default.addObserver(self, selector: #selector(deactivated),
                                               name: NSApplication.didResignActiveNotification, object: nil)
        panel.makeKeyAndOrderFront(nil)
        guard panel.makeFirstResponder(canvas) else { finish(4); return }
        panel.displayIfNeeded()
        prepared = true
        let timer = Timer(timeInterval: timeout, target: self, selector: #selector(timedOut), userInfo: nil, repeats: false)
        self.timer = timer
        RunLoop.main.add(timer, forMode: .common)
        let focusTimer = Timer(timeInterval: 0.4, target: self, selector: #selector(focusFailed), userInfo: nil, repeats: false)
        self.focusTimer = focusTimer
        RunLoop.main.add(focusTimer, forMode: .common)
        reportFocus()
    }

    func windowDidBecomeKey(_ notification: Notification) { reportFocus() }

    func windowDidResignKey(_ notification: Notification) {
        if opened { finish(2, restoreFocus: false) }
    }

    private func reportFocus() {
        guard prepared, !opened, panel.isKeyWindow else { return }
        opened = true
        focusTimer?.invalidate()
        focusTimer = nil
        emit(ticket, 0, nil)
    }

    @objc private func focusFailed() { finish(8) }

    @objc private func displayChanged() { finish(6) }
    @objc private func deactivated() { finish(2, restoreFocus: false) }
    @objc private func timedOut() { finish(7) }

    private func complete(_ start: CGPoint, _ end: CGPoint) {
        guard opened else { finish(4); return }
        guard let screen = NSScreen.screens.first(where: { Self.id($0) == displayID }),
              screen.frame == frame, Self.backingSize(screen) == backing,
              CGDisplayRotation(displayID) == rotation else { finish(6); return }
        let values: [Double] = [
            frame.minX, frame.minY, frame.width, frame.height, backing.width, backing.height,
            frame.minX + start.x, frame.maxY - start.y, frame.minX + end.x, frame.maxY - end.y,
        ]
        finish(1, values: values)
    }

    func finish(_ code: UInt8, values: [Double] = [], restoreFocus: Bool = true) {
        guard Self.active === self else { return }
        Self.active = nil
        timer?.invalidate()
        timer = nil
        focusTimer?.invalidate()
        focusTimer = nil
        NotificationCenter.default.removeObserver(self)
        canvas.didSelect = nil
        canvas.didCancel = nil
        panel.delegate = nil
        panel.contentView = nil
        panel.close()
        if restoreFocus && NSApp.isActive && previous?.isVisible == true { previous?.makeKey() }
        values.withUnsafeBufferPointer { emit(ticket, code, $0.baseAddress) }
    }
}

@MainActor
@_cdecl("forgetoys_ruler_open")
public func lduRulerOpen(_ ticket: UInt64, _ mode: UInt8, _ maxEdge: Double, _ maxPixels: Double, _ emit: @escaping LduRulerEvent) {
    ScreenRulerOverlay.open(ticket: ticket, mode: mode, maxEdge: maxEdge, maxPixels: maxPixels, emit: emit)
}

@MainActor
@_cdecl("forgetoys_ruler_close")
public func lduRulerClose(_ ticket: UInt64) {
    if let session = ScreenRulerOverlay.active, session.ticket == ticket { session.finish(2) }
}
