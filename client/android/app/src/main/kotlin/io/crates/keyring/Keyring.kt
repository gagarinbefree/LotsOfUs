package io.crates.keyring

import android.content.Context

/** Provide the JNI entry point expected by the native Android credential store. */
class Keyring private constructor() {
    /** Load the same native library as the typed client API. */
    companion object {
        init {
            System.loadLibrary("lotsofus_bridge")
        }

        /** Retain the application context for Rust workers. Repeated calls leave it unchanged. */
        external fun initializeNdkContext(context: Context)
    }
}
