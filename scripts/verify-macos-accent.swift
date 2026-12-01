// SPDX-License-Identifier: MIT
// Compile with native/QuickAccent.swift and native/Utilities.swift. Uses window-local input and a fixture clipboard.
import AppKit
import Carbon

@MainActor
private func require(_ condition: @autoclosure () -> Bool, _ message: String) {
    if !condition() {
        FileHandle.standardError.write(Data("Quick Accent verification failed: \(message)\n".utf8))
        exit(1)
    }
}

@MainActor
private func descendants<T: NSView>(_ view: NSView, of type: T.Type) -> [T] {
    (view as? T).map { [$0] } ?? view.subviews.flatMap { descendants($0, of: type) }
}

@MainActor
private func key(_ code: UInt16, in panel: NSPanel, repeatEvent: Bool = false) {
    let characters = switch code {
    case 36: "\r"
    case 53: "\u{1b}"
    case 125: "\u{f701}"
    case 126: "\u{f700}"
    default: "e"
    }
    let modifiers: NSEvent.ModifierFlags = [125, 126].contains(code) ? [.function, .numericPad] : []
    let event = NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: modifiers,
                                 timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: panel.windowNumber,
                                 context: nil, characters: characters, charactersIgnoringModifiers: characters,
                                 isARepeat: repeatEvent, keyCode: code)!
    panel.sendEvent(event)
}

@MainActor
private final class Verification: NSObject, NSApplicationDelegate {
    private var fixture: NSWindow?
    private var secure = false
    private var allowCopy = true
    private var copied: [String] = []
    private let rows = [
        AccentVariants(base: "e", lower: ["é", "è", "ê", "ë"], upper: ["É", "È", "Ê", "Ë"]),
        AccentVariants(base: "s", lower: ["ß"], upper: ["ẞ"]),
    ]

    func applicationDidFinishLaunching(_ notification: Notification) {
        let window = NSWindow(contentRect: NSRect(x: 200, y: 200, width: 350, height: 200),
                              styleMask: [.titled], backing: .buffered, defer: false)
        window.title = "Quick Accent verification"
        window.makeKeyAndOrderFront(nil)
        fixture = window
        NSApp.activate(ignoringOtherApps: true)
        Task { @MainActor in await exercise(); exit(0) }
    }

    private func open() -> UInt8 {
        AccentPanel.open(rows, shortcut: false, secureInput: { self.secure }) { character in
            guard self.allowCopy else { return false }
            self.copied.append(character)
            return true
        }
    }

    private func focusFixture() async {
        fixture?.makeKeyAndOrderFront(nil)
        if !NSApp.isActive {
            NSApp.activate(ignoringOtherApps: true)
        }
        for _ in 0..<30 {
            if NSApp.isActive && fixture?.isKeyWindow == true { return }
            try? await Task.sleep(for: .milliseconds(50))
        }
        require(false, "fixture did not regain focus")
    }

