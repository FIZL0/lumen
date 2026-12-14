import XCTest

// Throwaway check for lumen T40: launch lumen in portrait and in landscape,
// turn the device while it runs, and save a screenshot after each step.
final class RotateLumen: XCTestCase {
    let out = "/tmp/t40-shots"

    func save(_ name: String) {
        Thread.sleep(forTimeInterval: 2.5)
        let png = XCUIScreen.main.screenshot().pngRepresentation
        try? png.write(to: URL(fileURLWithPath: "\(out)/\(name).png"))
        let o = XCUIDevice.shared.orientation.rawValue
        try? "\(o)".write(toFile: "\(out)/\(name).txt", atomically: true, encoding: .utf8)
    }

    func testRotate() throws {
        try? FileManager.default.createDirectory(atPath: out, withIntermediateDirectories: true)
        let app = XCUIApplication(bundleIdentifier: "app.lumen")

        XCUIDevice.shared.orientation = .portrait
        app.terminate()
        app.launch()
        save("01-launch-portrait")

        XCUIDevice.shared.orientation = .landscapeLeft
        save("02-turned-landscape-left")
        XCUIDevice.shared.orientation = .portrait
        save("03-turned-back-portrait")
        XCUIDevice.shared.orientation = .landscapeRight
        save("04-turned-landscape-right")

        app.terminate()
        XCUIDevice.shared.orientation = .landscapeLeft
        app.launch()
        save("05-launch-landscape-left")
        XCUIDevice.shared.orientation = .portrait
        save("06-turned-portrait")

        app.terminate()
        XCUIDevice.shared.orientation = .portrait
    }
}
