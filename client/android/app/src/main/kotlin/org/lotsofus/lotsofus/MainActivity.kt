package org.lotsofus.lotsofus

import android.os.Bundle
import io.crates.keyring.Keyring
import android.view.WindowManager
import io.flutter.embedding.android.FlutterActivity

/** Host onboarding in a window that requests Android screen capture protection. */
class MainActivity : FlutterActivity() {
    /** Restrict capture before Flutter draws, then initialize with savedInstanceState. */
    override fun onCreate(savedInstanceState: Bundle?) {
        window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        // Initialize the process-wide application context before Dart starts the first worker.
        Keyring.initializeNdkContext(applicationContext)
        super.onCreate(savedInstanceState)
    }
}