    private func exercise() async {
        await focusFixture()
        secure = true
        require(open() == 2 && AccentPanel.active == nil, "secure input denies activation")
        secure = false

        var activation: [Double] = []
        for _ in 0..<30 {
            await focusFixture()
            let before = DispatchTime.now().uptimeNanoseconds
            let code = open()
            require(code == 0, "open returned \(code); app active \(NSApp.isActive)")
            guard let panel = AccentPanel.active else { exit(1) }
            require(panel.isKeyWindow && panel.isVisible, "visible overlay with owned focus")
            activation.append(Double(DispatchTime.now().uptimeNanoseconds - before) / 1_000_000)
            require(open() == 3, "repeated activation stays on the same overlay")
            key(53, in: panel)
            require(AccentPanel.active == nil && copied.isEmpty, "Escape closes without clipboard use")
            try? await Task.sleep(for: .milliseconds(20))
        }

        await focusFixture()
        require(open() == 0, "open to select")
        guard let panel = AccentPanel.active, let content = panel.contentView,
              let table = descendants(content, of: NSTableView.self).first,
              let base = descendants(content, of: NSPopUpButton.self).first,
              let uppercase = descendants(content, of: NSButton.self).first(where: { $0.title == "Uppercase" })
        else { exit(1) }
        require(table.accessibilityLabel() == "Accent characters", "native accessibility label")
        require(table.selectedRow == 0, "initial character selected")
        key(14, in: panel, repeatEvent: true)
        require(table.selectedRow == 0 && copied.isEmpty, "unrelated repeated key does not select or copy (row \(table.selectedRow))")
        var input: [Double] = []
        for n in 0..<60 {
            let before = DispatchTime.now().uptimeNanoseconds
            let phase = n % 4
            require(AccentPanel.active === panel && panel.isKeyWindow,
                    "fixture lost chooser focus before arrow \(n); active app \(NSApp.isActive), key window \(NSApp.keyWindow?.title ?? "none")")
            key(phase < 2 ? 125 : 126, in: panel, repeatEvent: phase % 2 == 1)
            let expected = [1, 2, 1, 0][phase]
            require(table.selectedRow == expected,
                    "arrow \(n) selected \(table.selectedRow), expected \(expected); table focused \(panel.firstResponder === table)")
            input.append(Double(DispatchTime.now().uptimeNanoseconds - before) / 1_000_000)
            try? await Task.sleep(for: .milliseconds(33))
        }
        key(36, in: panel, repeatEvent: true)
        require(AccentPanel.active === panel && copied.isEmpty, "a repeated Return cannot confirm")
        allowCopy = false
        key(36, in: panel)
        require(AccentPanel.active === panel && copied.isEmpty, "denied clipboard keeps the chooser open")
        allowCopy = true
        base.selectItem(at: 1)
        _ = NSApp.sendAction(base.action!, to: base.target, from: base)
        uppercase.performClick(nil)
        key(36, in: panel)
        require(AccentPanel.active == nil && copied == ["ẞ"], "uppercase Unicode confirmation copies one selected character")

        require(open() == 0, "reopen")
        secure = true
        key(36, in: AccentPanel.active!)
        require(AccentPanel.active == nil && copied.count == 1, "secure input on confirmation closes without copying")
        secure = false

        require(open() == 0, "open to lose focus")
        fixture?.makeKeyAndOrderFront(nil)
        require(AccentPanel.active == nil && copied.count == 1, "focus loss closes")
        require(open() == 0, "open for explicit cleanup")
        lduAccentClose()
        require(AccentPanel.active == nil, "host cancellation removes the panel")
        verifyTextComposition()
        let liveSecureInput = await verifySecureField()
        require(open() == 0, "open for deadline")
        let deadline = ContinuousClock.now + .seconds(35)
        while AccentPanel.active != nil && ContinuousClock.now < deadline {
            try? await Task.sleep(for: .milliseconds(250))
        }
        require(AccentPanel.active == nil, "deadline releases the panel")
        require(copied.count == 1, "the deadline cannot write the clipboard")

        func p95(_ values: [Double]) -> Double { values.sorted()[Int(ceil(Double(values.count) * 0.95)) - 1] }
        var usage = rusage()
        getrusage(RUSAGE_SELF, &usage)
        let result: [String: Any] = [
            "activation_p95_ms": p95(activation), "activation_count": activation.count,
            "input_p95_ms": p95(input), "input_count": input.count,
            "verifier_peak_rss_mib": Double(usage.ru_maxrss) / 1_048_576,
            "clipboard": copied, "secure_and_copy_denial": "fixture",
            "marked_text": "composition restarted after chooser cancellation",
            "live_secure_field_detected": liveSecureInput
        ]
        let data = try! JSONSerialization.data(withJSONObject: result, options: [.prettyPrinted, .sortedKeys])
        print(String(decoding: data, as: UTF8.self))
    }
    private func verifyTextComposition() {
        let text = NSTextView(frame: NSRect(x: 20, y: 30, width: 250, height: 100))
        fixture?.contentView?.addSubview(text)
        require(fixture?.makeFirstResponder(text) == true, "fixture text input gained focus")
        let current = NSRange(location: NSNotFound, length: 0)
        text.setMarkedText("か", selectedRange: NSRange(location: 1, length: 0), replacementRange: current)
        require(text.hasMarkedText(), "simulated IME installed marked text")
        require(open() == 0, "open while the fixture has marked text")
        key(53, in: AccentPanel.active!)
        require(copied.count == 1, "chooser did not copy or inject composition text")
        fixture?.makeKeyAndOrderFront(nil)
        require(fixture?.makeFirstResponder(text) == true, "text input regained focus")
        text.setMarkedText("き", selectedRange: NSRange(location: 1, length: 0), replacementRange: current)
        require(text.hasMarkedText(), "marked text works after cancellation")
        text.unmarkText()
        text.removeFromSuperview()
    }

    private func verifySecureField() async -> Bool {
        let field = NSSecureTextField(frame: NSRect(x: 20, y: 30, width: 200, height: 30))
        fixture?.contentView?.addSubview(field)
        require(fixture?.makeFirstResponder(field) == true, "fixture secure input gained focus")
        try? await Task.sleep(for: .milliseconds(50))
        let detected = IsSecureEventInputEnabled()
        if detected {
            let code = AccentPanel.open(rows, shortcut: true, secureInput: IsSecureEventInputEnabled) { _ in
                require(false, "secure field cannot reach the clipboard")
                return false
            }
            require(code == 2 && AccentPanel.active == nil, "live secure field denies the shortcut")
        }
        fixture?.makeFirstResponder(nil)
        field.removeFromSuperview()
        return detected
    }
}

@main
struct Main {
    @MainActor static func main() {
        let verifier = Verification()
        let app = NSApplication.shared
        app.setActivationPolicy(.regular)
        app.delegate = verifier
        app.run()
    }
}
