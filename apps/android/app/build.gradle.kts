import org.gradle.process.ExecOperations
import org.jetbrains.kotlin.gradle.dsl.JvmTarget
import javax.inject.Inject

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
}

val repository: File = rootDir.resolve("../..")

/** Runs scripts/build-android-ffi.sh. Cargo knows what is up to date. */
abstract class BuildFfi @Inject constructor(private val exec: ExecOperations) : DefaultTask() {
    @get:Internal
    abstract val script: RegularFileProperty

    @get:Input
    abstract val part: Property<String>

    @get:Input
    abstract val environment: MapProperty<String, String>

    @get:OutputDirectory
    abstract val output: DirectoryProperty

    init {
        outputs.upToDateWhen { false }
    }

    @TaskAction
    fun build() {
        exec.exec {
            environment(this@BuildFfi.environment.get())
            commandLine(script.get().asFile.path, part.get(), output.get().asFile.path)
        }
    }
}

fun registerFfi(name: String, what: String, folder: String, env: Map<String, String> = emptyMap()) =
    tasks.register<BuildFfi>(name) {
        group = "build"
        script = repository.resolve("scripts/build-android-ffi.sh")
        part = what
        environment = env
        output = layout.buildDirectory.dir("generated/ffi/$folder")
    }

val ffiBindings = registerFfi("generateFfiBindings", "bindings", "bindings")

/** Of -Pdsot.abis="arm64-v8a,x86_64", or all of them. */
val abis: List<String> = providers.gradleProperty("dsot.abis").getOrElse("arm64-v8a,armeabi-v7a,x86_64")
    .split(',', ' ').filter(String::isNotBlank)

fun registerFfiLibs(name: String, profile: String) = registerFfi(
    name,
    "libs",
    "libs-$profile",
    mapOf("DSOT_ANDROID_ABIS" to abis.joinToString(","), "DSOT_ANDROID_PROFILE" to profile),
)

/** Not optimized, unless -Pdsot.profile=release or DSOT_ANDROID_PROFILE says so. */
val ffiLibs = registerFfiLibs(
    "buildFfiLibs",
    providers.gradleProperty("dsot.profile")
        .orElse(providers.environmentVariable("DSOT_ANDROID_PROFILE"))
        .getOrElse("debug"),
)

/** Release builds of the app always have the optimized library. */
val ffiLibsRelease = registerFfiLibs("buildFfiLibsRelease", "release")

/** The version that belongs to the Rust crate. */
val verifierVersion: String =
    providers.fileContents(layout.projectDirectory.file("../../../Cargo.lock")).asText.get()
        .substringAfter("name = \"rustls-platform-verifier-android\"\nversion = \"")
        .substringBefore('"')

android {
    namespace = "pt.davidpires.dsot"
    compileSdk = 36

    defaultConfig {
        applicationId = "pt.davidpires.dsot"
        minSdk = 26
        targetSdk = 35
        versionCode = 11
        versionName = "0.10.0"
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        ndk { abiFilters += abis }
    }

    // Without a keystore, release builds are not signed. See docs/create-release.md.
    signingConfigs {
        providers.environmentVariable("DSOT_KEYSTORE_PATH").orNull?.takeIf(String::isNotBlank)?.let { path ->
            create("release") {
                storeFile = file(path)
                storePassword = providers.environmentVariable("DSOT_KEYSTORE_PASSWORD").orNull
                keyAlias = providers.environmentVariable("DSOT_KEY_ALIAS").orNull
                keyPassword = providers.environmentVariable("DSOT_KEY_PASSWORD").orNull
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            signingConfig = signingConfigs.findByName("release")
            vcsInfo.include = false
        }
    }

    // An encrypted list for Google Play, which F-Droid does not accept.
    dependenciesInfo {
        includeInApk = false
        includeInBundle = false
    }

    buildFeatures {
        buildConfig = true // for the version
        compose = true
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    testOptions { unitTests.isIncludeAndroidResources = true }

    lint {
        warningsAsErrors = true
        // Updates are done on purpose, not when a build happens to notice.
        disable += listOf("GradleDependency", "NewerVersionAvailable", "AndroidGradlePluginVersion", "OldTargetApi")
        // The ABIs are chosen with -Pdsot.abis; releases are only for ARM.
        disable += "ChromeOsAbiSupport"
    }
}

kotlin {
    compilerOptions { jvmTarget = JvmTarget.JVM_17 }
}

androidComponents {
    onVariants { variant ->
        variant.sources.kotlin?.addGeneratedSourceDirectory(ffiBindings, BuildFfi::output)
        variant.sources.jniLibs?.addGeneratedSourceDirectory(
            if (variant.buildType == "release") ffiLibsRelease else ffiLibs,
            BuildFfi::output,
        )
    }
}

dependencies {
    implementation(platform(libs.compose.bom))
    implementation(libs.activity.compose)
    implementation(libs.adaptive)
    implementation(libs.adaptive.layout)
    implementation(libs.adaptive.navigation)
    implementation(libs.compose.material3)
    implementation(libs.compose.navigation.suite)
    implementation(libs.compose.ui)
    implementation(libs.core)
    implementation(libs.coroutines.android)
    implementation(libs.coroutines.guava)
    implementation(libs.documentfile)
    implementation(libs.lifecycle.runtime)
    implementation(libs.lifecycle.viewmodel)
    implementation(libs.media3.common)
    implementation(libs.media3.exoplayer)
    implementation(libs.media3.session)
    implementation(libs.serialization.json)
    implementation(libs.window)
    implementation(variantOf(libs.jna) { artifactType("aar") })
    implementation(libs.rustls.platform.verifier) { version { strictly(verifierVersion) } }

    debugImplementation(libs.compose.ui.test.manifest)
    testImplementation(platform(libs.compose.bom))
    testImplementation(libs.compose.ui.test)
    testImplementation(libs.coroutines.test)
    testImplementation(libs.junit)
    testImplementation(libs.robolectric)
    testImplementation(libs.test.ext)
    androidTestImplementation(libs.test.ext)
    androidTestImplementation(libs.test.runner)
}
