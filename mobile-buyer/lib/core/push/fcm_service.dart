import 'dart:async';

import 'package:dio/dio.dart';
import 'package:firebase_core/firebase_core.dart';
import 'package:firebase_messaging/firebase_messaging.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_local_notifications/flutter_local_notifications.dart';

/// Channel notifikasi Android. [alarmSound]: importance max + suara alarm (penjual).
class PushChannel {
  const PushChannel({
    required this.id,
    required this.name,
    required this.description,
    this.max = false,
    this.alarmSound = false,
  });
  final String id;
  final String name;
  final String description;
  final bool max;
  final bool alarmSound;
}

/// Penjual: pesanan baru. Importance max + suara alarm. Catatan: Android tidak mengizinkan
/// "suara berulang" diatur di channel; pengulangan (FLAG_INSISTENT) milik layar/notifikasi alarm
/// di change lain.
const newOrderAlarmChannel = PushChannel(
  id: 'new_order_alarm',
  name: 'Pesanan baru',
  description: 'Alarm saat ada pesanan baru masuk',
  max: true,
  alarmSound: true,
);

/// Pembeli: pembaruan status pesanan, notifikasi biasa.
const orderUpdatesChannel = PushChannel(
  id: 'order_updates',
  name: 'Update pesanan',
  description: 'Pembaruan status pesanan',
);

/// Abstraksi platform push supaya tes unit tidak butuh Firebase.
abstract class PushGateway {
  /// Minta izin POST_NOTIFICATIONS; true bila diberikan.
  Future<bool> requestPermission();

  /// Token FCM saat ini; null bila Firebase belum dikonfigurasi.
  Future<String?> getToken();
  Stream<String> get onTokenRefresh;
  Future<void> createChannel(PushChannel channel);
}

/// Implementasi nyata. Firebase diinisialisasi malas dan AMAN: tanpa `google-services.json`
/// galat ditangkap dan dicatat, semua operasi menjadi no-op (aplikasi tidak crash).
class FirebasePushGateway implements PushGateway {
  FirebasePushGateway({FlutterLocalNotificationsPlugin? local})
    : _local = local ?? FlutterLocalNotificationsPlugin();

  final FlutterLocalNotificationsPlugin _local;
  Future<bool>? _init;

  Future<bool> _ensureInit() => _init ??= () async {
    try {
      await Firebase.initializeApp();
      return true;
    } catch (e) {
      debugPrint('Push: Firebase tidak terkonfigurasi, push dimatikan ($e)');
      return false;
    }
  }();

  @override
  Future<bool> requestPermission() async {
    if (!await _ensureInit()) return false;
    try {
      final s = await FirebaseMessaging.instance.requestPermission();
      return s.authorizationStatus == AuthorizationStatus.authorized ||
          s.authorizationStatus == AuthorizationStatus.provisional;
    } catch (e) {
      debugPrint('Push: gagal meminta izin ($e)');
      return false;
    }
  }

  @override
  Future<String?> getToken() async {
    if (!await _ensureInit()) return null;
    try {
      // Server mengirim ke token registrasi FCM (bukan FID), jadi API lama ini sengaja dipakai.
      // ignore: deprecated_member_use
      return await FirebaseMessaging.instance.getToken();
    } catch (e) {
      debugPrint('Push: gagal mengambil token ($e)');
      return null;
    }
  }

  @override
  Stream<String> get onTokenRefresh async* {
    if (!await _ensureInit()) return;
    // ignore: deprecated_member_use
    yield* FirebaseMessaging.instance.onTokenRefresh;
  }

  @override
  Future<void> createChannel(PushChannel c) async {
    try {
      final android = _local
          .resolvePlatformSpecificImplementation<
            AndroidFlutterLocalNotificationsPlugin
          >();
      await android?.createNotificationChannel(
        AndroidNotificationChannel(
          c.id,
          c.name,
          description: c.description,
          importance: c.max ? Importance.max : Importance.defaultImportance,
          playSound: true,
          audioAttributesUsage: c.alarmSound
              ? AudioAttributesUsage.alarm
              : AudioAttributesUsage.notification,
        ),
      );
    } catch (e) {
      debugPrint('Push: gagal membuat channel ${c.id} ($e)');
    }
  }
}

/// Mendaftarkan token FCM ke server setelah login. [start] saat ada sesi, [stop] saat keluar.
/// Gagal (offline/server) ditandai tertunda lalu diulang saat online kembali.
class FcmService {
  FcmService({
    required this.gateway,
    required this.dio,
    required this.registerPath,
    required this.channels,
    required this.online,
  });

  final PushGateway gateway;
  final Dio dio;

  /// `/buyer/devices/fcm` atau `/seller/devices/fcm`.
  final String registerPath;
  final List<PushChannel> channels;
  final Stream<bool> online;

  StreamSubscription<String>? _refreshSub;
  StreamSubscription<bool>? _onlineSub;
  bool _running = false;
  String? _pending;

  Future<void> start() async {
    if (_running) return;
    _running = true;
    for (final c in channels) {
      await gateway.createChannel(c);
    }
    if (!_running) return;
    _onlineSub = online.listen((isOnline) {
      if (isOnline && _pending != null) unawaited(_register(_pending!));
    });
    _refreshSub = gateway.onTokenRefresh.listen((t) => _register(t));
    if (!await gateway.requestPermission() || !_running) return;
    final token = await gateway.getToken();
    if (token != null) await _register(token);
  }

  Future<void> stop() async {
    _running = false;
    _pending = null;
    await _refreshSub?.cancel();
    await _onlineSub?.cancel();
    _refreshSub = null;
    _onlineSub = null;
  }

  Future<void> _register(String token) async {
    if (!_running || token.isEmpty) return;
    try {
      await dio.put<void>(
        registerPath,
        data: {'fcm_token': token},
        options: Options(extra: {'auth': true}),
      );
      if (_pending == token) _pending = null;
    } on DioException catch (e) {
      _pending = token;
      debugPrint('Push: pendaftaran token gagal, diulang saat online ($e)');
    }
  }
}
