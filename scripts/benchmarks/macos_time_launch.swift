// macOS window-timing helper for scripts/benchmarks/run_comparison_macos.py.
//
// Same protocol as NgrsBenchWin32.TimeLaunch on Windows: start the clock
// immediately before spawning the process, then poll for a visible, titled
// window owned by that process id every 1 ms until it appears (and, when a
// loaded title is given, until the window is renamed). The helper sets its
// own QoS to user-interactive and starts the child at that same class so a
// background or utility parent does not slow the launch.
//
// Usage:
//   macos_time_launch launch --exe PATH [--arg A ...] --title TITLE
//       [--loaded-title TITLE] [--timeout-ms 20000] [--workdir DIR]
//       [--keep-alive]
//   macos_time_launch memory --pid PID
//   macos_time_launch qos
//
// launch prints one JSON object to stdout and, unless --keep-alive, stops the
// process tree before exiting.

import Foundation
import CoreGraphics
import ApplicationServices
import Darwin

func qosName(_ q: qos_class_t) -> String {
    switch q {
    case QOS_CLASS_USER_INTERACTIVE: return "USER_INTERACTIVE"
    case QOS_CLASS_USER_INITIATED: return "USER_INITIATED"
    case QOS_CLASS_DEFAULT: return "DEFAULT"
    case QOS_CLASS_UTILITY: return "UTILITY"
    case QOS_CLASS_BACKGROUND: return "BACKGROUND"
    default: return String(format: "0x%x", q.rawValue)
    }
}

@discardableResult
func setSelfQoSInteractive() -> String {
    let before = qos_class_self()
    let rc = pthread_set_qos_class_self_np(QOS_CLASS_USER_INTERACTIVE, 0)
    let after = qos_class_self()
    if rc != 0 {
        fputs("pthread_set_qos_class_self_np failed: \(rc)\n", stderr)
    }
    return "before=\(qosName(before)) after=\(qosName(after)) rc=\(rc)"
}

func die(_ message: String, code: Int32 = 2) -> Never {
    fputs(message + "\n", stderr)
    exit(code)
}

func jsonEscape(_ s: String) -> String {
    var out = "\""
    for ch in s.utf8 {
        switch ch {
        case 0x22: out += "\\\""
        case 0x5C: out += "\\\\"
        case 0x0A: out += "\\n"
        case 0x0D: out += "\\r"
        case 0x09: out += "\\t"
        default:
            if ch < 0x20 {
                out += String(format: "\\u%04x", ch)
            } else {
                out.append(Character(UnicodeScalar(ch)))
            }
        }
    }
    return out + "\""
}

struct WindowHit {
    var title: String
    var exact: Bool
}

func windowFor(pid: pid_t, expectedTitle: String, extraPids: [pid_t] = []) -> WindowHit? {
    var pids = Set<Int>([Int(pid)])
    for p in extraPids { pids.insert(Int(p)) }
    let options: CGWindowListOption = [.optionOnScreenOnly, .excludeDesktopElements]
    guard let cfInfo = CGWindowListCopyWindowInfo(options, kCGNullWindowID) else {
        return nil
    }
    let info = cfInfo as NSArray
    var fallback: WindowHit?
    for case let w as [String: Any] in info {
        let owner = w[kCGWindowOwnerPID as String] as? Int ?? -1
        if !pids.contains(owner) { continue }
        let layer = w[kCGWindowLayer as String] as? Int ?? 0
        // Normal app windows sit at layer 0. Skip menu bar, overlays, and
        // desktop widgets so a status item cannot satisfy the protocol.
        if layer != 0 { continue }
        let alpha = w[kCGWindowAlpha as String] as? Double ?? 1
        if alpha <= 0 { continue }
        let bounds = w[kCGWindowBounds as String] as? [String: Any]
        let width = (bounds?["Width"] as? NSNumber)?.doubleValue ?? 0
        let height = (bounds?["Height"] as? NSNumber)?.doubleValue ?? 0
        if width < 2 || height < 2 { continue }
        let title = w[kCGWindowName as String] as? String ?? ""
        if title.isEmpty { continue }
        if title == expectedTitle {
            return WindowHit(title: title, exact: true)
        }
        if fallback == nil {
            fallback = WindowHit(title: title, exact: false)
        }
    }
    return fallback
}

func hasWindowTitled(pid: pid_t, title: String, extraPids: [pid_t] = []) -> Bool {
    if let hit = windowFor(pid: pid, expectedTitle: title, extraPids: extraPids) {
        return hit.title == title
    }
    return false
}

