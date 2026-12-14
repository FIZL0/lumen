// T32 scratch: the Soft keyboard during a Stream, in one run (the app goes to the background when a UI test
// run ends, which ends the Stream). T32_CONNECT and T32_TOGGLE are "X Y" in points.
import XCTest

final class StreamUITests: XCTestCase {
    private func shot(_ name: String) {
        let a = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
        a.name = name
        a.lifetime = .keepAlways
        add(a)
    }

    private func point(_ key: String) -> CGVector? {
        guard let s = ProcessInfo.processInfo.environment[key] else { return nil }
        let xy = s.split(separator: " ").compactMap { Double($0) }
        return CGVector(dx: xy[0], dy: xy[1])
    }

    func testStreamKeyboard() throws {
        let app = XCUIApplication()
        app.activate()
        sleep(2)
        let origin = app.coordinate(withNormalizedOffset: CGVector(dx: 0, dy: 0))
        origin.withOffset(point("T32_CONNECT")!).tap()
        sleep(15)
        shot("1-stream")
        guard let toggle = point("T32_TOGGLE") else { return }
        origin.withOffset(toggle).tap()
        let shown = app.keyboards.element.waitForExistence(timeout: 10)
        sleep(1)
        shot("2-keyboard")
        XCTAssertTrue(shown, "soft keyboard did not show in the Stream")
        if shown {
            app.typeText("lumen typed")
            sleep(2)
            shot("3-typed")
        }
        // With the keyboard up the toolbar wraps, so the toggle has moved (T32_TOGGLE2).
        origin.withOffset(point("T32_TOGGLE2") ?? toggle).tap()
        sleep(2)
        shot("4-toggled-again")
        let k = XCTAttachment(string: "keyboard-after-second-toggle=\(app.keyboards.element.exists)")
        k.name = "keyboard"
        k.lifetime = .keepAlways
        add(k)
    }
}
