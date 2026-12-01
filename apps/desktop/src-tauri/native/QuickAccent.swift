// SPDX-License-Identifier: MIT
import AppKit
import Carbon

struct AccentVariants: Decodable {
    let base: String
    let lower: [String]
    let upper: [String]
}

@MainActor
final class AccentPanel: NSPanel, NSWindowDelegate, NSTableViewDataSource, NSTableViewDelegate {
    private(set) static var active: AccentPanel?
    private let rows: [AccentVariants]
    private let secureInput: () -> Bool
    private let writeCharacter: (String) -> Bool
    private let base = NSPopUpButton()
    private let uppercase = NSButton(checkboxWithTitle: "Uppercase", target: nil, action: nil)
    private let table = NSTableView()
    private let copyButton = NSButton()
    private let feedback = NSTextField(labelWithString: "")
    private var deadline: Timer?

    static func open(_ rows: [AccentVariants], shortcut: Bool,
                     secureInput: @escaping () -> Bool, writeCharacter: @escaping (String) -> Bool) -> UInt8 {
        if secureInput() { return 2 }
        guard active == nil else { return 3 }
        guard NSApp.isActive || shortcut, !rows.isEmpty, let screen = NSScreen.main else { return 1 }
        let panel = AccentPanel(rows, secureInput: secureInput, writeCharacter: writeCharacter)
        active = panel
        let area = screen.visibleFrame
        panel.setFrameOrigin(NSPoint(x: area.midX - panel.frame.width / 2, y: area.midY - panel.frame.height / 2))
        if shortcut && !NSApp.isActive { NSApp.activate() }
        panel.makeKeyAndOrderFront(nil)
        panel.makeFirstResponder(panel.table)
        let deadline = Timer(timeInterval: 30, repeats: false) { [weak panel] _ in
            MainActor.assumeIsolated { panel?.close() }
        }
        panel.deadline = deadline
        RunLoop.main.add(deadline, forMode: .common)
        return 0
    }

