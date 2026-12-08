plugins {
    id("com.android.application")
}

android {
    namespace = "com.hsh88888.rustpet"
    compileSdk = 36

    defaultConfig {
        // Claude 버전은 원본 앱과 나란히 설치되도록 applicationId 만 다르게 둔다(JNI 패키지는 그대로).
        applicationId = "com.hsh88888.rustpet.claude"
        minSdk = 26
        targetSdk = 36
        // CI 가 -PbuildNumber=<실행 번호> 를 넘기면 빌드마다 버전 코드가 올라가 덮어 설치된다.
        versionCode = 150 + ((project.findProperty("buildNumber") as String?)?.toIntOrNull() ?: 0)
        versionName = "1.5.0"
        // 순수 러스트 두뇌는 arm64-v8a JNI .so 로 들어간다.
        ndk {
            abiFilters += listOf("arm64-v8a")
        }
    }

    sourceSets["main"].jniLibs.srcDirs("src/main/jniLibs")

    signingConfigs {
        // 저장소에 들어 있는 고정 키 — 어느 PC·CI 에서 빌드해도 서명이 같아 덮어 설치가 된다.
        // (개인용 앱이라 공개 저장소에 두었다. 스토어 배포용 키로는 쓰지 말 것.)
        create("pet") {
            storeFile = rootProject.file("keystore/rustpet-claude.jks")
            storePassword = "rustpetclaude"
            keyAlias = "rustpet"
            keyPassword = "rustpetclaude"
        }
    }

    buildTypes {
        release {
            // 약 1MB 대로 줄이기 위해 R8 + 리소스 축소. 저장소의 고정 키로 서명한다.
            isMinifyEnabled = true
            isShrinkResources = true
            signingConfig = signingConfigs.getByName("pet")
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
        }
    }

    buildFeatures {
        buildConfig = true
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    testOptions {
        unitTests {
            isReturnDefaultValues = true
            all { it.testLogging { events("passed", "failed", "skipped") } }
        }
    }

    lint {
        abortOnError = false
        checkReleaseBuilds = false
    }

    packaging {
        resources.excludes += "/META-INF/{AL2.0,LGPL2.1}"
    }
}

dependencies {
    testImplementation("junit:junit:4.13.2")
}

// AGP 9 는 Kotlin 지원을 기본으로 끼워 넣는다. 이 앱은 표준 Java View 만 쓰므로
// kotlin-stdlib 을 빼서 dex 를 줄인다(APK 슬림).
configurations.configureEach {
    exclude(group = "org.jetbrains.kotlin", module = "kotlin-stdlib")
    exclude(group = "org.jetbrains.kotlin", module = "kotlin-stdlib-jdk8")
    exclude(group = "org.jetbrains.kotlin", module = "kotlin-stdlib-jdk7")
}
