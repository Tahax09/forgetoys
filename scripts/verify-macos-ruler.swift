// SPDX-License-Identifier: MIT
// Compile alongside native/ScreenRuler.swift. Events are delivered directly to the test overlay.
import AppKit

@MainActor
private enum ResultLog {
    static var events: [(UInt64, UInt8, [Double])] = []
}

private let record: LduRulerEvent = { ticket, code, data in
    MainActor.assumeIsolated {
        let values = data.map { Array(UnsafeBufferPointer(start: $0, count: code == 1 ? 10 : 0)) } ?? []
        ResultLog.events.append((ticket, code, values))
    }
}

@MainActor
private func require(_ condition: @autoclosure () -> Bool, _ message: String) {
    if !condition() {
        FileHandle.standardError.write(Data("Ruler verification failed: \(message)\n".utf8))
        exit(1)
    }
}

@MainActor
private func mouse(_ type: NSEvent.EventType, at point: CGPoint, on overlay: ScreenRulerOverlay) -> NSEvent {
    NSEvent.mouseEvent(with: type, location: overlay.canvas.convert(point, to: nil),
                       modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime,
                       windowNumber: overlay.panel.windowNumber, context: nil,
                       eventNumber: 0, clickCount: 1, pressure: 1)!
}

@MainActor
private func key(_ code: UInt16, _ flags: NSEvent.ModifierFlags, on overlay: ScreenRulerOverlay) -> NSEvent {
    NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: flags,
                     timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: overlay.panel.windowNumber,
                     context: nil, characters: "", charactersIgnoringModifiers: "", isARepeat: false, keyCode: code)!
}

private func cpuSeconds() -> Double {
    var usage = rusage()
    getrusage(RUSAGE_SELF, &usage)
    return Double(usage.ru_utime.tv_sec + usage.ru_stime.tv_sec)
        + Double(Int64(usage.ru_utime.tv_usec) + Int64(usage.ru_stime.tv_usec)) / 1_000_000
}

@MainActor
private func pause(_ seconds: Double) async {
    try? await Task.sleep(for: .seconds(seconds))
}

@MainActor
private func waitOpen(_ ticket: UInt64) async -> ScreenRulerOverlay {
    for _ in 0..<90 {
        if let (id, code, _) = ResultLog.events.last, id == ticket {
            require(code == 0, "overlay unavailable, callback \(code), application active \(NSApp.isActive)")
            guard let overlay = ScreenRulerOverlay.active else { exit(1) }
            require(overlay.panel.isKeyWindow && overlay.panel.isVisible, "activation has keyboard focus")
            return overlay
        }
        await pause(0.005)
    }
    require(false, "no native activation callback")
    exit(1)
}

@MainActor
final class RulerVerification: NSObject, NSApplicationDelegate {
    private var fixture: NSWindow?

    func applicationDidFinishLaunching(_ notification: Notification) {
        let window = NSWindow(contentRect: CGRect(x: 0, y: 0, width: 320, height: 220),
                              styleMask: [.titled], backing: .buffered, defer: false)
        window.title = "Screen Ruler verification"
        window.center()
        window.makeKeyAndOrderFront(nil)
        fixture = window
        NSApp.activate(ignoringOtherApps: true)
        Task { @MainActor in
            do { try await exercise(); exit(0) }
            catch { FileHandle.standardError.write(Data(String(describing: error).utf8)); exit(1) }
        }
    }

