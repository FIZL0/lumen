// The C functions liblumen_app.a exports to the Swift host (crates/lumen-app: shell/mobile.rs and
// soft_keyboard.rs).
#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

// Runs the app: winit calls UIApplicationMain and this never returns.
void lumen_main(void);

// Text the person typed on the soft keyboard: `len` bytes of UTF-8. The return key is "\n".
void lumen_soft_key_text(const uint8_t *text, size_t len);

// The soft keyboard's delete key.
void lumen_soft_key_backspace(void);

// A hardware keyboard's key went down (true) or up (false); `usage` is UIKey.keyCode's raw value. True when lumen sends
// it to the Host as a key press (Tab, arrows, Ctrl+C): then the text field must not get it. False: it is text, or iOS's.
bool lumen_hardware_key(uint16_t usage, bool pressed);

// Whether Command and its shortcuts are the Host's now (a Stream is up, and the Command key sends Ctrl): then the hidden
// field must offer none of its own, such as Paste.
bool lumen_takes_command(void);

// The hidden field lost the focus, or lumen is no longer in front, so releases may not come: lets go of every key held.
void lumen_hardware_keys_lost(void);

// The keyboard was shown (true) or hidden (false), also when the person hid it themselves (swipe down, the
// keyboard's hide key), so the Stream screen's Keyboard toolbar follows.
void lumen_soft_keyboard_visible(bool shown);

// The keyboard's top is about to be `height` points above the bottom of the window (0: hidden or floating) and its
// bottom `gap` points above it (0: docked; more: undocked or split), sliding there over `seconds` with this
// UIView.AnimationCurve raw value, so the Keyboard toolbar moves with it.
void lumen_soft_keyboard_height(float height, float gap, float seconds, int32_t curve);

// The function the app calls to show (true) or hide (false) the soft keyboard. NULL removes it.
void lumen_set_soft_keyboard_hook(void (*hook)(bool show));

// The function the app calls when a Stream begins (true) and ends (false): in between, what a hardware keyboard types
// is wanted too, with the soft keyboard hidden. NULL removes it.
void lumen_set_hardware_keys_hook(void (*hook)(bool wanted));
