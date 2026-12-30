// The soft-keyboard bridge. winit's iOS view cannot bring up the keyboard, so a hidden text field does:
// it becomes first responder to show the keyboard and resigns to hide it, and forwards what is typed to Rust
// (lumen_soft_key_text, lumen_soft_key_backspace). The Rust shell asks for it through the hook registered
// in `install`. winit's view takes no hardware keys either, so during a Stream the field keeps the focus while the
// keyboard is hidden, with an empty view in the keyboard's place, and what a hardware keyboard types comes the same way.
// Its keys that are no text (Tab, arrows, Ctrl+C) are offered to Rust first (lumen_hardware_key).

import UIKit

/// A one-pixel, invisible text field that only collects keystrokes. It stays empty: every change is sent to
/// Rust and refused, so the delete key always reaches `deleteBackward`.
final class KeyCaptureField: UITextField, UITextFieldDelegate {
    override init(frame: CGRect) {
        super.init(frame: frame)
        delegate = self
        alpha = 0.01
        autocorrectionType = .no
        autocapitalizationType = .none
        spellCheckingType = .no
        smartQuotesType = .no
        smartDashesType = .no
        smartInsertDeleteType = .no
        keyboardType = .default
        returnKeyType = .default
        leadingGroups = inputAssistantItem.leadingBarButtonGroups
        trailingGroups = inputAssistantItem.trailingBarButtonGroups
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("init(coder:) is not used")
    }

    /// Whether focus brings up the keyboard, or nothing (the field then only takes a hardware keyboard's keys).
    var showsKeyboard = true {
        didSet {
            inputView = showsKeyboard ? nil : UIView(frame: .zero)
            // Else an iPad draws its undo and paste bar where the keyboard would be.
            inputAssistantItem.leadingBarButtonGroups = showsKeyboard ? leadingGroups : []
            inputAssistantItem.trailingBarButtonGroups = showsKeyboard ? trailingGroups : []
        }
    }
    /// iOS's own buttons of that bar, for when the keyboard shows again.
    private var leadingGroups: [UIBarButtonItemGroup] = []
    private var trailingGroups: [UIBarButtonItemGroup] = []

    override func deleteBackward() {
        lumen_soft_key_backspace()
    }

    // A hardware keyboard's keys come here before they become text. What Rust takes (Tab, arrows, Ctrl+C) goes no
    // further, so it is not typed as well.
    override func pressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
        let rest = KeyCaptureField.notTaken(presses, pressed: true)
        if !rest.isEmpty { super.pressesBegan(rest, with: event) }
    }

    override func pressesEnded(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
        let rest = KeyCaptureField.notTaken(presses, pressed: false)
        if !rest.isEmpty { super.pressesEnded(rest, with: event) }
    }

    override func pressesCancelled(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
        let rest = KeyCaptureField.notTaken(presses, pressed: false)
        if !rest.isEmpty { super.pressesCancelled(rest, with: event) }
    }

    // With Command as the Host's Ctrl, iOS must not act on Command+V and the like itself: the key would not come here.
    override func canPerformAction(_ action: Selector, withSender sender: Any?) -> Bool {
        !lumen_takes_command() && super.canPerformAction(action, withSender: sender)
    }

    /// Offers the keys to Rust and gives back the presses it did not take.
    private static func notTaken(_ presses: Set<UIPress>, pressed: Bool) -> Set<UIPress> {
        presses.filter { press in
            guard let key = press.key else { return true }
            return !lumen_hardware_key(UInt16(truncatingIfNeeded: key.keyCode.rawValue), pressed)
        }
    }

    func textField(
        _ textField: UITextField,
        shouldChangeCharactersIn range: NSRange,
        replacementString string: String
    ) -> Bool {
        KeyCaptureField.send(string)
        return false
    }

    func textFieldShouldReturn(_ textField: UITextField) -> Bool {
        KeyCaptureField.send("\n")
        return false
    }

    func textFieldDidEndEditing(_ textField: UITextField) {
        lumen_hardware_keys_lost()
        KeyboardBridge.focusLost()
    }

    static func send(_ text: String) {
        guard !text.isEmpty else { return }
        var bytes = Array(text.utf8)
        bytes.withUnsafeMutableBufferPointer { buf in
            lumen_soft_key_text(buf.baseAddress, buf.count)
        }
    }
}