    private func exercise() async throws {
        for _ in 0..<20 {
            if NSApp.isActive && fixture?.isKeyWindow == true { break }
            await pause(0.05)
        }
        let recordingGranted = CGPreflightScreenCaptureAccess()
        require(NSApp.isActive && fixture?.isKeyWindow == true, "test window did not receive AppKit focus")

        var activation: [Double] = []
        var examples: [[String: Double]] = []
        for index in 0..<30 {
            let ticket = UInt64(index)
            let start = DispatchTime.now().uptimeNanoseconds
            lduRulerOpen(ticket, UInt8(index % 4), 6144, 24_000_000, record)
            let overlay = await waitOpen(ticket)
            activation.append(Double(DispatchTime.now().uptimeNanoseconds - start) / 1_000_000)
            autoreleasepool {
                let first = CGPoint(x: 100, y: 100)
                let second = CGPoint(x: 220, y: 260)
                overlay.canvas.mouseDown(with: mouse(.leftMouseDown, at: first, on: overlay))
                overlay.canvas.mouseDragged(with: mouse(.leftMouseDragged, at: second, on: overlay))
                overlay.canvas.mouseUp(with: mouse(.leftMouseUp, at: second, on: overlay))
                guard let (id, kind, values) = ResultLog.events.last, values.count == 10 else {
                    require(false, "missing numeric completion"); return
                }
                require(id == ticket && kind == 1, "completion belongs to the current ticket")
                require(ScreenRulerOverlay.active == nil && !overlay.panel.isVisible, "commit closes native panel")
                let dx = abs(values[8] - values[6]), dy = abs(values[9] - values[7])
                require(dx == 120 && dy == 160, "point deltas match synthetic AppKit events")
                let sx = values[4] / values[2], sy = values[5] / values[3]
                let native = overlay.canvas.convertToBacking(CGRect(x: 0, y: 0, width: 120, height: 160))
                require(abs(120 * sx - native.width) < 0.01 && abs(160 * sy - native.height) < 0.01,
                        "backing conversion agrees with the actual window")
                if index < 4 {
                    examples.append(["mode": Double(index), "width_points": dx, "height_points": dy,
                                     "width_px": dx * sx, "height_px": dy * sy, "distance_px": hypot(dx * sx, dy * sy)])
                }
            }
            await pause(0.01)
        }

        require(NSApp.windows.allSatisfy { !($0 is RulerPanel) }, "completed panels were released")

        lduRulerOpen(100, 0, 6144, 24_000_000, record)
        let keyboard = await waitOpen(100)
        keyboard.canvas.keyDown(with: key(49, [], on: keyboard))
        keyboard.canvas.keyDown(with: key(124, [.shift], on: keyboard))
        keyboard.canvas.keyDown(with: key(124, [.shift], on: keyboard))
        keyboard.canvas.keyDown(with: key(36, [], on: keyboard))
        let values = ResultLog.events.last!.2
        require(values.count == 10 && abs((values[8] - values[6]) * values[4] / values[2] - 20) < 0.01,
                "keyboard path measures twenty backing pixels")
        require(ScreenRulerOverlay.active == nil && !keyboard.panel.isVisible, "keyboard completion closes panel")

        lduRulerOpen(101, 1, 6144, 24_000_000, record)
        let cancelled = await waitOpen(101)
        lduRulerOpen(102, 0, 6144, 24_000_000, record)
        require(ResultLog.events.last?.1 == 3 && ScreenRulerOverlay.active === cancelled, "second overlay rejected")
        lduRulerClose(102)
        require(ScreenRulerOverlay.active === cancelled, "stale ticket cannot close current overlay")
        cancelled.canvas.keyDown(with: key(53, [], on: cancelled))
        require(ResultLog.events.last?.1 == 2 && !cancelled.panel.isVisible, "Escape cancels and closes panel")

        lduRulerOpen(103, 1, 6144, 24_000_000, record)
        let changed = await waitOpen(103)
        NotificationCenter.default.post(name: NSApplication.didChangeScreenParametersNotification, object: nil)
        require(ResultLog.events.last?.1 == 6 && !changed.panel.isVisible, "display change cancels selection")

        lduRulerOpen(106, 2, 6144, 24_000_000, record)
        let unfocused = await waitOpen(106)
        fixture?.makeKey()
        await pause(0.02)
        require(ResultLog.events.last?.1 == 2 && !unfocused.panel.isVisible, "focus loss closes the panel")

        lduRulerOpen(104, 1, 2, 4, record)
        require(ResultLog.events.last?.1 == 5 && ScreenRulerOverlay.active == nil, "oversized display rejected before allocation")

        ScreenRulerOverlay.open(ticket: 105, mode: 1, maxEdge: 6144, maxPixels: 24_000_000, timeout: 0.15, emit: record)
        let expired = await waitOpen(105)
        await pause(0.2)
        require(ResultLog.events.last?.1 == 7 && !expired.panel.isVisible, "deadline closes native panel")

        var result: [String: Any] = [
            "screen_recording_granted": recordingGranted, "activation_ms": activation,
            "fixtures": examples, "keyboard_backing_px": 20,
            "checks": "pointer, keyboard, Escape, busy, stale ticket, display change, focus loss, size cap, deadline"
        ]
        if !CommandLine.arguments.contains("--functional-only") {
            lduRulerOpen(110, 2, 6144, 24_000_000, record)
            let moving = await waitOpen(110)
            moving.canvas.mouseDown(with: mouse(.leftMouseDown, at: CGPoint(x: 100, y: 100), on: moving))
            let startCPU = cpuSeconds()
            let started = ProcessInfo.processInfo.systemUptime
            let activeSeconds = 10.0
            for index in 0..<300 {
                let point = CGPoint(x: 140 + index % 130, y: 130 + index % 95)
                moving.canvas.mouseDragged(with: mouse(.leftMouseDragged, at: point, on: moving))
                moving.panel.displayIfNeeded()
                await pause(max(0, activeSeconds * Double(index + 1) / 300 -
                    (ProcessInfo.processInfo.systemUptime - started)))
            }
            let duration = ProcessInfo.processInfo.systemUptime - started
            let activeCPU = 100 * (cpuSeconds() - startCPU) / duration
            require(ScreenRulerOverlay.active === moving && moving.panel.isKeyWindow, "active sample retained the overlay")
            lduRulerClose(110)
            require(ScreenRulerOverlay.active == nil && !moving.panel.isVisible, "explicit close releases native overlay")

            var usage = rusage()
            getrusage(RUSAGE_SELF, &usage)
            result["peak_rss_bytes"] = usage.ru_maxrss
            result["active_seconds"] = duration
            result["active_cpu_pct_one_core"] = activeCPU
            result["checks"] = (result["checks"] as? String ?? "") + ", explicit close"
        }
        print(String(decoding: try JSONSerialization.data(withJSONObject: result, options: [.sortedKeys]), as: UTF8.self))
    }
}


@main
struct RunRulerVerification {
    @MainActor static func main() {
        let application = NSApplication.shared
        let driver = RulerVerification()
        application.setActivationPolicy(.regular)
        application.delegate = driver
        withExtendedLifetime(driver) { application.run() }
    }
}
