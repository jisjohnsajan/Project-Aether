package dev.aether.android.bridge

import android.app.ActivityManager
import android.content.Context
import android.content.pm.PackageManager

/**
 * Real device graphics capability probing — used by About diagnostics and (in
 * the future) engine backend selection.
 *
 * Checks performed (no GPU context is ever created here):
 *  1. Vulkan support via PackageManager.hasSystemFeature:
 *     - FEATURE_VULKAN_HARDWARE_VERSION ("android.hardware.vulkan.version")
 *     - FEATURE_VULKAN_HARDWARE_CLASS   ("android.hardware.vulkan.level")
 *     Both constants were added in API 24; our minSdk is 29 (Android 10), so
 *     referencing them directly is safe on every supported device — no
 *     Build.VERSION guard required.
 *  2. OpenGL ES 3.0 via ActivityManager.deviceConfigurationInfo.reqGlEsVersion
 *     (packed hex: 0x30000 == GLES 3.0).
 *
 * 16 KiB page-size note: devices shipping 16 KiB kernels (Android 15+ class
 * hardware, enforced from API 35+) load only page-aligned native libraries.
 * The Rust core must therefore be built with NDK r28c+, whose linker defaults
 * to -Wl,-z,max-page-size=16384. Verify the produced libaether_ffi.so with:
 *     llvm-readelf -l libaether_ffi.so   # LOAD alignment must be 16384 (0x4000)
 */
object GraphicsCapability {

    /** The backend the engine should target on this device. */
    sealed class GraphicsBackend {
        data object Vulkan : GraphicsBackend()
        data object OpenGLES3 : GraphicsBackend()
        data object None : GraphicsBackend()
    }

    data class GraphicsReport(
        val backend: GraphicsBackend,
        val vulkanVersionFeature: Boolean,
        val vulkanClassFeature: Boolean,
        val glesVersion: Int, // packed hex, e.g. 0x30000
        val supportsGles3: Boolean,
        /** Raw major.minor of the reported GLES version, e.g. "3.2". */
        val glesVersionLabel: String,
        val notes: List<String>,
    ) {
        /** Technical summary string for diagnostics surfaces (About). */
        val summary: String
            get() = when (backend) {
                is GraphicsBackend.Vulkan ->
                    "Vulkan-capable (android.hardware.vulkan.version present; GLES $glesVersionLabel fallback available)"
                is GraphicsBackend.OpenGLES3 ->
                    "OpenGL ES $glesVersionLabel (reqGlEsVersion 0x${glesVersion.toString(16)})"
                is GraphicsBackend.None ->
                    "No Vulkan feature and GLES below 3.0 — no usable backend detected"
            }
    }

    fun detect(context: Context): GraphicsReport {
        val pm = context.packageManager
        val vulkanVersion = pm.hasSystemFeature(PackageManager.FEATURE_VULKAN_HARDWARE_VERSION)
        // "android.hardware.vulkan.level" is the Vulkan capability-class
        // feature; the SDK does not expose it as a PackageManager constant, so
        // the string form is used (hasSystemFeature takes the raw name).
        val vulkanClass = pm.hasSystemFeature("android.hardware.vulkan.level")

        // getSystemService(Class) is available from API 23+; returns null only on
        // exotic devices — treat as "no info" rather than crashing.
        val activityManager = runCatching {
            context.getSystemService(ActivityManager::class.java)
        }.getOrNull()
        val glesVersion = activityManager?.deviceConfigurationInfo?.reqGlEsVersion ?: 0
        val supportsGles3 = glesVersion >= 0x30000
        val glesLabel = "${glesVersion ushr 16}.${glesVersion and 0xFFFF}"

        val backend = when {
            vulkanVersion -> GraphicsBackend.Vulkan
            supportsGles3 -> GraphicsBackend.OpenGLES3
            else -> GraphicsBackend.None
        }

        val notes = buildList {
            if (vulkanClass) add("FEATURE_VULKAN_HARDWARE_CLASS present")
            add(
                "16 KiB page size: the core must be built with NDK r28c+ so " +
                    "libaether_ffi.so is linked with 16 KiB-aligned LOAD segments " +
                    "(required on 16 KiB-kernel Android 15+ devices)."
            )
        }

        return GraphicsReport(
            backend = backend,
            vulkanVersionFeature = vulkanVersion,
            vulkanClassFeature = vulkanClass,
            glesVersion = glesVersion,
            supportsGles3 = supportsGles3,
            glesVersionLabel = glesLabel,
            notes = notes,
        )
    }
}
