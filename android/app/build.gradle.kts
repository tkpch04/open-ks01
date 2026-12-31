import java.util.Properties

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

val signingProps = Properties().apply {
    val f = rootProject.file("signing.properties")
    if (f.exists()) f.inputStream().use { load(it) }
}

android {
    namespace = "org.openks01.companion"
    compileSdk = 35

    defaultConfig {
        applicationId = "org.openks01.companion"
        minSdk = 26
        targetSdk = 35
        versionCode = 19
        versionName = "2.10.0"
    }

    val ksPath = signingProps.getProperty("storeFile") ?: System.getenv("OPENKS01_KEYSTORE")
    val ksFile = ksPath?.let { rootProject.file(it) }
    signingConfigs {
        if (ksFile != null && ksFile.exists()) {
            create("release") {
                storeFile = ksFile
                storePassword = signingProps.getProperty("storePassword") ?: System.getenv("OPENKS01_KS_PASS")
                keyAlias = signingProps.getProperty("keyAlias") ?: System.getenv("OPENKS01_KEY_ALIAS") ?: "openks01"
                keyPassword = signingProps.getProperty("keyPassword") ?: System.getenv("OPENKS01_KEY_PASS")
                enableV1Signing = true
                enableV2Signing = true
                enableV3Signing = true
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro"
            )
            if (ksFile != null && ksFile.exists()) {
                signingConfig = signingConfigs.getByName("release")
            }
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
    implementation("androidx.core:core-ktx:1.15.0")
    implementation("androidx.appcompat:appcompat:1.7.0")
    implementation("com.google.android.material:material:1.12.0")
}
