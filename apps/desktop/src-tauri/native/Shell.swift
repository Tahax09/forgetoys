// SPDX-License-Identifier: MIT
// Native macOS window chrome for the dashboard: system sidebar, toolbar, title and search field
// rendered by AppKit/SwiftUI (Liquid Glass on macOS 26+, interactive on 27+), with the existing
// WKWebView hosted in the detail column. Public APIs only. The WebView stays opaque.
import AppKit
import SwiftUI
import WebKit

public typealias LduShellCallback = @convention(c) (UnsafePointer<CChar>, UnsafePointer<CChar>) -> Void

struct ShellItem: Decodable, Hashable, Identifiable {
    let id: String
    let title: String
    let symbol: String
}

struct ShellSection: Decodable, Hashable, Identifiable {
    let title: String
    let items: [ShellItem]
    var id: String { title }
}

struct ShellConfig: Decodable {
    let sections: [ShellSection]
    let selected: String
}

final class ShellModel: ObservableObject {
    @Published private(set) var selection: String?
    @Published var query = ""
    @Published var title = ""
    let config: ShellConfig
    let callback: LduShellCallback

    init(config: ShellConfig, callback: @escaping LduShellCallback) {
        self.config = config
        self.callback = callback
        self.selection = config.selected
        self.title = Self.title(for: config.selected, in: config)
    }

    static func title(for route: String, in config: ShellConfig) -> String {
        if route == "search" { return "Search" }
        return config.sections.flatMap(\.items).first { $0.id == route }?.title ?? ""
    }

    func reflectRoute(_ route: String) {
        selection = route == "search" ? nil : route
        title = Self.title(for: route, in: config)
    }

    func selectInSidebar(_ next: String?) {
        guard next != selection else { return }
        selection = next
        guard let next else { return }
        title = Self.title(for: next, in: config)
        send("navigate", next)
    }

    func send(_ kind: String, _ value: String) {
        kind.withCString { k in value.withCString { v in callback(k, v) } }
    }
}

/// Hosts the WKWebView and keeps its content clear of the toolbar. On macOS 26+ the web content
/// extends under the toolbar and `obscuredContentInsets` lets WebKit lay out and scroll beneath
/// the glass, so the system scroll-edge effect applies.
struct WebContent: NSViewRepresentable {
    let webView: WKWebView
    let topInset: CGFloat

    func makeNSView(context: Context) -> NSView {
        let container = NSView()
        webView.removeFromSuperview()
        webView.translatesAutoresizingMaskIntoConstraints = true
        webView.autoresizingMask = [.width, .height]
        webView.frame = container.bounds
        container.addSubview(webView)
        return container
    }

    func updateNSView(_ container: NSView, context: Context) {
        webView.frame = container.bounds
        if #available(macOS 26.0, *) {
            webView.obscuredContentInsets = NSEdgeInsets(top: topInset, left: 0, bottom: 0, right: 0)
        }
    }
}

struct ShellView: View {
    @ObservedObject var model: ShellModel
    let webView: WKWebView

    var body: some View {
        NavigationSplitView {
            // Keep reflected routes out of the sidebar's navigation callback.
            List(selection: Binding(get: { model.selection }, set: { model.selectInSidebar($0) })) {
                ForEach(model.config.sections) { section in
                    if section.title.isEmpty {
                        rows(section.items)
                    } else {
                        Section {
                            rows(section.items)
                        } header: {
                            // Keep these labels legible over the system sidebar material.
                            Text(section.title).foregroundStyle(.primary)
                        }
                    }
                }
            }
            .navigationSplitViewColumnWidth(min: 190, ideal: 220, max: 300)
        } detail: {
            detail
        }
        .searchable(text: $model.query, placement: .sidebar, prompt: "Search")
        .onSubmit(of: .search) { model.send("search", model.query) }
        .onChange(of: model.query) { _, query in model.send("search", query) }
    }

    @ViewBuilder
    private var detail: some View {
        if #available(macOS 26.0, *) {
            GeometryReader { proxy in
                WebContent(webView: webView, topInset: proxy.safeAreaInsets.top)
                    .ignoresSafeArea(.container, edges: .top)
            }
            .navigationTitle(model.title)
        } else {
            WebContent(webView: webView, topInset: 0)
                .navigationTitle(model.title)
        }
    }

    private func rows(_ items: [ShellItem]) -> some View {
        ForEach(items) { item in
            Label(item.title, systemImage: item.symbol).tag(item.id)
        }
    }
}

private var models: [Int: ShellModel] = [:]

/// Replaces the window content with the native shell. Returns false (leaving the window
/// untouched) if inputs are invalid, so the web chrome remains as a fallback.
@_cdecl("forgetoys_shell_install")
public func lduShellInstall(
    _ window: UnsafeMutableRawPointer,
    _ webView: UnsafeMutableRawPointer,
    _ configJSON: UnsafePointer<CChar>,
    _ callback: @escaping LduShellCallback
) -> Bool {
    let window = Unmanaged<NSWindow>.fromOpaque(window).takeUnretainedValue()
    let web = Unmanaged<NSView>.fromOpaque(webView).takeUnretainedValue()
    guard let web = web as? WKWebView ?? firstWebView(in: web),
          let config = try? JSONDecoder().decode(ShellConfig.self, from: Data(String(cString: configJSON).utf8))
    else { return false }
    let model = ShellModel(config: config, callback: callback)
    let hosting = NSHostingView(rootView: ShellView(model: model, webView: web))
    hosting.sceneBridgingOptions = [.toolbars, .title]
    window.styleMask.insert(.fullSizeContentView)
    window.titleVisibility = .visible
    window.titlebarAppearsTransparent = false
    window.toolbarStyle = .unified
    // Content scrolls under the toolbar; the system scroll-edge effect replaces the hard separator.
    window.titlebarSeparatorStyle = .none
    window.contentView = hosting
    // Build the SwiftUI tree now so the WKWebView is back in a window before the page runs.
    // Left to the next display cycle, WebKit can start the page detached (hidden) and throttle it.
    hosting.layoutSubtreeIfNeeded()
    let key = window.windowNumber
    models[key] = model
    // Release the model with the window so recreated dashboards start clean.
    var token: NSObjectProtocol?
    token = NotificationCenter.default.addObserver(forName: NSWindow.willCloseNotification, object: window, queue: .main) { _ in
        models.removeValue(forKey: key)
        if let token { NotificationCenter.default.removeObserver(token) }
    }
    return true
}

