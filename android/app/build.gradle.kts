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

    // ONE fixed signing key for every build. Android installs an update over the old
    // app only if both carry the same signature – otherwise the app has to be
    // uninstalled first, and that deletes the pairing (the "phone forgotten after
    // update" bug). The key comes from GitHub secrets (CI) or from
    // ~/.gradle/gradle.properties (Android Studio, written by create-signing-key.ps1).
    fun secret(env: String, prop: String): String? =
        System.getenv(env)?.takeIf { it.isNotBlank() } ?: (project.findProperty(prop) as String?)?.takeIf { it.isNotBlank() }
    val keystore = secret("ANDROID_KEYSTORE", "gamevaultKeystore")
    val hasKey = keystore != null && file(keystore).exists()
    val onCi = System.getenv("CI") == "true"
    if (onCi && !hasKey) {
        throw GradleException(
            "No signing key: add the GitHub secrets ANDROID_KEYSTORE_BASE64, ANDROID_KEYSTORE_PASSWORD, " +
                "ANDROID_KEY_ALIAS and ANDROID_KEY_PASSWORD (see android/README.md). Without a fixed key every " +
                "APK gets a new signature and phones lose their pairing on each update.",
        )
    }
    signingConfigs {
        if (hasKey) {
            create("gamevault") {
                storeFile = file(keystore!!)
                storePassword = secret("ANDROID_KEYSTORE_PASSWORD", "gamevaultKeystorePassword")
                keyAlias = secret("ANDROID_KEY_ALIAS", "gamevaultKeyAlias")
                keyPassword = secret("ANDROID_KEY_PASSWORD", "gamevaultKeyPassword")
            }
        }
    }

    buildTypes {
        // Debug builds (Android Studio ▶) use the same key, so they install over the
        // GitHub APK and back without losing the pairing.
        debug {
            signingConfigs.findByName("gamevault")?.let { signingConfig = it }
        }
        release {
            isMinifyEnabled = false
            signingConfig = signingConfigs.findByName("gamevault") ?: signingConfigs.getByName("debug")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions {
        jvmTarget = "17"
    }
    // Lint still writes its findings into the log, but e.g. a missing translation must not
    // stop a release.
    lint {
        abortOnError = false
    }
}

dependencies {
    // QR code recognition only (pure Java). The camera screen is our own (Camera2),
    // everything else uses only the Android platform.
    implementation("com.google.zxing:core:3.5.3")
}
