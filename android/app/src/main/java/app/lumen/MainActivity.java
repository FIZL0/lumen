package app.lumen;

import com.google.androidgamesdk.GameActivity;

/**
 * The app's one activity. GameActivity loads liblumen_app.so (the manifest's android.app.lib_name) and runs
 * its android_main on a thread of its own; the whole UI is drawn by the Rust shell. GameActivity, not
 * NativeActivity, because it delivers soft-keyboard text (docs/mobile.md).
 */
public class MainActivity extends GameActivity {}
