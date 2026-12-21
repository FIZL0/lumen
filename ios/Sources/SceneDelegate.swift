// The scene lifecycle. An app linked against the iOS 27 SDK is stopped at launch unless it has one, and winit 0.30
// has none: it opens a plain UIWindow that belongs to no scene, which such an app never shows. So Info.plist
// (project.yml, UIApplicationSceneManifest) names this delegate, and it puts winit's window into the scene.
//
// winit itself goes on with UIApplication's notifications, which iOS posts with scenes too.

import UIKit

final class SceneDelegate: UIResponder, UIWindowSceneDelegate {
    /// winit's one window. Kept here because a window without a scene is in no list, and because iOS may drop the
    /// scene of an app in the background and connect a new one later.
    private static var appWindow: UIWindow?

    /// Watch for winit's window. Call before `lumen_main`.
    static func install() {
        // Posted from inside winit's makeKeyAndVisible. No queue, so the block runs there and then: with a scene
        // already connected (the usual order), the window is in it before Rust first draws.
        NotificationCenter.default.addObserver(
            forName: UIWindow.didBecomeVisibleNotification, object: nil, queue: nil
        ) { note in
            // By name, as iOS opens windows of its own (the soft keyboard's).
            guard let window = note.object as? UIWindow,
                NSStringFromClass(type(of: window)) == "WinitUIWindow"
            else { return }
            appWindow = window
            let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
            if let scene = scenes.first {
                attach(to: scene)
            }
        }
    }

    func scene(
        _ scene: UIScene, willConnectTo session: UISceneSession, options: UIScene.ConnectionOptions
    ) {
        if let scene = scene as? UIWindowScene {
            SceneDelegate.attach(to: scene)
        }
    }

    private static func attach(to scene: UIWindowScene) {
        guard let window = appWindow, window.windowScene !== scene else { return }
        window.windowScene = scene
        window.makeKeyAndVisible()
    }
}