func childPids(of root: pid_t) -> [pid_t] {
    let ps = Process()
    ps.executableURL = URL(fileURLWithPath: "/bin/ps")
    ps.arguments = ["-axo", "pid=,ppid="]
    let pipe = Pipe()
    ps.standardOutput = pipe
    ps.standardError = FileHandle.nullDevice
    do { try ps.run() } catch { return [] }
    ps.waitUntilExit()
    let data = pipe.fileHandleForReading.readDataToEndOfFile()
    guard let text = String(data: data, encoding: .utf8) else { return [] }
    var byParent: [pid_t: [pid_t]] = [:]
    for line in text.split(whereSeparator: { $0.isNewline }) {
        let parts = line.split(whereSeparator: { $0.isWhitespace }).compactMap { pid_t($0) }
        if parts.count == 2 {
            byParent[parts[1], default: []].append(parts[0])
        }
    }
    var out: [pid_t] = []
    var stack: [pid_t] = [root]
    var seen = Set<pid_t>([root])
    while let cur = stack.popLast() {
        for child in byParent[cur] ?? [] {
            if seen.insert(child).inserted {
                out.append(child)
                stack.append(child)
            }
        }
    }
    return out
}

func stopTree(pid: pid_t) {
    let kids = childPids(of: pid)
    // Children first, then the root, matching a depth-first teardown.
    for p in kids.reversed() + [pid] {
        kill(p, SIGTERM)
    }
    usleep(100_000)
    for p in kids.reversed() + [pid] {
        kill(p, SIGKILL)
    }
}

func physFootprintBytes(pid: pid_t) -> UInt64? {
    // rusage_info_v2.ri_phys_footprint is the kernel physical footprint
    // (Activity Monitor "Memory"). Flavor 2 is RUSAGE_INFO_V2.
    var info = rusage_info_v2()
    let rc = withUnsafeMutablePointer(to: &info) { ptr -> Int32 in
        ptr.withMemoryRebound(to: Optional<rusage_info_t>.self, capacity: 1) { rebound in
            proc_pid_rusage(pid, Int32(2), rebound)
        }
    }
    if rc != 0 { return nil }
    return info.ri_phys_footprint
}

func rssBytes(pid: pid_t) -> UInt64? {
    let ps = Process()
    ps.executableURL = URL(fileURLWithPath: "/bin/ps")
    ps.arguments = ["-o", "rss=", "-p", String(pid)]
    let pipe = Pipe()
    ps.standardOutput = pipe
    ps.standardError = FileHandle.nullDevice
    do { try ps.run() } catch { return nil }
    ps.waitUntilExit()
    let data = pipe.fileHandleForReading.readDataToEndOfFile()
    guard let text = String(data: data, encoding: .utf8) else { return nil }
    let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
    guard let kb = UInt64(trimmed) else { return nil }
    return kb * 1024
}

func printMemory(pid: pid_t) {
    let kids = childPids(of: pid)
    let footprint = physFootprintBytes(pid: pid)
    let rss = rssBytes(pid: pid)
    guard let main = footprint ?? rss else {
        die("memory: pid \(pid) has no footprint or rss", code: 1)
    }
    var tree = main
    var livingKids = 0
    for k in kids {
        if let r = physFootprintBytes(pid: k) ?? rssBytes(pid: k) {
            tree += r
            livingKids += 1
        }
    }
    // Peak working set is not published by ps(1). Report the current
    // physical footprint for both current and peak so the schema stays
    // filled, and say so in the JSON so the report does not treat it as a
    // measured peak.
    var parts = [
        "\"pid\":\(pid)",
        "\"working_set_bytes\":\(main)",
        "\"peak_working_set_bytes\":\(main)",
        "\"peak_is_current_rss\":true",
        "\"tree_working_set_bytes\":\(tree)",
        "\"child_count\":\(livingKids)",
        "\"metric\":\"phys_footprint\""
    ]
    if let rss {
        parts.append("\"rss_bytes\":\(rss)")
    }
    print("{" + parts.joined(separator: ",") + "}")
}

func argValue(_ args: [String], _ name: String) -> String? {
    if let i = args.firstIndex(of: name), i + 1 < args.count {
        return args[i + 1]
    }
    return nil
}

func argValues(_ args: [String], _ name: String) -> [String] {
    var out: [String] = []
    var i = 0
    while i < args.count {
        if args[i] == name, i + 1 < args.count {
            out.append(args[i + 1])
            i += 2
        } else {
            i += 1
        }
    }
    return out
}

func hasFlag(_ args: [String], _ name: String) -> Bool {
    args.contains(name)
}

