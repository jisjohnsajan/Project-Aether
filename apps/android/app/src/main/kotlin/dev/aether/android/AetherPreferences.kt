package dev.aether.android

import android.content.Context

/**
 * Tiny SharedPreferences wrapper — only the first-run onboarding flag for now.
 * Kept deliberately dumb: no DataStore dependency, no migration surface.
 */
object AetherPreferences {

    private const val FILE = "aether_prefs"
    private const val KEY_ONBOARDED = "onboarded"

    fun isOnboarded(context: Context): Boolean =
        prefs(context).getBoolean(KEY_ONBOARDED, false)

    fun setOnboarded(context: Context) {
        prefs(context).edit().putBoolean(KEY_ONBOARDED, true).apply()
    }

    private fun prefs(context: Context) =
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE)
}
