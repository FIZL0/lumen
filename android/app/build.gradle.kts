plugins {
    id("com.android.application")
}

android {
    namespace = "app.lumen"
    compileSdk = 36

    defaultConfig {
        applicationId = "app.lumen"
        // 29: AMediaCodec and AHardwareBuffer import (docs/mobile.md).
        minSdk = 29
        targetSdk = 36
        versionCode = 11
        versionName = "0.4.2"
        // The ABIs scripts/build-android.sh builds: phones and the x86_64 emulator.
        ndk {
            abiFilters += listOf("arm64-v8a", "x86_64")
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    packaging {
        jniLibs {
            // Keep the Rust library uncompressed and page-aligned so Android maps it from the APK.
            useLegacyPackaging = false
        }
    }
}

dependencies {
    // The Java side of GameActivity. Its version must match the C glue that the android-activity crate
    // compiles into liblumen_app.so (android-activity 0.6: GameActivity 4.4). No prefab: android-activity
    // brings its own native glue.
    implementation("androidx.games:games-activity:4.4.0")
    implementation("androidx.appcompat:appcompat:1.7.1")
    implementation("androidx.core:core:1.17.0")
}
