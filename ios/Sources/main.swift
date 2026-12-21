// The lumen iOS app: register the soft-keyboard bridge and the scene lifecycle, then hand over to the Rust shell,
// whose winit event loop runs UIApplicationMain itself and never returns.

KeyboardBridge.install()
SceneDelegate.install()
lumen_main()
