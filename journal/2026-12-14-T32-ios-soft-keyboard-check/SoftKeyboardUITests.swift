// T32 scratch UI test (not committed to ios/): runs the Soft keyboard check on the iOS Simulator.
// The egui Address field is drawn by Rust, so it is not in the accessibility tree: it is tapped by
// coordinate (points on an iPhone 17, 402x874).
import XCTest

final class SoftKeyboardUITests: XCTestCase {
    private func shot(_ name: String) {
        let a = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
        a.name = name
        a.lifetime = .keepAlways
        add(a)
    }

    func testAddressFieldSoftKeyboard() throws {
        let app = XCUIApplication()
        // T32_ATTACH: the app was started by `simctl launch --console` (to keep its log); attach to it.
        if ProcessInfo.processInfo.environment["T32_ATTACH"] != nil { app.activate() } else { app.launch() }
        sleep(6)
        shot("1-host-list")
        XCTAssertFalse(app.keyboards.element.exists, "keyboard up before any field has focus")

        let origin = app.coordinate(withNormalizedOffset: CGVector(dx: 0, dy: 0))
        origin.withOffset(CGVector(dx: 201, dy: 263)).tap()
        XCTAssertTrue(app.keyboards.element.waitForExistence(timeout: 10), "soft keyboard did not show")
        sleep(1)
        shot("2-keyboard-shown")

        app.typeText("host.example:47989")
        sleep(2)
        shot("3-typed")

        app.typeText(String(repeating: XCUIKeyboardKey.delete.rawValue, count: 6))
        sleep(2)
        shot("4-after-6-backspaces")

        // Tap empty space below Settings: the field loses focus, the keyboard should go away.
        origin.withOffset(CGVector(dx: 201, dy: 420)).tap()
        let gone = NSPredicate(format: "exists == false")
        let exp = expectation(for: gone, evaluatedWith: app.keyboards.element)
        wait(for: [exp], timeout: 10)
        sleep(1)
        shot("5-keyboard-hidden")
    }
}
