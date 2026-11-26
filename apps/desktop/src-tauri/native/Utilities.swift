// SPDX-License-Identifier: MIT
// Native macOS services for Stage 3 utilities. Public APIs only:
// NSWorkspace (application discovery and launch), IOKit power assertions (Awake),
// NSColorSampler (user-initiated color sampling with the system loupe) and NSPasteboard
// (explicit copy). Every entry point is called on the main thread by the Rust host.
import AppKit
import IOKit.pwr_mgt

// MARK: Applications

private let applicationFolders: [String] = [
    "/Applications",
    "/Applications/Utilities",
    "/System/Applications",
    "/System/Applications/Utilities",
    NSHomeDirectory() + "/Applications",
]

private let applicationLimit = 5_000

/// Lists application bundles in the standard folders (one level of subfolders), as
/// NUL-separated "path\tdisplay name" records. Returns a malloc'd buffer released with free().
@_cdecl("forgetoys_list_apps")
public func lduListApps(_ length: UnsafeMutablePointer<Int>) -> UnsafeMutablePointer<UInt8>? {
    let manager = FileManager.default
    var seen = Set<String>()
    var bytes = [UInt8]()
    func add(_ path: String) {
        guard seen.count < applicationLimit, seen.insert(path).inserted else { return }
        let name = manager.displayName(atPath: path).replacingOccurrences(of: ".app", with: "")
        bytes.append(contentsOf: Array(path.utf8))
        bytes.append(9)
        bytes.append(contentsOf: Array(name.utf8))
        bytes.append(0)
    }
    for folder in applicationFolders {
        guard let children = try? manager.contentsOfDirectory(atPath: folder) else { continue }
        for child in children.sorted() where !child.hasPrefix(".") {
            let path = (folder as NSString).appendingPathComponent(child)
            if child.hasSuffix(".app") {
                add(path)
            } else if let nested = try? manager.contentsOfDirectory(atPath: path) {
                var isDirectory: ObjCBool = false
                guard manager.fileExists(atPath: path, isDirectory: &isDirectory), isDirectory.boolValue else { continue }
                for inner in nested.sorted() where inner.hasSuffix(".app") {
                    add((path as NSString).appendingPathComponent(inner))
                }
            }
        }
    }
    length.pointee = bytes.count
    guard let buffer = malloc(max(bytes.count, 1))?.assumingMemoryBound(to: UInt8.self) else { return nil }
    bytes.withUnsafeBufferPointer { source in
        if let base = source.baseAddress { buffer.update(from: base, count: bytes.count) }
    }
    return buffer
}

/// Launches an application bundle with normal Launch Services semantics.
@_cdecl("forgetoys_open_app")
public func lduOpenApp(_ path: UnsafePointer<CChar>) -> Bool {
    let url = URL(fileURLWithPath: String(cString: path), isDirectory: true)
    guard url.pathExtension == "app", FileManager.default.fileExists(atPath: url.path) else { return false }
    NSWorkspace.shared.openApplication(at: url, configuration: NSWorkspace.OpenConfiguration()) { _, _ in }
    return true
}

// MARK: Awake

/// Creates a power assertion that prevents idle system sleep, or idle display sleep (which also
/// keeps the system awake) when `display` is true. Returns 0 when the system refuses.
@_cdecl("forgetoys_awake_begin")
public func lduAwakeBegin(_ display: Bool) -> UInt32 {
    var identifier: IOPMAssertionID = 0
    let type = display ? kIOPMAssertionTypePreventUserIdleDisplaySleep : kIOPMAssertionTypePreventUserIdleSystemSleep
    let result = IOPMAssertionCreateWithName(
        type as CFString,
        IOPMAssertionLevel(kIOPMAssertionLevelOn),
        "ForgeToys Awake" as CFString,
        &identifier
    )
    return result == kIOReturnSuccess ? identifier : 0
}

@_cdecl("forgetoys_awake_end")
public func lduAwakeEnd(_ identifier: UInt32) {
    if identifier != 0 { IOPMAssertionRelease(identifier) }
}

// MARK: Color sampling

public typealias LduColorCallback = @convention(c) (Bool, Double, Double, Double, Double, Bool) -> Void

private var activeSampler: NSColorSampler?

/// Shows the system color sampler (with its magnifying loupe). Reports extended sRGB
/// components so colors outside sRGB (for example Display P3) are not silently clipped; the
/// last flag says whether the sampled color was outside sRGB. Cancelling reports false.
@_cdecl("forgetoys_sample_color")
public func lduSampleColor(_ callback: @escaping LduColorCallback) {
    guard activeSampler == nil else { callback(false, 0, 0, 0, 0, false); return }
    let sampler = NSColorSampler()
    activeSampler = sampler
    sampler.show { color in
        activeSampler = nil
        guard let color, let srgb = color.usingColorSpace(.extendedSRGB) else {
            callback(false, 0, 0, 0, 0, false)
            return
        }
        let components = [srgb.redComponent, srgb.greenComponent, srgb.blueComponent]
        let outside = components.contains { $0 < -0.0001 || $0 > 1.0001 }
        callback(true, srgb.redComponent, srgb.greenComponent, srgb.blueComponent, srgb.alphaComponent, outside)
    }
}

// MARK: Clipboard

/// Replaces the general pasteboard contents with plain text. Called only after a user action.
@_cdecl("forgetoys_copy_text")
public func lduCopyText(_ text: UnsafePointer<CChar>) -> Bool {
    let pasteboard = NSPasteboard.general
    pasteboard.clearContents()
    return pasteboard.setString(String(cString: text), forType: .string)
}
