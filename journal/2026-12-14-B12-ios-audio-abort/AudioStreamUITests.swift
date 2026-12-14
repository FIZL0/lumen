// B12 scratch: tap Connect on the paired test host, then check the app keeps running for 35 s of Stream.
import XCTest

final class AudioStreamUITests: XCTestCase {
    private func shot(_ name: String) {
        let a = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
        a.name = name
        a.lifetime = .keepAlways
        add(a)
    }

    func testStreamWithAudio() throws {
        let app = XCUIApplication()
        app.activate()
        sleep(3)
        let origin = app.coordinate(withNormalizedOffset: CGVector(dx: 0, dy: 0))
        origin.withOffset(CGVector(dx: 296, dy: 121)).tap()
        for i in 1...7 {
            sleep(5)
            let running = app.state == .runningForeground
            print("B12: t=\(i * 5)s app running=\(running)")
            if i == 2 || i == 7 { shot("stream-\(i * 5)s") }
            XCTAssertTrue(running, "the app was not running \(i * 5) s after Connect")
            if !running { return }
        }
    }
}