/// An invisible view that iOS keeps where an iPad's keyboard is, an undocked or split one included, and that says
/// when it moves. While the person drags such a keyboard, and after, the keyboard notifications still give the
/// place it was dragged from.
final class KeyboardPlaceView: UIView {
    var moved: (() -> Void)?

    /// `root` is the root view controller's view: a window's own keyboard guide stays empty.
    init(in root: UIView) {
        super.init(frame: .zero)
        isHidden = true
        isUserInteractionEnabled = false
        translatesAutoresizingMaskIntoConstraints = false
        root.addSubview(self)
        let guide = root.keyboardLayoutGuide
        guide.followsUndockedKeyboard = true
        NSLayoutConstraint.activate([
            leadingAnchor.constraint(equalTo: guide.leadingAnchor),
            trailingAnchor.constraint(equalTo: guide.trailingAnchor),
            topAnchor.constraint(equalTo: guide.topAnchor),
            bottomAnchor.constraint(equalTo: guide.bottomAnchor),
        ])
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("init(coder:) is not used")
    }

    override var center: CGPoint {
        didSet { if center != oldValue { moved?() } }
    }
}

enum KeyboardBridge {
    private static var field: KeyCaptureField?
    private static var place: KeyboardPlaceView?
    /// The window's size when the Soft keyboard was put up, or at the last turn or resize since.
    private static var placedIn = CGSize.zero
    /// How often lumen may still ask iOS where the keyboard is after that change, and the ask that waits.
    private static var asksLeft = 0
    /// No ask after this: a keyboard moved long after the turn is no longer the turn's.
    private static var askUntil = Date.distantPast
    private static var asking: DispatchWorkItem?
    /// iOS last said that the keyboard is undocked or split.
    private static var undocked = false
    /// The Soft keyboard is asked for.
    private static var softKeyboard = false
    /// A Stream is up: a hardware keyboard's keys are wanted, also with the Soft keyboard hidden.
    private static var hardwareKeys = false
    /// The bridge itself is moving the focus.
    private static var movingFocus = false

    /// Register the hooks with Rust. Call before `lumen_main`.
    static func install() {
        lumen_set_soft_keyboard_hook { show in
            // Rust may ask from any thread; UIKit is main-thread only.
            DispatchQueue.main.async {
                KeyboardBridge.softKeyboard = show
                KeyboardBridge.updateFocus()
            }
        }
        lumen_set_hardware_keys_hook { wanted in
            DispatchQueue.main.async {
                KeyboardBridge.hardwareKeys = wanted
                // The Stream's Soft keyboard ends with it. Rust does not ask when iOS had hidden it and left the focus.
                if !wanted { KeyboardBridge.softKeyboard = false }
                // A Soft keyboard that is up takes them already.
                if !KeyboardBridge.softKeyboard { KeyboardBridge.updateFocus() }
            }
        }
        // Tell Rust when the keyboard comes and goes, also when the person hides it (swipe down, the hide key),
        // so the Keyboard toolbar does not go on thinking it is shown.
        let center = NotificationCenter.default
        center.addObserver(
            forName: UIResponder.keyboardDidShowNotification, object: nil, queue: .main
        ) { _ in
            // iOS may post it for the empty view too.
            if softKeyboard { lumen_soft_keyboard_visible(true) }
        }
        center.addObserver(
            // Cmd+Tab and Home: the keys held then are let go in another app.
            forName: UIApplication.willResignActiveNotification, object: nil, queue: .main
        ) { _ in
            lumen_hardware_keys_lost()
        }
        center.addObserver(
            // Did, not Will: a rotation or an undocked iPad keyboard can send a WillHide for a keyboard that stays.
            forName: UIResponder.keyboardDidHideNotification, object: nil, queue: .main
        ) { _ in
            lumen_soft_keyboard_visible(upOnPad())
        }
        center.addObserver(
            // All an iPad posts when a floating or undocked keyboard comes up or is hidden.
            forName: UIResponder.keyboardDidChangeFrameNotification, object: nil, queue: .main
        ) { note in
            guard isPad else { return }
            lumen_soft_keyboard_visible(upOnPad())
            reportHeight(note)
            findAfterTurn(note)
        }
        // Every move of the keyboard: up, down, emoji or suggestions, and the phone turning.
        center.addObserver(
            forName: UIResponder.keyboardWillChangeFrameNotification, object: nil, queue: .main
        ) { note in
            reportHeight(note)
        }
    }

