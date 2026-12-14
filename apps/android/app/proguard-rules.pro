# Project Aether — R8/ProGuard rules for the JNI + serialization surface.
#
# NOTE: release minification is currently DISABLED (isMinifyEnabled = false in
# app/build.gradle.kts). These rules exist so that enabling it later cannot
# silently break the native bridge or the JSON payloads.

# --- JNI bridge -----------------------------------------------------------
# Native method names must survive R8 renaming, or the resolution of the
# `external fun` declarations in dev.aether.android.bridge.AetherBridge fails
# at runtime with UnsatisfiedLinkError.
-keepclasseswithmembernames class dev.aether.android.bridge.* {
    native <methods>;
}
-keepclasseswithmembernames class dev.aether.android.bridge.** {
    native <methods>;
}

# --- kotlinx.serialization --------------------------------------------------
# Standard rules adapted from the kotlinx.serialization README for our
# `dev.aether.android.bridge` model classes.
-keepattributes *Annotation*, InnerClasses, Signature
-dontnote kotlinx.serialization.**

-keepclassmembers class dev.aether.android.bridge.** {
    *** Companion;
}
-keepclasseswithmembers class dev.aether.android.** {
    kotlinx.serialization.KSerializer serializer(...);
}
-keep,includedescriptorclasses class dev.aether.android.bridge.**$$serializer {
    *;
}
