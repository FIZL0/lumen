// The lumen iOS app: register the soft-keyboard bridge, then hand over to the Rust shell, whose winit event
// loop runs UIApplicationMain itself and never returns.

KeyboardBridge.install()
lumen_main()
