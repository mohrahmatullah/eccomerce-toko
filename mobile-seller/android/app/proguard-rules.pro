# R8/ProGuard rilis (SEC-40). Flutter dan plugin membawa consumer rules sendiri.
# Flutter engine mereferensikan Play Core (deferred components) yang tidak dipakai aplikasi ini.
-dontwarn com.google.android.play.core.**
-dontwarn io.flutter.embedding.engine.deferredcomponents.**
