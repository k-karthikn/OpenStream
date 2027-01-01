plugins {
    id("com.android.application")
    // The Flutter Gradle Plugin must be applied after the Android and Kotlin Gradle plugins.
    id("dev.flutter.flutter-gradle-plugin")
}

android {
    namespace = "dev.karthikn.openstream"
    compileSdk = flutter.compileSdkVersion
    ndkVersion = flutter.ndkVersion

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    defaultConfig {
        // TODO: Specify your own unique Application ID (https://developer.android.com/studio/build/application-id.html).
        applicationId = "dev.karthikn.openstream"
        // You can update the following values to match your application needs.
        // For more information, see: https://flutter.dev/to/review-gradle-config.
        minSdk = flutter.minSdkVersion
        targetSdk = flutter.targetSdkVersion
        // Uses the version code from pubspec.yaml. When using split APKs, 1000 * ABI_VERSION
        // is added automatically by Flutter. (https://developer.android.com/studio/build/configure-apk-splits#configure-APK-versions)
        // You can force using the value of versionCode by specifying the `-P force-version-code-ignoring-abi=true`
        // flag during build.
        versionCode = flutter.versionCode
        versionName = flutter.versionName
    }

    buildTypes {
        release {
            // TODO: Add your own signing config for the release build.
            // Signing with the debug keys for now, so `flutter run --release` works.
            signingConfig = signingConfigs.getByName("debug")
        }
    }
}

kotlin {
    compilerOptions {
        jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17
    }
}

flutter {
    source = "../.."
}

// Build the native bridge for the Android ABIs bundled with the app.
val rustWorkspace = rootProject.projectDir.parentFile.resolve("rust")
val rustJni = layout.buildDirectory.dir("generated/openstreamJni")
val ndkDirectory = androidComponents.sdkComponents.ndkDirectory
val buildOpenStreamRust by tasks.registering {
    inputs.dir(rustWorkspace.resolve("crates"))
    inputs.file(rustWorkspace.resolve("Cargo.toml"))
    inputs.file(rustWorkspace.resolve("Cargo.lock"))
    outputs.dir(rustJni)
    doLast {
        val host = when {
            System.getProperty("os.name").startsWith("Mac") -> "darwin-x86_64"
            System.getProperty("os.name").startsWith("Windows") -> "windows-x86_64"
            else -> "linux-x86_64"
        }
        val bin = ndkDirectory.get().asFile.resolve("toolchains/llvm/prebuilt/$host/bin")
        val targets = listOf(
            Triple("aarch64-linux-android", "aarch64-linux-android", "arm64-v8a"),
            Triple("armv7-linux-androideabi", "armv7a-linux-androideabi", "armeabi-v7a"),
            Triple("x86_64-linux-android", "x86_64-linux-android", "x86_64"),
        )
        for ((target, clangTarget, abi) in targets) {
            val suffix = if (host.startsWith("windows")) ".cmd" else ""
            val linker = bin.resolve("${clangTarget}24-clang$suffix")
            val process = ProcessBuilder(
                "cargo", "build", "--locked", "--release", "-p", "openstream-bridge",
                "--target", target, "--manifest-path", rustWorkspace.resolve("Cargo.toml").absolutePath,
            ).inheritIO()
            process.environment()["CARGO_TARGET_${target.uppercase().replace('-', '_')}_LINKER"] = linker.absolutePath
            process.environment()["CC_${target.replace('-', '_')}"] = linker.absolutePath
            process.environment()["AR_${target.replace('-', '_')}"] = bin.resolve(if (host.startsWith("windows")) "llvm-ar.exe" else "llvm-ar").absolutePath
            process.environment()["CARGO_TARGET_DIR"] = rustWorkspace.resolve("target/android").absolutePath
            check(process.start().waitFor() == 0) { "Rust build failed for $target" }
            val library = rustWorkspace.resolve("target/android/$target/release/libopenstream_bridge.so")
            val output = rustJni.get().asFile.resolve("$abi/libopenstream_bridge.so")
            output.parentFile.mkdirs()
            library.copyTo(output, overwrite = true)
        }
    }
}

android.sourceSets.getByName("main").jniLibs.srcDir(rustJni.get().asFile)
tasks.named("preBuild").configure { dependsOn(buildOpenStreamRust) }
