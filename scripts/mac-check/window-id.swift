// Prints the id of a process's largest window on the screen, for screencapture -l. 0 when it has none.
//
// Usage: window-id PID
import CoreGraphics

let pid = Int(CommandLine.arguments[1])!
let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
func area(_ w: [String: Any]) -> Double {
    let b = w[kCGWindowBounds as String] as? [String: Double] ?? [:]
    return (b["Width"] ?? 0) * (b["Height"] ?? 0)
}
let own = all.filter { $0[kCGWindowOwnerPID as String] as? Int == pid }
print(own.max { area($0) < area($1) }?[kCGWindowNumber as String] as? Int ?? 0)
