// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "com.mnx.keyboard"
    compileSdk = 35

    defaultConfig {
        applicationId = "com.mnx.keyboard"
        minSdk = 35
        targetSdk = 35
        // CI passes the run number: it is both the update order (versionCode) and the tag number
        val build = System.getenv("MNX_BUILD")?.toIntOrNull() ?: 1
        versionCode = build
        versionName = "0.2.1.$build"
        // the Rust library is built for 64-bit ARM only (CI copies it into src/main/jniLibs)
        ndk { abiFilters += "arm64-v8a" }
    }

    // CI passes a keystore through the environment; without one the debug key signs the build.
    val ks = System.getenv("MNX_KS")
    signingConfigs {
        if (ks != null) {
            create("mnx") {
                storeFile = file(ks)
                storePassword = System.getenv("MNX_KS_PASS")
                keyAlias = System.getenv("MNX_KS_ALIAS") ?: "mnx"
                keyPassword = System.getenv("MNX_KEY_PASS") ?: System.getenv("MNX_KS_PASS")
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            signingConfig = if (ks != null) signingConfigs.getByName("mnx") else signingConfigs.getByName("debug")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions { jvmTarget = "17" }

    packaging { jniLibs { useLegacyPackaging = false } }
}
