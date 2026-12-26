// The soft-keyboard bridge. winit's iOS view cannot bring up the keyboard, so a hidden text field does:
// it becomes first responder to show the keyboard and resigns to hide it, and forwards what is typed to Rust
// (lumen_soft_key_text, lumen_soft_key_backspace). The Rust shell asks for it through the hook registered
// in `install`. winit's view takes no hardware keys either, so during a Stream the field keeps the focus while the
// keyboard is hidden, with an empty view in the keyboard's place, and what a hardware keyboard types comes the same way.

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

enum KeyboardBridge {
    private static var field: KeyCaptureField?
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
            // Did, not Will: a rotation or an undocked iPad keyboard can send a WillHide for a keyboard that stays.
            forName: UIResponder.keyboardDidHideNotification, object: nil, queue: .main
        ) { _ in
            lumen_soft_keyboard_visible(upOnPad())
        }
        center.addObserver(
            // All an iPad posts when a floating or undocked keyboard comes up or is hidden.
            forName: UIResponder.keyboardDidChangeFrameNotification, object: nil, queue: .main
        ) { _ in
            if isPad { lumen_soft_keyboard_visible(upOnPad()) }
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
        let frame = window.convert(end, from: window.screen.coordinateSpace)
        // A floating or split iPad keyboard does not reach the bottom edge, and with a hardware keyboard the
        // frame lies below the window: neither lifts the row.
        let docked = frame.maxY >= window.bounds.maxY - 1 && frame.width >= window.bounds.width - 1
        let height = docked ? max(0, window.bounds.maxY - frame.minY) : 0
        let seconds = (info[UIResponder.keyboardAnimationDurationUserInfoKey] as? NSNumber)?.floatValue ?? 0
        let curve = (info[UIResponder.keyboardAnimationCurveUserInfoKey] as? NSNumber)?.int32Value ?? 7
        lumen_soft_keyboard_height(Float(height), seconds, curve)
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