    /// Whether an iPad's keyboard is up, by the field's focus. When a docked keyboard starts to float or is
    /// undocked, iOS posts DidHide and no DidShow, with the focus kept; the hide key takes the focus away. The
    /// notification's frame cannot tell: some of those DidHides put a floating keyboard below the screen.
    private static func upOnPad() -> Bool {
        isPad && softKeyboard && field?.isFirstResponder == true
    }

    private static var isPad: Bool { UIDevice.current.userInterfaceIdiom == .pad }

    /// How much of the window the keyboard will cover, and how it slides there.
    private static func reportHeight(_ note: Notification) {
        guard let info = note.userInfo,
            let end = (info[UIResponder.keyboardFrameEndUserInfoKey] as? NSValue)?.cgRectValue,
            let window = keyWindow()
        else { return }
        var frame = window.convert(end, from: window.screen.coordinateSpace)
        undocked = isUndocked(frame, in: window)
        if let now = undockedPlace(in: window) {
            frame = now
        }
        let seconds = (info[UIResponder.keyboardAnimationDurationUserInfoKey] as? NSNumber)?.doubleValue ?? 0
        let curve = (info[UIResponder.keyboardAnimationCurveUserInfoKey] as? NSNumber)?.int32Value ?? 7
        report(frame, in: window, seconds: seconds, curve: curve)
    }

    private static func report(_ frame: CGRect, in window: UIWindow, seconds: Double, curve: Int32) {
        // A floating keyboard is narrower than the window, and with a hardware keyboard the frame lies below the
        // window: neither lifts the row. A docked, undocked or split one is as wide as the window.
        let wide = frame.width >= window.bounds.width - 1
        let height = wide ? max(0, window.bounds.maxY - frame.minY) : 0
        let gap = max(0, window.bounds.maxY - frame.maxY)
        lumen_soft_keyboard_height(Float(height), Float(gap), Float(seconds), curve)
    }

    /// Whether this is the frame iOS gives for an undocked or split keyboard: as wide as the window or wider, above
    /// the screen's bottom edge. Not the window's: a window smaller than the screen may end higher than the keyboard.
    private static func isUndocked(_ frame: CGRect, in window: UIWindow) -> Bool {
        isPad && frame.height > 0 && frame.width >= window.bounds.width - 1 && frame.maxY < screenBottom(in: window) - 1
    }

    /// The screen's bottom edge, in the window's coordinates.
    private static func screenBottom(in window: UIWindow) -> CGFloat {
        window.convert(window.screen.bounds, from: window.screen.coordinateSpace).maxY
    }

    /// Where the undocked or split keyboard is now, cut off at the window's edges; nil with any other keyboard, or none.
    private static func undockedPlace(in window: UIWindow) -> CGRect? {
        guard undocked, let place, let root = place.superview else { return nil }
        let frame = window.convert(place.frame, from: root)
        // Just after a turn it still has the old width.
        return frame.height > 0 && frame.width >= window.bounds.width - 1 ? frame : nil
    }

