// Без Android Studio: если local.properties нет, а SDK лежит в обычном месте, пишем его сами.
run {
    val local = file("local.properties")
    val fromEnv = System.getenv("ANDROID_HOME") ?: System.getenv("ANDROID_SDK_ROOT")
    val sdk = System.getenv("LOCALAPPDATA")?.let { File(it, "Android/Sdk") }
    if (!local.exists() && fromEnv == null && sdk != null && sdk.isDirectory) {
        local.writeText("sdk.dir=" + sdk.absolutePath.replace("\\", "\\\\") + "\n")
    }
}

pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
    }
}

rootProject.name = "voice-bridge"
include(":app")
