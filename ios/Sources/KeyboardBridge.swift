// The soft-keyboard bridge. winit's iOS view cannot bring up the keyboard, so a hidden text field does:
// it becomes first responder to show the keyboard and resigns to hide it, and forwards what is typed to Rust
// (lumen_soft_key_text, lumen_soft_key_backspace). The Rust shell asks for it through the hook registered
// in `install`.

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
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("init(coder:) is not used")
    }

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

    /// Register the show/hide hook with Rust. Call before `lumen_main`.
    static func install() {
        lumen_set_soft_keyboard_hook { show in
            // Rust may ask from any thread; UIKit is main-thread only.
            DispatchQueue.main.async { KeyboardBridge.setVisible(show) }
        }
        // Tell Rust when the keyboard comes and goes, also when the person hides it (swipe down, the hide key),
        // so the Keyboard toolbar does not go on thinking it is shown.
        let center = NotificationCenter.default
        center.addObserver(
            forName: UIResponder.keyboardDidShowNotification, object: nil, queue: .main
        ) { _ in
            lumen_soft_keyboard_visible(true)
        }
        center.addObserver(
            // Did, not Will: a rotation or an undocked iPad keyboard can send a WillHide for a keyboard that stays.
            forName: UIResponder.keyboardDidHideNotification, object: nil, queue: .main
        ) { _ in
            lumen_soft_keyboard_visible(false)
        }
    }

    static func setVisible(_ show: Bool) {
        if show {
            guard let window = keyWindow() else { return }
            let field = self.field ?? KeyCaptureField(frame: CGRect(x: 0, y: 0, width: 1, height: 1))
            if field.superview !== window {
                field.removeFromSuperview()
                window.addSubview(field)
            }
            self.field = field
            // The person hid the keyboard while the field kept focus: becomeFirstResponder alone does nothing.
            if field.isFirstResponder {
                field.resignFirstResponder()
            }
            field.becomeFirstResponder()
        } else {
            field?.resignFirstResponder()
        }
    }

    private static func keyWindow() -> UIWindow? {
        let windows = UIApplication.shared.connectedScenes
            .compactMap { $0 as? UIWindowScene }
            .flatMap { $0.windows }
        return windows.first { $0.isKeyWindow } ?? windows.first
    }
}