func runLaunch(_ args: [String]) {
    let qosNote = setSelfQoSInteractive()
    guard let exe = argValue(args, "--exe") else { die("launch needs --exe") }
    guard let title = argValue(args, "--title") else { die("launch needs --title") }
    let loadedTitle = argValue(args, "--loaded-title") ?? ""
    let timeoutMs = Int(argValue(args, "--timeout-ms") ?? "20000") ?? 20000
    let workdir = argValue(args, "--workdir") ?? URL(fileURLWithPath: exe).deletingLastPathComponent().path
    let keepAlive = hasFlag(args, "--keep-alive")
    let alsoChildren = hasFlag(args, "--also-children")
    let extraArgs = argValues(args, "--arg")

    let proc = Process()
    proc.executableURL = URL(fileURLWithPath: exe)
    proc.arguments = extraArgs
    proc.currentDirectoryURL = URL(fileURLWithPath: workdir)
    proc.standardInput = FileHandle.nullDevice
    proc.standardOutput = FileHandle.nullDevice
    proc.standardError = FileHandle.nullDevice
    proc.qualityOfService = .userInteractive

    let clock = ContinuousClock()
    let start = clock.now
    do {
        try proc.run()
    } catch {
        die("failed to start \(exe): \(error)", code: 1)
    }
    let pid = proc.processIdentifier

    var shownMs: Double?
    var loadedMs: Double?
    var shownTitle = ""
    var exactTitle = false
    var exitedEarly = false

    while (clock.now - start).milliseconds < Double(timeoutMs) {
        if proc.isRunning == false {
            exitedEarly = true
            break
        }
        let extra: [pid_t] = alsoChildren && shownMs == nil ? childPids(of: pid) : []
        if shownMs == nil {
            if let hit = windowFor(pid: pid, expectedTitle: title, extraPids: extra) {
                shownMs = (clock.now - start).milliseconds
                shownTitle = hit.title
                exactTitle = hit.exact
                if loadedTitle.isEmpty { break }
            }
        }
        if shownMs != nil && !loadedTitle.isEmpty {
            let extraLoaded: [pid_t] = alsoChildren ? childPids(of: pid) : []
            if hasWindowTitled(pid: pid, title: loadedTitle, extraPids: extraLoaded) {
                loadedMs = (clock.now - start).milliseconds
                break
            }
        }
        // Tight poll. CGWindowListCopyWindowInfo is slower than Win32
        // EnumWindows, so a 1 ms sleep between checks would add lag.
    }

    if !keepAlive {
        if proc.isRunning {
            stopTree(pid: pid)
            proc.waitUntilExit()
        }
    }

    var parts: [String] = []
    parts.append("\"pid\":\(pid)")
    if let s = shownMs {
        parts.append(String(format: "\"shown_ms\":%.3f", s))
    } else {
        parts.append("\"shown_ms\":null")
    }
    if let l = loadedMs {
        parts.append(String(format: "\"loaded_ms\":%.3f", l))
    } else {
        parts.append("\"loaded_ms\":null")
    }
    parts.append("\"exited_early\":\(exitedEarly ? "true" : "false")")
    parts.append("\"shown_title\":\(jsonEscape(shownTitle))")
    parts.append("\"exact_title\":\(exactTitle ? "true" : "false")")
    parts.append("\"qos_self\":\(jsonEscape(qosName(qos_class_self())))")
    parts.append("\"qos_child\":\(jsonEscape(qosName(qos_class_main())))")
    parts.append("\"qos_note\":\(jsonEscape(qosNote))")
    parts.append("\"keep_alive\":\(keepAlive ? "true" : "false")")
    print("{" + parts.joined(separator: ",") + "}")
}

extension Duration {
    var milliseconds: Double {
        let c = components
        return Double(c.seconds) * 1000.0 + Double(c.attoseconds) / 1e15
    }
}

let argv = Array(CommandLine.arguments.dropFirst())
guard let cmd = argv.first else {
    die("usage: macos_time_launch launch|memory|qos ...")
}
switch cmd {
case "qos":
    let note = setSelfQoSInteractive()
    print("{\"qos_self\":\(jsonEscape(qosName(qos_class_self()))),\"qos_main\":\(jsonEscape(qosName(qos_class_main()))),\"qos_note\":\(jsonEscape(note))}")
case "memory":
    guard let raw = argValue(argv, "--pid"), let pid = pid_t(raw) else {
        die("memory needs --pid")
    }
    printMemory(pid: pid)
case "launch":
    runLaunch(argv)
default:
    die("unknown command \(cmd)")
}
