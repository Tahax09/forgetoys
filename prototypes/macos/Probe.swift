import AppKit
import ApplicationServices
import Carbon
import IOKit.pwr_mgt
import ScreenCaptureKit

private let fixtureTitle = "Stage 0 Disposable Fixture"
private let hotKeyID = EventHotKeyID(signature: 0x5330_5052, id: 1)
private var hotKeyDeliveries = 0

private enum ProbeError: Error, CustomStringConvertible {
    case unavailable(String)
    case failed(String)

    var description: String {
        switch self {
        case .unavailable(let reason), .failed(let reason): return reason
        }
    }
}

@main
struct Probe {
    @MainActor
    static func main() async {
        do {
            let arguments = Array(CommandLine.arguments.dropFirst())
            switch arguments {
            case ["permissions"]:
                print("screen-recording=\(CGPreflightScreenCaptureAccess()) accessibility=\(AXIsProcessTrusted())")
            case ["fixture"]:
                try fixture()
            case ["shortcut"]:
                try shortcut(wait: false)
            case ["shortcut", "--wait"]:
                try shortcut(wait: true)
            case ["sample-color"]:
                try await sampleColor()
            case _ where arguments.count == 2 && arguments[0] == "capture":
                try await capture(pid: try fixturePID(arguments[1]))
            case _ where arguments.count == 2 && arguments[0] == "windows":
                try windows(pid: try fixturePID(arguments[1]))
            case ["clipboard"]:
                try clipboardFixture()
            case ["inhibit"]:
                try inhibit()
            case ["tray"]:
                try tray(interactive: false)
            case ["tray", "--wait"]:
                try tray(interactive: true)
            default:
                throw ProbeError.failed(
                    "Usage: probe permissions | fixture | shortcut [--wait] | sample-color | capture PID | windows PID | clipboard | inhibit | tray [--wait]"
                )
            }
        } catch ProbeError.unavailable(let reason) {
            FileHandle.standardError.write(Data("unavailable: \(reason)\n".utf8))
            exit(2)
        } catch {
            FileHandle.standardError.write(Data("failed: \(error)\n".utf8))
            exit(1)
        }
    }

    @MainActor
    private static func fixture() throws {
        let app = NSApplication.shared
        app.setActivationPolicy(.regular)
        let window = NSWindow(
            contentRect: NSRect(x: 100, y: 140, width: 320, height: 220),
            styleMask: [.titled, .resizable], backing: .buffered, defer: false
        )
        window.title = fixtureTitle
        window.backgroundColor = NSColor(srgbRed: 0.2, green: 0.6, blue: 0.8, alpha: 1)
        window.makeKeyAndOrderFront(nil)
        app.activate()
        print("fixture pid=\(ProcessInfo.processInfo.processIdentifier)")
        fflush(stdout)
        // Keep the fixture bounded if the terminal exits or the test is abandoned.
        RunLoop.current.run(until: Date(timeIntervalSinceNow: 90))
        withExtendedLifetime(window) {}
    }

    private static func fixturePID(_ value: String) throws -> pid_t {
        guard let pid = pid_t(value), pid > 0 else {
            throw ProbeError.failed("expected a positive fixture PID")
        }
        var buffer = [CChar](repeating: 0, count: Int(MAXPATHLEN) * 4)
        let count = proc_pidpath(pid, &buffer, UInt32(buffer.count))
        guard count > 0,
              URL(fileURLWithPath: String(cString: buffer)).resolvingSymlinksInPath().path ==
                URL(fileURLWithPath: CommandLine.arguments[0]).resolvingSymlinksInPath().path
        else {
            throw ProbeError.failed("expected a running fixture from this executable")
        }
        return pid
    }

