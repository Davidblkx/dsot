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

fun registerFfi(name: String, what: String, env: Map<String, String> = emptyMap()) =
    tasks.register<BuildFfi>(name) {
        group = "build"
        script = repository.resolve("scripts/build-android-ffi.sh")
        part = what
        environment = env
        output = layout.buildDirectory.dir("generated/ffi/$what")
    }

val ffiBindings = registerFfi("generateFfiBindings", "bindings")

/** For the ABIs of -Pdsot.abis="arm64-v8a", or all of them. */
val ffiLibs = registerFfi(
    "buildFfiLibs",
    "libs",
    providers.gradleProperty("dsot.abis").orNull?.let { mapOf("DSOT_ANDROID_ABIS" to it) }.orEmpty(),
)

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
        versionCode = 1
        versionName = "0.1.0"
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        ndk { abiFilters += listOf("arm64-v8a", "armeabi-v7a", "x86_64") }
    }

    buildFeatures { compose = true }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    testOptions { unitTests.isIncludeAndroidResources = true }

    lint {
        warningsAsErrors = true
        // Updates are done on purpose, not when a build happens to notice.
        disable += listOf("GradleDependency", "NewerVersionAvailable", "AndroidGradlePluginVersion", "OldTargetApi")
    }
}

kotlin {
    compilerOptions { jvmTarget = JvmTarget.JVM_17 }
}

androidComponents {
    onVariants { variant ->
        variant.sources.kotlin?.addGeneratedSourceDirectory(ffiBindings, BuildFfi::output)
        variant.sources.jniLibs?.addGeneratedSourceDirectory(ffiLibs, BuildFfi::output)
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
