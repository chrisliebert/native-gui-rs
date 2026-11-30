// Minimal AppKit floor app used to measure Cocoa + WindowServer launch
// cost on the macOS comparison lane. Timed with `macos_time_launch` the
// same way as the cargo comparators. See docs/benchmarks/comparison-macos.md
// ("Cocoa launch floor").
//
//   xcrun swiftc -O -framework AppKit -o /tmp/floor scripts/benchmarks/macos_floor.swift
//   # optional: wrap in Floor.app and `codesign --force --deep -s - Floor.app`
import AppKit
import Darwin

func nowAbs() -> UInt64 { mach_absolute_time() }

func msBetween(_ start: UInt64, _ end: UInt64) -> Double {
    var info = mach_timebase_info_data_t()
    mach_timebase_info(&info)
    let nsec = Double(end &- start) * Double(info.numer) / Double(info.denom)
    return nsec / 1_000_000.0
}

let tMain = nowAbs()
let logPath = ProcessInfo.processInfo.environment["FLOOR_LOG"]

func emit(_ label: String, _ t: UInt64 = nowAbs()) {
    guard let logPath else { return }
    if !FileManager.default.fileExists(atPath: logPath) {
        FileManager.default.createFile(atPath: logPath, contents: nil)
    }
    let line = "\(label) abs=\(t) since_main_ms=\(String(format: "%.3f", msBetween(tMain, t)))\n"
    if let h = FileHandle(forWritingAtPath: logPath) {
        defer { try? h.close() }
        h.seekToEndOfFile()
        h.write(Data(line.utf8))
        try? h.synchronize()
    }
}

emit("main", tMain)

_ = NSApplication.shared
NSApp.setActivationPolicy(.regular)
emit("NSApplication.shared+activationPolicy")

NSApp.finishLaunching()
emit("finishLaunching")

let window = NSWindow(
    contentRect: NSRect(x: 80, y: 80, width: 640, height: 512),
    styleMask: [.titled, .closable, .miniaturizable, .resizable],
    backing: .buffered,
    defer: false
)
window.title = "Benchmark Comparator"
emit("NSWindow.init")

class FirstDrawView: NSView {
    var onFirstDraw: (() -> Void)?
    var drawn = false
    override func draw(_ dirtyRect: NSRect) {
        super.draw(dirtyRect)
        NSColor.windowBackgroundColor.setFill()
        dirtyRect.fill()
        if !drawn {
            drawn = true
            onFirstDraw?()
        }
    }
}

let view = FirstDrawView(frame: window.contentView!.bounds)
view.autoresizingMask = [.width, .height]
view.onFirstDraw = { emit("first_draw") }
window.contentView = view

window.makeKeyAndOrderFront(nil)
emit("orderFront")

NSApp.activate(ignoringOtherApps: true)
emit("activate")

window.displayIfNeeded()
emit("displayIfNeeded")

NSApp.run()
