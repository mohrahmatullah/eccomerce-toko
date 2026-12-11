import java.util.Properties

plugins {
    id("com.android.application")
    // The Flutter Gradle Plugin must be applied after the Android and Kotlin Gradle plugins.
    id("dev.flutter.flutter-gradle-plugin")
}

// Plugin google-services hanya dipasang bila berkas konfigurasi Firebase ada (berkas rahasia,
// tidak di-commit; dari CI). Tanpa itu push nonaktif tetapi build dan aplikasi tetap jalan.
val hasGoogleServices = projectDir.walkTopDown().maxDepth(3).any { it.name == "google-services.json" }
if (hasGoogleServices) apply(plugin = "com.google.gms.google-services")

android {
    namespace = "com.daridanke.seller"
    compileSdk = 37 // flutter_local_notifications dan androidx.core 1.19 butuh >= 37
    ndkVersion = flutter.ndkVersion

    compileOptions {
        isCoreLibraryDesugaringEnabled = true // flutter_local_notifications
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    defaultConfig {
        applicationId = "com.daridanke.seller"
        // You can update the following values to match your application needs.
        // For more information, see: https://flutter.dev/to/review-gradle-config.
        minSdk = 26 // Android 8.0+ (FRD §7)
        targetSdk = flutter.targetSdkVersion
        // Uses the version code from pubspec.yaml. When using split APKs, 1000 * ABI_VERSION
        // is added automatically by Flutter. (https://developer.android.com/studio/build/configure-apk-splits#configure-APK-versions)
        // You can force using the value of versionCode by specifying the `-P force-version-code-ignoring-abi=true`
        // flag during build.
        versionCode = flutter.versionCode
        versionName = flutter.versionName
    }

    // Keystore rilis dari CI (android/key.properties dibuat saat build; tidak pernah di-commit).
    val keystoreProps = Properties().apply {
        val f = rootProject.file("key.properties")
        if (f.exists()) f.inputStream().use { load(it) }
    }
    signingConfigs {
        create("release") {
            if (keystoreProps.isNotEmpty()) {
                keyAlias = keystoreProps.getProperty("keyAlias")
                keyPassword = keystoreProps.getProperty("keyPassword")
                storeFile = file(keystoreProps.getProperty("storeFile"))
                storePassword = keystoreProps.getProperty("storePassword")
            }
        }
    }

    // applicationId sama di semua flavor (L1 Package ID); flavor hanya membedakan label dan backend.
    buildFeatures { resValues = true } // label per flavor lewat resValue
    flavorDimensions += "env"
    productFlavors {
        create("dev") { dimension = "env"; resValue("string", "app_name", "DariDanKe Penjual (dev)") }
        create("staging") { dimension = "env"; resValue("string", "app_name", "DariDanKe Penjual (staging)") }
        create("prod") { dimension = "env"; resValue("string", "app_name", "DariDanKe Penjual") }
    }

    buildTypes {
        release {
            // Tanpa key.properties, build rilis gagal (tidak ada fallback ke kunci debug).
            signingConfig = signingConfigs.getByName("release")
            // SEC-40: R8 (shrink + obfuscate) dan pengecilan resource pada rilis.
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
        }
    }
}

kotlin {
    compilerOptions {
        jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17
    }
}

dependencies {
    coreLibraryDesugaring("com.android.tools:desugar_jdk_libs:2.1.5")
}

flutter {
    source = "../.."
}
