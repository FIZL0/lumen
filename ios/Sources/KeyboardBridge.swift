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

/// An invisible view that iOS keeps in the place of an iPad's keyboard, undocked and split ones included, and that
/// says when it moves.
final class KeyboardPlaceView: UIView {
    var moved: (() -> Void)?

    init(in root: UIView) {
        super.init(frame: .zero)
        isUserInteractionEnabled = false
        isHidden = true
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

    override var center: CGPoint { didSet { if center != oldValue { moved?() } } }
    override func layoutSubviews() { super.layoutSubviews(); NSLog("B93 layoutSubviews %@", NSCoder.string(for: frame)) }
    override var bounds: CGRect { didSet { if bounds != oldValue { moved?() } } }
}

enum KeyboardBridge {
    private static var place: KeyboardPlaceView?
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
            lumen_soft_keyboard_visible(upOnPad())
        }
        center.addObserver(
            // All an iPad posts when a floating or undocked keyboard comes up or is hidden.
            forName: UIResponder.keyboardDidChangeFrameNotification, object: nil, queue: .main
        ) { note in
            guard isPad else { return }
            lumen_soft_keyboard_visible(upOnPad())
            reportHeight(note, settled: true)
        }
        // Every move of the keyboard: up, down, emoji or suggestions, and the phone turning.
        center.addObserver(
            forName: UIResponder.keyboardWillChangeFrameNotification, object: nil, queue: .main
        ) { note in
            reportHeight(note, settled: false)
        }
    }

    /// Whether an iPad's keyboard is up, by the field's focus. When a docked keyboard starts to float or is
    /// undocked, iOS posts DidHide and no DidShow, with the focus kept; the hide key takes the focus away. The
    /// notification's frame cannot tell: some of those DidHides put a floating keyboard below the screen.
    private static func upOnPad() -> Bool {
        isPad && field?.isFirstResponder == true
    }

    private static var isPad: Bool { UIDevice.current.userInterfaceIdiom == .pad }

    /// How much of the window the keyboard will cover, and how it slides there; `settled`: it is there already.
    private static func reportHeight(_ note: Notification, settled: Bool) {
        guard let info = note.userInfo,
            let end = (info[UIResponder.keyboardFrameEndUserInfoKey] as? NSValue)?.cgRectValue,
            let window = keyWindow()
        else { return }
        let frame = window.convert(end, from: window.screen.coordinateSpace)
        // A floating keyboard is narrower than the window, and with a hardware keyboard the frame lies below it:
        // neither lifts the row. An undocked or split one is as wide as the window and ends above its bottom.
        let wide = frame.width >= window.bounds.width - 1
        let gap = max(0, window.bounds.maxY - frame.maxY)
        // Hidden while undocked, it may leave its last frame behind: the focus tells.
        let there = wide && (gap <= 1 || upOnPad())
        let height = there ? max(0, window.bounds.maxY - frame.minY) : 0
        let seconds = (info[UIResponder.keyboardAnimationDurationUserInfoKey] as? NSNumber)?.floatValue ?? 0
        let takes = settled ? 0 : seconds
        let curve = (info[UIResponder.keyboardAnimationCurveUserInfoKey] as? NSNumber)?.int32Value ?? 7
        lumen_soft_keyboard_height(Float(height), Float(gap), takes, curve)
        let g = { NSCoder.string(for: window.rootViewController!.view.keyboardLayoutGuide.layoutFrame) + " view " + NSCoder.string(for: place?.frame ?? .null) }
        NSLog("B93 guide now %@", g())
        for t in [0.1, 0.5, 1.0] { DispatchQueue.main.asyncAfter(deadline: .now() + t) { NSLog("B93 guide +%f %@", t, g()) } }
        NSLog("B93 settled=%d frame=%@ window=%@ focus=%d height=%f gap=%f", settled ? 1 : 0, NSCoder.string(for: frame), NSCoder.string(for: window.bounds), upOnPad() ? 1 : 0, height, gap)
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
            if isPad, let root = window.rootViewController?.view, place?.superview !== root {
                place?.removeFromSuperview()
                let place = KeyboardPlaceView(in: root)
                place.moved = { [weak place] in
                    NSLog("B93 place frame=%@ focus=%d", NSCoder.string(for: place?.frame ?? .null), upOnPad() ? 1 : 0)
                }
                self.place = place
            }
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
