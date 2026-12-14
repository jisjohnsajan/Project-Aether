package dev.aether.android.bridge

import android.content.Context
import android.os.Build
import android.util.Log
import org.apache.commons.compress.archivers.tar.TarArchiveInputStream
import org.tukaani.xz.XZInputStream
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.util.zip.CRC32

/**
 * First-run JRE extraction for the Java engine (M2, session 4).
 *
 * The universal APK ships the audited mobile OpenJDK 17 archives (see
 * runtimes/openjdk-mobile/MANIFEST.md) as compressed assets under
 * `assets/jre/<abi>/jre17.tar.xz` — one per supported ABI, including both
 * 32-bit ABIs. On first run each archive is extracted to
 * `<filesDir>/aether/runtimes/<abi>/`, the layout the Rust engine's
 * `discover_bundled_runtime` probes (`lib/server/libjvm.so` + `release`).
 *
 * Only the CURRENT device's ABI is extracted (the other archives stay
 * compressed in the APK; a universal APK does not pay 4× the disk).
 *
 * Failures are honest: [Result.failure] messages surface in the app state;
 * the Java engine then reports Unavailable (no JVM library found) instead
 * of pretending a runtime exists.
 */
object JreInstaller {
    private const val TAG = "JreInstaller"
    private const val ASSET_ROOT = "jre"
    private const val MARKER = ".jre-extracted"

    /** The asset-directory name for the device's primary ABI. */
    fun assetAbi(): String = Build.SUPPORTED_ABIS.firstOrNull() ?: "arm64-v8a"

    /** True when the extraction for this device is already complete. */
    fun isExtracted(root: File): Boolean {
        val abi = assetAbi()
        val home = File(root, "runtimes/$abi")
        if (!File(home, "lib/server/libjvm.so").isFile) return false
        return File(home, MARKER).isFile
    }

    /**
     * Extract the bundled JRE for this device's ABI into
     * `root/runtimes/<abi>/`. Idempotent; safe to call on every bootstrap.
     */
    fun ensureJre(context: Context, root: File): Result<Unit> {
        val abi = assetAbi()
        if (isExtracted(root)) {
            Log.i(TAG, "JRE already extracted for $abi")
            return Result.success(Unit)
        }
        val assetPath = "$ASSET_ROOT/$abi/jre17.tar.xz"
        return try {
            val am = context.assets
            val home = File(root, "runtimes/$abi")
            home.mkdirs()
            val crc = CRC32()
            am.open(assetPath).use { raw ->
                XZInputStream(raw).use { xz ->
                    TarArchiveInputStream(xz).use { tar ->
                        while (true) {
                            val entry = tar.nextTarEntry ?: break
                            val name = entry.name.trimStart('.', '/')
                            if (name.isEmpty() || entry.isDirectory) continue
                            val out = File(home, name)
                            out.parentFile?.mkdirs()
                            FileOutputStream(out).use { fs ->
                                var read: Int
                                val buf = ByteArray(1 shl 16)
                                while (tar.read(buf).also { read = it } >= 0) {
                                    fs.write(buf, 0, read)
                                    crc.update(buf, 0, read)
                                }
                            }
                            // Preserve the executable bit the JVM needs
                            // (jspawnhelper / jexec). Kotlin has no octal
                            // literals: 0x49 == 0o111 == rwxr-x--x mask bit.
                            if (entry.mode and 0x49 != 0) {
                                out.setExecutable(true, false)
                            }
                        }
                    }
                }
            }
            if (!File(home, "lib/server/libjvm.so").isFile) {
                throw IOException("libjvm.so missing after extraction for $abi")
            }
            File(home, MARKER).writeText("crc32=${crc.value}\nabi=$abi\n")
            Log.i(TAG, "JRE extracted for $abi (crc32=${crc.value})")
            Result.success(Unit)
        } catch (t: Throwable) {
            Log.e(TAG, "JRE extraction failed for $abi", t)
            Result.failure(t)
        }
    }
}