    @MainActor
    private static func shortcut(wait: Bool) throws {
        _ = NSApplication.shared
        var spec = EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyPressed))
        var handler: EventHandlerRef?
        let install = InstallEventHandler(GetApplicationEventTarget(), { _, event, _ in
            guard let event else { return OSStatus(eventNotHandledErr) }
            var id = EventHotKeyID()
            let size = MemoryLayout<EventHotKeyID>.size
            let result = GetEventParameter(
                event, OSType(kEventParamDirectObject), OSType(typeEventHotKeyID), nil, size, nil, &id
            )
            guard result == noErr, id.signature == hotKeyID.signature, id.id == hotKeyID.id else {
                return OSStatus(eventNotHandledErr)
            }
            hotKeyDeliveries += 1
            return noErr
        }, 1, &spec, nil, &handler)
        guard install == noErr, let handler else {
            throw ProbeError.failed("InstallEventHandler status=\(install)")
        }
        defer { RemoveEventHandler(handler) }

        var ref: EventHotKeyRef?
        let modifiers = UInt32(controlKey | optionKey | cmdKey)
        let result = RegisterEventHotKey(UInt32(kVK_ANSI_9), modifiers, hotKeyID, GetApplicationEventTarget(), 0, &ref)
        guard result == noErr, let registered = ref else {
            throw ProbeError.unavailable("RegisterEventHotKey status=\(result)")
        }
        defer { if let ref { UnregisterEventHotKey(ref) } }
        if wait {
            print("Press Control+Option+Command+9 within 15 seconds")
            fflush(stdout)
            let deadline = Date(timeIntervalSinceNow: 15)
            while Date() < deadline && hotKeyDeliveries == 0 {
                RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.1))
            }
        }
        let release = UnregisterEventHotKey(registered)
        guard release == noErr else { throw ProbeError.failed("UnregisterEventHotKey status=\(release)") }
        ref = nil
        print("shortcut registered and released, deliveries=\(hotKeyDeliveries)")
        if wait && hotKeyDeliveries == 0 { throw ProbeError.failed("shortcut event timed out") }
    }

    @MainActor
    private static func sampleColor() async throws {
        let app = NSApplication.shared
        app.setActivationPolicy(.accessory)
        app.activate()
        let sampler = NSColorSampler()
        let color: NSColor? = await withCheckedContinuation { completion in
            sampler.show { completion.resume(returning: $0) }
        }
        guard let color else {
            throw ProbeError.unavailable("color selection cancelled or unavailable")
        }
        guard let srgb = color.usingColorSpace(.sRGB) else {
            throw ProbeError.failed("sample cannot be converted to sRGB")
        }
        print(String(format: "sRGB r=%.4f g=%.4f b=%.4f", srgb.redComponent, srgb.greenComponent, srgb.blueComponent))
    }

    @MainActor
    private static func capture(pid: pid_t) async throws {
        guard CGPreflightScreenCaptureAccess() else {
            throw ProbeError.unavailable("Screen Recording access absent. Permission checks never prompt.")
        }
        let content = try await SCShareableContent.excludingDesktopWindows(true, onScreenWindowsOnly: true)
        guard let window = content.windows.first(where: {
            $0.owningApplication?.processID == pid && $0.title == fixtureTitle
        }) else {
            throw ProbeError.unavailable("fixture window is absent from ScreenCaptureKit")
        }
        let configuration = SCStreamConfiguration()
        configuration.width = 320
        configuration.height = 220
        configuration.showsCursor = false
        let filter = SCContentFilter(desktopIndependentWindow: window)
        let image = try await SCScreenshotManager.captureImage(contentFilter: filter, configuration: configuration)
        let bitmap = CGBitmapInfo.byteOrder32Big.rawValue | CGImageAlphaInfo.premultipliedLast.rawValue
        guard let srgb = CGColorSpace(name: CGColorSpace.sRGB),
              let context = CGContext(data: nil, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 4,
                                      space: srgb, bitmapInfo: bitmap),
              let pixel = image.cropping(to: CGRect(x: image.width / 2, y: image.height / 2, width: 1, height: 1)),
              let data = context.data
        else { throw ProbeError.failed("could not normalize the fixture sample") }
        context.draw(pixel, in: CGRect(x: 0, y: 0, width: 1, height: 1))
        let rgba = Array(UnsafeBufferPointer(start: data.assumingMemoryBound(to: UInt8.self), count: 4))
        print("capture \(image.width)x\(image.height), center sRGB RGBA=\(rgba)")
        guard rgba[3] == 255, abs(Int(rgba[0]) - 51) <= 8, abs(Int(rgba[1]) - 153) <= 8,
              abs(Int(rgba[2]) - 204) <= 8 else {
            throw ProbeError.failed("sample differs from fixture color")
        }
    }

    private static func windows(pid: pid_t) throws {
        guard AXIsProcessTrusted() else { throw ProbeError.unavailable("Accessibility access absent") }
        let app = AXUIElementCreateApplication(pid)
        let timeout = AXUIElementSetMessagingTimeout(app, 1.0)
        guard timeout == .success else { throw ProbeError.failed("AX timeout status=\(timeout.rawValue)") }
        var value: CFTypeRef?
        let status = AXUIElementCopyAttributeValue(app, kAXWindowsAttribute as CFString, &value)
        guard status == .success, let windows = value as? [AXUIElement] else {
            throw ProbeError.failed("AX window enumeration status=\(status.rawValue)")
        }
        guard let window = windows.first(where: {
            var title: CFTypeRef?
            return AXUIElementCopyAttributeValue($0, kAXTitleAttribute as CFString, &title) == .success
                && (title as? String) == fixtureTitle
        }) else { throw ProbeError.unavailable("fixture not found in AX window list") }

        func position() throws -> CGPoint {
            var raw: CFTypeRef?
            let status = AXUIElementCopyAttributeValue(window, kAXPositionAttribute as CFString, &raw)
            guard status == .success, let raw, CFGetTypeID(raw) == AXValueGetTypeID() else {
                throw ProbeError.failed("AX position read status=\(status.rawValue)")
            }
            var point = CGPoint.zero
            guard AXValueGetValue(raw as! AXValue, .cgPoint, &point) else {
                throw ProbeError.failed("AX position is not a point")
            }
            return point
        }
        func setPosition(_ point: CGPoint) throws {
            var point = point
            guard let value = AXValueCreate(.cgPoint, &point) else { throw ProbeError.failed("AX position value") }
            let status = AXUIElementSetAttributeValue(window, kAXPositionAttribute as CFString, value)
            guard status == .success else { throw ProbeError.failed("AX position write status=\(status.rawValue)") }
        }

        var settable = DarwinBoolean(false)
        guard AXUIElementIsAttributeSettable(window, kAXPositionAttribute as CFString, &settable) == .success,
              settable.boolValue else { throw ProbeError.unavailable("fixture position is read-only") }
        let initial = try position()
        let moved: CGPoint
        do {
            try setPosition(CGPoint(x: initial.x + 24, y: initial.y))
            moved = try position()
        } catch {
            try setPosition(initial)
            throw error
        }
        try setPosition(initial)
        let restored = try position()
        guard moved.x != initial.x, restored == initial else {
            throw ProbeError.failed("AX position did not change and restore as expected")
        }
        print("fixture enumerated, moved and restored")
    }

    @MainActor
    private static func clipboardFixture() throws {
        // Use a named system pasteboard so the user's general clipboard is untouched.
        let pasteboard = NSPasteboard.withUniqueName()
        defer { pasteboard.releaseGlobally() }
        pasteboard.clearContents()
        let fixture = "stage0-clipboard-fixture"
        guard pasteboard.setString(fixture, forType: .string),
              pasteboard.string(forType: .string) == fixture else {
            throw ProbeError.failed("named pasteboard round trip failed")
        }
        print("named pasteboard round trip passed")
    }

    private static func inhibit() throws {
        var assertion = IOPMAssertionID(0)
        let status = IOPMAssertionCreateWithName(
            kIOPMAssertionTypePreventUserIdleSystemSleep as CFString, IOPMAssertionLevel(kIOPMAssertionLevelOn),
            "Stage 0 bounded sleep assertion" as CFString, &assertion
        )
        guard status == kIOReturnSuccess else { throw ProbeError.unavailable("IOKit assertion status=\(status)") }
        let release = IOPMAssertionRelease(assertion)
        guard release == kIOReturnSuccess else { throw ProbeError.failed("IOKit release status=\(release)") }
        print("idle-system-sleep assertion acquired and released")
    }

    @MainActor
    private static func tray(interactive: Bool) throws {
        let app = NSApplication.shared
        app.setActivationPolicy(.accessory)
        let status = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
        defer { NSStatusBar.system.removeStatusItem(status) }
        let menu = NSMenu()
        menu.addItem(withTitle: "Stage 0 Probe", action: nil, keyEquivalent: "")
        status.menu = menu
        guard let button = status.button else { throw ProbeError.unavailable("no status item button") }
        button.title = "S0"
        button.setAccessibilityLabel("Stage 0 Probe")
        RunLoop.current.run(until: Date(timeIntervalSinceNow: interactive ? 15 : 0.25))
        print("AppKit status item created and removed")
    }
}
