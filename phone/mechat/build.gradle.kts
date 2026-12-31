// MeChat for Android. The engine (phone/engine, Rust) is built before this by
// phone/engine.sh, which puts it into src/main/jniLibs.
plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}
val version = file("version.txt").readText().trim()
val number = (version.split(".").map { it.toInt() } + listOf(0, 0)).let { it[0] * 10000 + it[1] * 100 + it[2] }

// gradle -Pplay: for the Play Store, which does not want that an app updates itself
val play = project.hasProperty("play")

android {
    namespace = "it.astraos.mechat"
    compileSdk = 36
    defaultConfig {
        applicationId = "it.astraos.mechat"
        minSdk = 26
        targetSdk = if (play) 36 else 35
        versionCode = number
        versionName = version
        buildConfigField("String", "BASE", "\"https://astraos.it\"")
        buildConfigField("boolean", "PLAY", "$play")
    }
    if (play) sourceSets { getByName("release").manifest.srcFile("src/play/AndroidManifest.xml") }
    // (all languages in each: one chooses it in the settings of the phone, for the app alone)
    bundle { language { enableSplit = false } }
    buildTypes {
        debug {
            applicationIdSuffix = ".trial"
            // (all names lead to the computer it is tried out with: adb reverse tcp:8080 tcp:8080)
            buildConfigField("String", "BASE", "\"http://astra.localhost:8080\"")
        }
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "../app/rules.pro")
        }
    }
    compileOptions { sourceCompatibility = JavaVersion.VERSION_17; targetCompatibility = JavaVersion.VERSION_17 }
    buildFeatures { compose = true; buildConfig = true }
    // (packed: the download is a third of the size)
    packaging { jniLibs.useLegacyPackaging = true; resources.excludes += setOf("META-INF/*.kotlin_module", "META-INF/versions/**", "kotlin/**", "DebugProbesKt.bin") }
    lint { checkReleaseBuilds = false; abortOnError = false }
}
kotlin { compilerOptions { jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17) } }

dependencies {
    implementation(platform("androidx.compose:compose-bom:2025.06.01"))
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.activity:activity-compose:1.10.1")
    implementation("androidx.core:core-ktx:1.16.0")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.9.1")
}