    private init(_ rows: [AccentVariants], secureInput: @escaping () -> Bool, writeCharacter: @escaping (String) -> Bool) {
        self.rows = rows
        self.secureInput = secureInput
        self.writeCharacter = writeCharacter
        super.init(contentRect: NSRect(x: 0, y: 0, width: 360, height: 322),
                   styleMask: [.titled, .closable, .utilityWindow], backing: .buffered, defer: true)
        title = "Quick Accent"
        isFloatingPanel = true
        isReleasedWhenClosed = false
        delegate = self

        base.addItems(withTitles: rows.map(\.base))
        base.setAccessibilityLabel("Base letter")
        base.target = self
        base.action = #selector(refreshChoices)
        uppercase.target = self
        uppercase.action = #selector(refreshChoices)

        let column = NSTableColumn(identifier: NSUserInterfaceItemIdentifier("glyph"))
        column.title = "Character"
        table.addTableColumn(column)
        table.headerView = nil
        table.columnAutoresizingStyle = .uniformColumnAutoresizingStyle
        table.rowHeight = 27
        table.usesAlternatingRowBackgroundColors = true
        table.allowsEmptySelection = false
        table.allowsTypeSelect = false
        table.setAccessibilityLabel("Accent characters")
        table.dataSource = self
        table.delegate = self

        let scroll = NSScrollView()
        scroll.documentView = table
        scroll.hasVerticalScroller = true
        scroll.borderType = .bezelBorder

        let cancel = NSButton(title: "Cancel", target: self, action: #selector(cancelPicker))
        cancel.keyEquivalent = "\u{1b}"
        copyButton.title = "Copy Character"
        copyButton.bezelStyle = .rounded
        copyButton.target = self
        copyButton.action = #selector(copyCharacter)
        copyButton.keyEquivalent = "\r"

        let options = NSStackView(views: [NSTextField(labelWithString: "Base letter"), base, uppercase])
        options.spacing = 12
        let actions = NSStackView(views: [feedback, cancel, copyButton])
        actions.spacing = 8

        let container = verticalStack([options, scroll, actions])
        contentView?.addSubview(container)
        if let content = contentView {
            NSLayoutConstraint.activate([
                container.topAnchor.constraint(equalTo: content.topAnchor, constant: 16),
                container.leadingAnchor.constraint(equalTo: content.leadingAnchor, constant: 16),
                container.trailingAnchor.constraint(equalTo: content.trailingAnchor, constant: -16),
                container.bottomAnchor.constraint(equalTo: content.bottomAnchor, constant: -16),
                scroll.widthAnchor.constraint(equalTo: container.widthAnchor),
                actions.trailingAnchor.constraint(equalTo: container.trailingAnchor),
            ])
        }
        base.nextKeyView = uppercase
        uppercase.nextKeyView = table
        table.nextKeyView = cancel
        cancel.nextKeyView = copyButton
        copyButton.nextKeyView = base
        refreshChoices()
    }

    private func verticalStack(_ views: [NSView]) -> NSStackView {
        let stack = NSStackView(views: views)
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 12
        stack.translatesAutoresizingMaskIntoConstraints = false
        return stack
    }

    private var characters: [String] {
        guard rows.indices.contains(base.indexOfSelectedItem) else { return [] }
        let row = rows[base.indexOfSelectedItem]
        return uppercase.state == .on ? row.upper : row.lower
    }

    @objc private func refreshChoices() {
        table.reloadData()
        if !characters.isEmpty {
            table.selectRowIndexes(IndexSet(integer: 0), byExtendingSelection: false)
            table.scrollRowToVisible(0)
        }
        copyButton.isEnabled = !characters.isEmpty
        feedback.stringValue = ""
    }

    func numberOfRows(in _: NSTableView) -> Int { characters.count }

    func tableView(_ tableView: NSTableView, viewFor _: NSTableColumn?, row: Int) -> NSView? {
        let identifier = NSUserInterfaceItemIdentifier("accent-character")
        let label = (tableView.makeView(withIdentifier: identifier, owner: self) as? NSTextField)
            ?? NSTextField(labelWithString: "")
        label.identifier = identifier
        label.font = .systemFont(ofSize: 18)
        label.alignment = .center
        label.stringValue = characters[row]
        return label
    }

    // Only this window's events are handled. Native controls own key navigation and IME behavior.
    override func sendEvent(_ event: NSEvent) {
        guard !secureInput() else { close(); return }
        if event.type == .keyDown && event.isARepeat && [36, 53, 76].contains(event.keyCode) { return }
        super.sendEvent(event)
    }

    @objc private func cancelPicker() { close() }

    @objc private func copyCharacter() {
        guard !secureInput(), isKeyWindow else { close(); return }
        let choices = characters
        guard choices.indices.contains(table.selectedRow) else { return }
        if writeCharacter(choices[table.selectedRow]) {
            close()
        } else {
            feedback.stringValue = "Copy failed."
            NSAccessibility.post(element: feedback, notification: .valueChanged)
        }
    }

    func windowDidResignKey(_: Notification) { close() }

    func windowWillClose(_: Notification) {
        deadline?.invalidate()
        deadline = nil
        if Self.active === self { Self.active = nil }
    }
}

@_cdecl("forgetoys_accent_open")
func lduAccentOpen(_ catalog: UnsafePointer<CChar>, _ shortcut: Bool) -> UInt8 {
    guard Thread.isMainThread else { return 1 }
    return MainActor.assumeIsolated {
        guard let rows = try? JSONDecoder().decode([AccentVariants].self, from: Data(String(cString: catalog).utf8))
        else { return 1 }
        return AccentPanel.open(rows, shortcut: shortcut, secureInput: IsSecureEventInputEnabled) {
            $0.withCString(lduCopyText)
        }
    }
}

@_cdecl("forgetoys_accent_close")
func lduAccentClose() {
    if Thread.isMainThread {
        MainActor.assumeIsolated { AccentPanel.active?.close() }
    } else {
        DispatchQueue.main.async { AccentPanel.active?.close() }
    }
}
