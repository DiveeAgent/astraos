plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}
// one place for the version: phone/version.txt ("1.0"); 1.2.3 becomes 10203
val version = rootProject.file("version.txt").readText().trim()
val number = (version.split(".").map { it.toInt() } + listOf(0, 0)).let { it[0] * 10000 + it[1] * 100 + it[2] }

android {
    namespace = "it.astraos.my"
    compileSdk = 36
    defaultConfig {
        applicationId = "it.astraos.my"
        minSdk = 26
        targetSdk = 35
        versionCode = number
        versionName = version
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        buildConfigField("String", "BASE", "\"https://astraos.it\"")
    }
    // web: from the site. full: also notifications, and mouse and keys on the screen; it is
    // installed with a cable, because Play Protect blocks those two in apps from a browser
    flavorDimensions += "way"
    productFlavors {
        create("web") { dimension = "way"; buildConfigField("boolean", "FULL", "false"); buildConfigField("boolean", "PLAY", "false") }
        create("full") { dimension = "way"; buildConfigField("boolean", "FULL", "true"); buildConfigField("boolean", "PLAY", "false") }
        // for the Play Store: notifications, but nothing that the store does not let in
        create("play") { dimension = "way"; targetSdk = 36; buildConfigField("boolean", "FULL", "false"); buildConfigField("boolean", "PLAY", "true") }
    }
    buildTypes {
        debug {
            applicationIdSuffix = ".trial"
            // (all names lead to the computer it is tried out with: adb reverse tcp:8080 tcp:8080)
            buildConfigField("String", "BASE", "\"http://astra.localhost:8080\"")
        }
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "rules.pro")
        }
    }
    compileOptions { sourceCompatibility = JavaVersion.VERSION_17; targetCompatibility = JavaVersion.VERSION_17 }
    buildFeatures { compose = true; buildConfig = true }
    packaging { resources.excludes += setOf("META-INF/*.kotlin_module", "META-INF/versions/**", "kotlin/**", "DebugProbesKt.bin") }
    sourceSets { getByName("web").kotlin.srcDir("src/untouched/kotlin"); getByName("play").kotlin.srcDir("src/untouched/kotlin"); getByName("full").kotlin.srcDir("src/heard/kotlin"); getByName("play").kotlin.srcDir("src/heard/kotlin") }
    // (all languages in each: one chooses it in the settings of the phone, for the app alone)
    bundle { language { enableSplit = false } }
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
    implementation("com.squareup.okhttp3:okhttp:4.12.0")
    androidTestImplementation(platform("androidx.compose:compose-bom:2025.06.01"))
    androidTestImplementation("androidx.compose.ui:ui-test-junit4")
    androidTestImplementation("androidx.test:runner:1.6.2")
    androidTestImplementation("androidx.test.ext:junit:1.2.1")
    androidTestImplementation("androidx.test.uiautomator:uiautomator:2.3.0")
    debugImplementation("androidx.compose.ui:ui-test-manifest")
}
