plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

val appVersionCode = (project.findProperty("palagramVersionCode") as String?)?.toIntOrNull() ?: 1
val appVersionName = (project.findProperty("palagramVersionName") as String?) ?: "1.0"
val signingStore = System.getenv("PALAGRAM_KEYSTORE")
val signingPassword = System.getenv("PALAGRAM_KEYSTORE_PASSWORD")
val signingAlias = System.getenv("PALAGRAM_KEY_ALIAS") ?: "palagram"
val signingKeyPassword = System.getenv("PALAGRAM_KEY_PASSWORD") ?: signingPassword
val hasSigning = !signingStore.isNullOrBlank() && !signingPassword.isNullOrBlank()

android {
    namespace = "app.palagram"
    compileSdk = 35

    defaultConfig {
        applicationId = "app.palagram"
        minSdk = 24
        targetSdk = 35
        versionCode = appVersionCode
        versionName = appVersionName
        val webUrl = (project.findProperty("palagramWebUrl") as String?)
            ?: "https://brputktest013-design.github.io/palagram/"
        buildConfigField("String", "WEB_URL", "\"$webUrl\"")
        buildConfigField(
            "String",
            "OTA_URL",
            "\"https://github.com/brputktest013-design/palagram/releases/download/apk-latest/ota.json\""
        )
    }

    signingConfigs {
        if (hasSigning) {
            create("release") {
                storeFile = file(signingStore!!)
                storePassword = signingPassword
                keyAlias = signingAlias
                keyPassword = signingKeyPassword
                storeType = "PKCS12"
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            if (hasSigning) {
                signingConfig = signingConfigs.getByName("release")
            }
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro"
            )
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions {
        jvmTarget = "17"
    }
    buildFeatures {
        buildConfig = true
    }
}

dependencies {
    implementation("androidx.core:core-ktx:1.15.0")
    implementation("androidx.appcompat:appcompat:1.7.0")
    implementation("androidx.activity:activity-ktx:1.9.3")
    implementation("androidx.swiperefreshlayout:swiperefreshlayout:1.1.0")
}
