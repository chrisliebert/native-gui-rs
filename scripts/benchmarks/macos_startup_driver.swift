// Launch driver for scripts/benchmarks/macos_startup_profile.py.
//
// Same launch protocol as macos_time_launch.swift (Process at
// user-interactive QoS, tight CGWindowList poll for a visible titled layer-0
// window owned by the pid), but every stamp is mach_absolute_time so it lines
// up with the in-process probe log.
//
//   macos_startup_driver --exe PATH --title TITLE [--arg A ...] [--env K=V ...]
//
// Prints one JSON object: spawn_begin, spawn_end, last_miss_begin, hit_begin,
// hit (all mach_absolute_time ticks), timebase numer/denom, pid, polls.
import Foundation
import CoreGraphics
import Darwin

func arg(_ name: String) -> String? {
    let a = CommandLine.arguments
    guard let i = a.firstIndex(of: name), i + 1 < a.count else { return nil }
    return a[i + 1]
}
func args(_ name: String) -> [String] {
    let a = CommandLine.arguments
    var out: [String] = []
    var i = 0
    while i < a.count { if a[i] == name && i + 1 < a.count { out.append(a[i + 1]); i += 1 }; i += 1 }
    return out
}

func visible(pid: pid_t, title: String) -> Bool {
    let opts: CGWindowListOption = [.optionOnScreenOnly, .excludeDesktopElements]
    guard let info = CGWindowListCopyWindowInfo(opts, kCGNullWindowID) as? [[String: Any]] else { return false }
    for w in info {
        guard (w[kCGWindowOwnerPID as String] as? Int) == Int(pid) else { continue }
        if (w[kCGWindowLayer as String] as? Int ?? 0) != 0 { continue }
        if (w[kCGWindowAlpha as String] as? Double ?? 1) <= 0 { continue }
        let name = w[kCGWindowName as String] as? String ?? ""
        let b = w[kCGWindowBounds as String] as? [String: Any] ?? [:]
        if (b["Width"] as? Double ?? 0) < 2 || (b["Height"] as? Double ?? 0) < 2 { continue }
        // Same match as macos_time_launch: non-empty title, exact preferred.
        if !name.isEmpty && (name == title || name.contains(title)) { return true }
    }
    return false
}

pthread_set_qos_class_self_np(QOS_CLASS_USER_INTERACTIVE, 0)
guard let exe = arg("--exe"), let title = arg("--title") else { fputs("usage\n", stderr); exit(2) }
var env = ProcessInfo.processInfo.environment
for kv in args("--env") {
    if let eq = kv.firstIndex(of: "=") { env[String(kv[..<eq])] = String(kv[kv.index(after: eq)...]) }
}
let proc = Process()
proc.executableURL = URL(fileURLWithPath: exe)
proc.arguments = args("--arg")
proc.currentDirectoryURL = URL(fileURLWithPath: exe).deletingLastPathComponent()
proc.environment = env
proc.standardInput = FileHandle.nullDevice
proc.standardOutput = FileHandle.nullDevice
proc.standardError = FileHandle.nullDevice
proc.qualityOfService = .userInteractive

var tb = mach_timebase_info_data_t(); mach_timebase_info(&tb)
let spawnBegin = mach_absolute_time()
try! proc.run()
let spawnEnd = mach_absolute_time()
let pid = proc.processIdentifier
var lastMiss: UInt64 = spawnEnd
var hitBegin: UInt64 = 0
var hit: UInt64 = 0
var polls = 0
let deadline = spawnBegin + UInt64(20_000_000_000) * UInt64(tb.denom) / UInt64(tb.numer)
while mach_absolute_time() < deadline && proc.isRunning {
    let b = mach_absolute_time()
    polls += 1
    if visible(pid: pid, title: title) { hitBegin = b; hit = mach_absolute_time(); break }
    lastMiss = b
}
if proc.isRunning {
    kill(pid, SIGTERM)
    let stop = mach_absolute_time() + UInt64(500_000_000) * UInt64(tb.denom) / UInt64(tb.numer)
    while proc.isRunning && mach_absolute_time() < stop { usleep(2000) }
    if proc.isRunning { kill(pid, SIGKILL) }
    proc.waitUntilExit()
}
print("{\"pid\":\(pid),\"spawn_begin\":\(spawnBegin),\"spawn_end\":\(spawnEnd),\"last_miss_begin\":\(lastMiss),\"hit_begin\":\(hitBegin),\"hit\":\(hit),\"polls\":\(polls),\"numer\":\(tb.numer),\"denom\":\(tb.denom)}")