    /// Follows an iPad's undocked or split keyboard in this window, also while the person drags it.
    private static func followUndocked(in window: UIWindow) {
        guard isPad, let root = window.rootViewController?.view, place?.superview !== root else { return }
        place?.removeFromSuperview()
        let view = KeyboardPlaceView(in: root)
        view.moved = { [weak window] in
            guard let window, let frame = undockedPlace(in: window) else { return }
            report(frame, in: window, seconds: UIView.inheritedAnimationDuration, curve: 7)
        }
        place = view
    }

    /// Finds an undocked or split keyboard again after the iPad turned or lumen's window changed its size. iOS then
    /// posts no true frame for it, and its guide keeps the place from before until the keyboard is touched. Loading the
    /// keyboard again makes iOS say where it is, but not while it still turns, and which frame is a turn's last differs
    /// from turn to turn: so lumen asks once the frames have stopped, and again, twice at most, while the last one is not true.
    private static func findAfterTurn(_ note: Notification) {
        guard upOnPad(), let window = keyWindow(),
            let end = (note.userInfo?[UIResponder.keyboardFrameEndUserInfoKey] as? NSValue)?.cgRectValue
        else { return }
        if window.bounds.size != placedIn {
            placedIn = window.bounds.size
            asksLeft = 3
            askUntil = Date(timeIntervalSinceNow: 10)
        }
        asking?.cancel()
        // As wide as the screen is now: a true frame, docked or not. A turn's late empty one can still follow it.
        if end.height > 0, abs(end.width - window.screen.bounds.width) < 1 { return }
        askSoon()
    }

    /// Loads the keyboard again when no frame comes for a moment.
    private static func askSoon() {
        guard asksLeft > 0, Date() < askUntil else { return }
        let ask = DispatchWorkItem {
            guard upOnPad() else { return }
            asksLeft -= 1
            field?.reloadInputViews()
            askSoon()
        }
        asking = ask
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.6, execute: ask)
    }

    /// Gives the field the focus, with or without the keyboard, or takes it away, as Rust last asked.
    private static func updateFocus() {
        movingFocus = true
        defer { movingFocus = false }
        guard softKeyboard || hardwareKeys else {
            field?.resignFirstResponder()
            return
        }
        guard let window = keyWindow() else { return }
        let field = self.field ?? KeyCaptureField(frame: CGRect(x: 0, y: 0, width: 1, height: 1))
        if field.superview !== window {
            field.removeFromSuperview()
            window.addSubview(field)
        }
        self.field = field
        if softKeyboard {
            followUndocked(in: window)
            placedIn = window.bounds.size
            asksLeft = 0
        }
        // The person hid the keyboard while the field kept focus, or the field takes hardware keys only until now:
        // becomeFirstResponder alone does nothing.
        if field.isFirstResponder {
            field.resignFirstResponder()
        }
        field.showsKeyboard = softKeyboard
        field.becomeFirstResponder()
    }

    /// The field lost the focus. When iOS took it (the hide key), the Soft keyboard is gone; a Stream still wants
    /// a hardware keyboard's keys, so the field takes the focus back without it.
    static func focusLost() {
        guard !movingFocus else { return }
        if softKeyboard {
            softKeyboard = false
            // Now, as taking the focus back may keep iOS from posting DidHide.
            lumen_soft_keyboard_visible(false)
        }
        DispatchQueue.main.async {
            if hardwareKeys, field?.isFirstResponder != true { updateFocus() }
        }
    }

    private static func keyWindow() -> UIWindow? {
        let windows = UIApplication.shared.connectedScenes
            .compactMap { $0 as? UIWindowScene }
            .flatMap { $0.windows }
        return windows.first { $0.isKeyWindow } ?? windows.first
    }
}
