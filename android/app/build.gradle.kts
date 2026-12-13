plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

// Same version as the desktop app (package.json).
val appVersion: String = Regex("\"version\"\\s*:\\s*\"([^\"]+)\"")
    .find(rootProject.file("../package.json").readText())?.groupValues?.get(1) ?: "0.0.0"
val versionParts = appVersion.split(".").map { it.toIntOrNull() ?: 0 } + listOf(0, 0, 0)

android {
    namespace = "com.gamevault.remote"
    compileSdk = 35

    defaultConfig {
        applicationId = "com.gamevault.remote"
        minSdk = 26
        targetSdk = 35
        versionCode = versionParts[0] * 10000 + versionParts[1] * 100 + versionParts[2]
        versionName = appVersion
    }

    // Release signing from GitHub secrets (see android/README.md). Without them the
    // build falls back to the debug key – installable, but updates need an uninstall.
    val keystore = System.getenv("ANDROID_KEYSTORE")
    signingConfigs {
        if (!keystore.isNullOrEmpty() && file(keystore).exists()) {
            create("release") {
                storeFile = file(keystore)
                storePassword = System.getenv("ANDROID_KEYSTORE_PASSWORD")
                keyAlias = System.getenv("ANDROID_KEY_ALIAS")
                keyPassword = System.getenv("ANDROID_KEY_PASSWORD")
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            signingConfig = signingConfigs.findByName("release") ?: signingConfigs.getByName("debug")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions {
        jvmTarget = "17"
    }
}

dependencies {
    // QR code scanner (camera screen); everything else uses only the Android platform.
    implementation("com.journeyapps:zxing-android-embedded:4.3.0")
}
