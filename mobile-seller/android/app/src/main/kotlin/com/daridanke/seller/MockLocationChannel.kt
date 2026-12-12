package com.daridanke.seller

import android.content.Context
import android.content.pm.PackageManager
import android.location.Location
import android.location.LocationManager
import android.os.Build
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodChannel

/** Kanal `com.daridanke/mock_location`: mock location, penyedia lokasi, dan sinyal informatif (SEC-10/11). */
object MockLocationChannel {
    private const val NAME = "com.daridanke/mock_location"

    fun register(engine: FlutterEngine, context: Context) {
        MethodChannel(engine.dartExecutor.binaryMessenger, NAME).setMethodCallHandler { call, result ->
            when (call.method) {
                "isMock" -> result.success(lastKnownIsMock(context))
                "hasProvider" -> result.success(hasProvider(context))
                "signals" -> result.success(signals(context))
                else -> result.notImplemented()
            }
        }
    }

    private fun manager(context: Context) =
        context.getSystemService(Context.LOCATION_SERVICE) as LocationManager

    /** Fitur perangkat, bukan `getProviders`: yang terakhir kosong bila izin lokasi belum diberikan. */
    private fun hasProvider(context: Context): Boolean =
        context.packageManager.hasSystemFeature(PackageManager.FEATURE_LOCATION)

    @Suppress("MissingPermission")
    private fun lastKnownIsMock(context: Context): Boolean {
        val m = manager(context)
        return try {
            m.getProviders(true).mapNotNull { m.getLastKnownLocation(it) }.any { isMock(it) }
        } catch (e: SecurityException) {
            false
        }
    }

    @Suppress("DEPRECATION")
    private fun isMock(l: Location): Boolean =
        if (Build.VERSION.SDK_INT >= 31) l.isMock else l.isFromMockProvider

    /** Informatif saja: tidak pernah menjadi satu-satunya dasar blokir. */
    private fun signals(context: Context): Map<String, Boolean> = mapOf(
        "emulator" to (Build.FINGERPRINT.startsWith("generic") ||
            Build.MODEL.contains("Emulator") || Build.MODEL.contains("sdk_gphone") ||
            Build.HARDWARE.contains("ranchu") || Build.HARDWARE.contains("goldfish")),
        "mock_app_installed" to false,
        "root" to listOf("/system/bin/su", "/system/xbin/su", "/sbin/su").any { java.io.File(it).exists() },
    )
}
