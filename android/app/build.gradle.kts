plugins {
    id("com.android.application") version "8.5.0"
}

android {
    namespace = "com.projectrecode.app"
    compileSdk = 34

    defaultConfig {
        applicationId = "com.projectrecode.app"
        minSdk = 26
        targetSdk = 34
        versionCode = 1
        versionName = "0.2.0"

        ndk {
            abiFilters += listOf("arm64-v8a")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_11
        targetCompatibility = JavaVersion.VERSION_11
    }

    packaging {
        jniLibs {
            useLegacyPackaging = false
        }
    }
}
