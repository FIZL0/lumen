package app.lumen;

import com.google.androidgamesdk.GameActivity;

/**
 * The app's one activity. GameActivity loads liblumen_app.so (the manifest's android.app.lib_name) and runs
 * its android_main on a thread of its own; the whole UI is drawn by the Rust shell. GameActivity, not
 * NativeActivity, because it delivers soft-keyboard text (docs/mobile.md).
 */
public class MainActivity extends GameActivity {
    /**
     * Ends the process when Android destroys the activity ("Don't keep activities", the system reclaiming it
     * while the process lives on, or the activity finishing). The manifest's configChanges lists every
     * configuration change, so none of them destroys the activity while lumen is in front.
     *
     * <p>GameActivity's own onDestroy blocks this UI thread until android_main returns, but the shell's winit
     * event loop does not return on destroy, and winit cannot start a second event loop in one process. So a
     * second activity in the same process would stay black for good. Ending the process here makes Android
     * start a fresh one, with a fresh android_main, the next time lumen is opened.
     */
    @Override
    protected void onDestroy() {
        android.os.Process.killProcess(android.os.Process.myPid());
        // Not reached: killProcess on our own pid does not return.
        super.onDestroy();
    }
}
