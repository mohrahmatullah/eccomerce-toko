package com.daridanke.seller

import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine

class MainActivity : FlutterActivity() {
    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)
        MockLocationChannel.register(flutterEngine, applicationContext)
        SecureScreenChannel.register(flutterEngine, this)
    }
}
