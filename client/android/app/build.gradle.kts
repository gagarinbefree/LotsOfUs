plugins {
    id("com.android.application")
    // The Flutter Gradle Plugin must be applied after the Android and Kotlin Gradle plugins.
    id("dev.flutter.flutter-gradle-plugin")
}

android {
    namespace = "org.lotsofus.lotsofus"
    compileSdk = flutter.compileSdkVersion
    ndkVersion = flutter.ndkVersion

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    defaultConfig {
        // TODO: Specify your own unique Application ID (https://developer.android.com/studio/build/application-id.html).
        applicationId = "org.lotsofus.lotsofus"
        // You can update the following values to match your application needs.
        // For more information, see: https://flutter.dev/to/review-gradle-config.
        minSdk = flutter.minSdkVersion
        targetSdk = flutter.targetSdkVersion
        // Uses the version code from pubspec.yaml. When using split APKs, 1000 * ABI_VERSION
        // is added automatically by Flutter. (https://developer.android.com/studio/build/configure-apk-splits#configure-APK-versions)
        // You can force using the value of versionCode by specifying the `-P force-version-code-ignoring-abi=true`
        // flag during build.
        versionCode = flutter.versionCode
        versionName = flutter.versionName
    }

    buildTypes {
        release {
            // TODO: Add your own signing config for the release build.
            // Signing with the debug keys for now, so `flutter run --release` works.
            signingConfig = signingConfigs.getByName("debug")
        }
    }
}

kotlin {
    compilerOptions {
        jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17
    }
}

flutter {
    source = "../.."
}

// Match the Flutter engine ABIs so every packaged device can load the same Rust API.
val rustTargets = mapOf(
    "android-arm" to "armeabi-v7a",
    "android-arm64" to "arm64-v8a",
    "android-x64" to "x86_64",
    "android-x86" to "x86",
)
val requestedTargets = providers.gradleProperty("target-platform").orNull
    ?.split(",") ?: listOf("android-arm", "android-arm64", "android-x64")
val rustDirectory = rootProject.file("../rust")
val nativeApi = android.defaultConfig.minSdk ?: error("Missing Android API level")
val ndkHome = androidComponents.sdkComponents.ndkDirectory

/** Run Cargo for one variant and expose its generated JNI directory to the Android plugin. */
abstract class BuildRustBridge : Exec() {
    /** Directory supplied by the variant API, containing one subdirectory per ABI. */
    @get:OutputDirectory
    abstract val destination: DirectoryProperty
}

// Wire the generated directory into native library merging, including Flutter's profile build.
androidComponents.onVariants { variant ->
    val suffix = variant.name.replaceFirstChar { it.uppercase() }
    val release = variant.buildType != "debug"
    val compileBridge = tasks.register<BuildRustBridge>("buildRust$suffix") {
        workingDir(rustDirectory)
        environment("ANDROID_NDK_HOME", ndkHome.get().asFile.absolutePath)
        // Let Cargo track changes to the complete source tree and toolchain.
        outputs.upToDateWhen { false }
        val command = mutableListOf("cargo", "ndk", "--platform", nativeApi.toString())
        for (target in requestedTargets) {
            command.addAll(listOf("-t", rustTargets.getValue(target)))
        }
        doFirst {
            val task = this as BuildRustBridge
            val output = task.destination.get().asFile
            val args = command + listOf("-o", output.absolutePath, "build", "--locked")
            task.commandLine(if (release) args + "--release" else args)
        }
    }
    variant.sources.jniLibs?.addGeneratedSourceDirectory(compileBridge, BuildRustBridge::destination)
}