/// Mirrors a route chosen inside the web content into the native sidebar and title.
@_cdecl("forgetoys_shell_select")
public func lduShellSelect(_ window: UnsafeMutableRawPointer, _ route: UnsafePointer<CChar>) {
    let window = Unmanaged<NSWindow>.fromOpaque(window).takeUnretainedValue()
    guard let model = models[window.windowNumber] else { return }
    model.reflectRoute(String(cString: route))
}

/// Test-only introspection: counts system glass and split-view structures in the window.
@_cdecl("forgetoys_shell_describe")
public func lduShellDescribe(_ window: UnsafeMutableRawPointer) -> UnsafeMutablePointer<CChar>? {
    let window = Unmanaged<NSWindow>.fromOpaque(window).takeUnretainedValue()
    var classes: [String: Int] = [:]
    func walk(_ view: NSView) {
        classes[String(describing: type(of: view)), default: 0] += 1
        view.subviews.forEach(walk)
    }
    if let frame = window.contentView?.superview { walk(frame) }
    let glass = classes.filter { $0.key.localizedCaseInsensitiveContains("Glass") }.values.reduce(0, +)
    let effect = classes.filter { $0.key.localizedCaseInsensitiveContains("VisualEffect") }.values.reduce(0, +)
    let split = classes.filter { $0.key.localizedCaseInsensitiveContains("SplitView") }.values.reduce(0, +)
    let web = classes.filter { $0.key == "WryWebView" || $0.key.hasSuffix("WKWebView") }.values.reduce(0, +)
    let summary = "glass=\(glass) visual-effect=\(effect) split=\(split) webview=\(web) toolbar=\(window.toolbar != nil ? 1 : 0) appkit=\(Int(NSAppKitVersion.current.rawValue))"
    return strdup(summary)
}

public typealias LduFilesCallback = @convention(c) (UInt8, UInt64, UnsafePointer<UInt8>?, Int) -> Void

/// Shows the system open panel as a sheet on `window`. On confirmation the chosen paths are
/// passed back once as NUL-separated bytes; cancelling reports nothing. `target` is echoed so
/// the host knows which utility asked. Folders are offered only when `folders` is true.
@_cdecl("forgetoys_choose_files")
public func lduChooseFiles(
    _ window: UnsafeMutableRawPointer,
    _ target: UInt8,
    _ files: Bool,
    _ folders: Bool,
    _ multiple: Bool,
    _ epoch: UInt64,
    _ callback: @escaping LduFilesCallback
) {
    let window = Unmanaged<NSWindow>.fromOpaque(window).takeUnretainedValue()
    let panel = NSOpenPanel()
    panel.canChooseFiles = files
    panel.canChooseDirectories = folders
    panel.allowsMultipleSelection = multiple
    panel.resolvesAliases = false
    panel.prompt = "Choose"
    panel.beginSheetModal(for: window) { response in
        guard response == .OK else { return }
        var bytes = [UInt8]()
        for url in panel.urls where url.isFileURL {
            bytes.append(contentsOf: Array(url.path.utf8))
            bytes.append(0)
        }
        bytes.withUnsafeBufferPointer { buffer in
            callback(target, epoch, buffer.baseAddress, buffer.count)
        }
    }
}

/// Test-only lifecycle probe: shell models still alive (one per open dashboard window).
@_cdecl("forgetoys_shell_live")
public func lduShellLive() -> Int32 {
    Int32(models.count)
}

@_cdecl("forgetoys_shell_free")
public func lduShellFree(_ pointer: UnsafeMutablePointer<CChar>?) {
    free(pointer)
}

private func firstWebView(in view: NSView) -> WKWebView? {
    if let web = view as? WKWebView { return web }
    for child in view.subviews {
        if let web = firstWebView(in: child) { return web }
    }
    return nil
}

/// Test-only: renders this process's own window through the window server (includes system
/// materials) and writes a PNG. Returns false when the system refuses the capture.
@_cdecl("forgetoys_shell_capture")
public func lduShellCapture(_ window: UnsafeMutableRawPointer, _ path: UnsafePointer<CChar>) -> Bool {
    let window = Unmanaged<NSWindow>.fromOpaque(window).takeUnretainedValue()
    typealias Capture = @convention(c) (CGRect, UInt32, UInt32, UInt32) -> Unmanaged<CGImage>?
    guard let handle = dlopen(nil, RTLD_NOW),
          let symbol = dlsym(handle, "CGWindowListCreateImage") else { return false }
    let capture = unsafeBitCast(symbol, to: Capture.self)
    // kCGWindowListOptionIncludingWindow = 1 << 3, kCGWindowImageBestResolution = 1 << 3,
    // kCGWindowImageBoundsIgnoreFraming = 1 << 0.
    guard let image = capture(.null, 1 << 3, UInt32(window.windowNumber), (1 << 3) | (1 << 0))?.takeRetainedValue(),
          let data = NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:])
    else { return false }
    return (try? data.write(to: URL(fileURLWithPath: String(cString: path)))) != nil
}
