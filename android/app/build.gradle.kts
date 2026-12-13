import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

val ortVersion = "1.32.0" // как на ПК (setup.ps1)

// ONNX Runtime 1.32 падает на старой среде C++, которую кладёт в bin свой JDK 17 для Windows
// (msvcp140 14.36 против 14.5x в системе). Тесты гоняем на копии JDK с системной средой.
val windowsTestJdk = System.getProperty("os.name").startsWith("Windows") &&
    File(System.getenv("SystemRoot") ?: "C:\\Windows", "System32/msvcp140.dll").isFile
val testJdkHome = layout.buildDirectory.dir("test-jdk").get().asFile
if (windowsTestJdk && !File(testJdkHome, "bin/java.exe").isFile) {
    // копия делается при настройке: Gradle требует, чтобы java.exe уже существовал
    val javaHome = File(System.getProperty("java.home"))
    val system = File(System.getenv("SystemRoot") ?: "C:\\Windows", "System32")
    File(javaHome, "bin").copyRecursively(File(testJdkHome, "bin"), overwrite = true)
    for (name in listOf("msvcp140.dll", "vcruntime140.dll", "vcruntime140_1.dll")) {
        val replacement = File(system, name)
        if (replacement.isFile) replacement.copyTo(File(testJdkHome, "bin/$name"), overwrite = true)
    }
    for (dir in listOf("lib", "conf")) {
        val link = File(testJdkHome, dir)
        if (!link.exists()) {
            ProcessBuilder("cmd", "/c", "mklink", "/J", link.absolutePath, File(javaHome, dir).absolutePath)
                .redirectErrorStream(true).start().also { it.inputStream.readBytes() }.waitFor()
        }
    }
}

android {
    namespace = "io.github.ddyakovlev1.voicebridge"
    compileSdk = 36

    defaultConfig {
        applicationId = "io.github.ddyakovlev1.voicebridge"
        minSdk = 26
        targetSdk = 35
        versionCode = 1
        versionName = "1.0.0"
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }

    buildTypes {
        debug {
            // x86_64 нужен только эмулятору
            ndk { abiFilters += listOf("arm64-v8a", "x86_64") }
        }
        release {
            // -PwithX86 добавляет x86_64: проверить release-сборку на эмуляторе (на ARM-трансляции
            // эмулятора библиотека ONNX Runtime падает); в выпуск идёт только arm64
            ndk {
                abiFilters += if (project.hasProperty("withX86")) listOf("arm64-v8a", "x86_64") else listOf("arm64-v8a")
            }
            isMinifyEnabled = false
            // отладочный ключ этой машины (~/.android/debug.keystore): обновления ставятся поверх,
            // пока ключ на месте
            signingConfig = signingConfigs.getByName("debug")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    // модель лежит в APK как есть: её отображают в память прямо из файла APK
    androidResources {
        noCompress += listOf("onnx", "txt")
    }

    lint {
        checkReleaseBuilds = false
    }

    // образец речи для инструментального теста берётся из общих тестовых данных репозитория
    sourceSets {
        getByName("androidTest") {
            assets.srcDir("../../tests/fixtures")
        }
    }

    testOptions {
        unitTests.all {
            if (windowsTestJdk) {
                it.executable = testJdkHome.resolve("bin/java.exe").absolutePath
            }
            // энкодер 246 МБ читается в память отображением, но запас на разбор модели нужен
            it.maxHeapSize = "2g"
            it.jvmArgs("-Dfile.encoding=UTF-8")
        }
    }
}

kotlin {
    compilerOptions {
        jvmTarget.set(JvmTarget.JVM_17)
    }
}

dependencies {
    implementation("com.microsoft.onnxruntime:onnxruntime-android:$ortVersion")

    // настольный ONNX Runtime той же версии: Engine гоняется на JVM
    testImplementation("com.microsoft.onnxruntime:onnxruntime:$ortVersion")
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.jetbrains.kotlin:kotlin-test-junit:2.1.20")

    androidTestImplementation("androidx.test.ext:junit:1.2.1")
    androidTestImplementation("androidx.test:core:1.6.1")
    androidTestImplementation("androidx.test:runner:1.6.2")
    androidTestImplementation("androidx.test:rules:1.6.1")
    androidTestImplementation("androidx.test.uiautomator:uiautomator:2.3.0")
}

// В тестах нужен только настольный ONNX Runtime: его JAR несёт нативные библиотеки для JVM.
configurations.matching { it.name.startsWith("test") }.configureEach {
    exclude(group = "com.microsoft.onnxruntime", module = "onnxruntime-android")
}
