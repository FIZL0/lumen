// The Android app: a GameActivity host that loads liblumen_app.so, built by scripts/build-android.sh
// (cargo-ndk) into app/src/main/jniLibs. See docs/mobile.md.
pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
    }
}

rootProject.name = "lumen"
include(":app")
