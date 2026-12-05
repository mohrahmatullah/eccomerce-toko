import 'dart:async';
import 'dart:convert';

import 'package:dio/dio.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:seller/core/push/fcm_service.dart';

class FakeGateway implements PushGateway {
  bool permission = true;
  String? token = 'tok-1';
  final refresh = StreamController<String>.broadcast();
  final channels = <PushChannel>[];

  @override
  Future<bool> requestPermission() async => permission;
  @override
  Future<String?> getToken() async => token;
  @override
  Stream<String> get onTokenRefresh => refresh.stream;
  @override
  Future<void> createChannel(PushChannel c) async => channels.add(c);
}

class Server implements HttpClientAdapter {
  final calls = <({String method, String path, Object? body, Object? auth})>[];
  int status = 204;

  @override
  Future<ResponseBody> fetch(
    RequestOptions o,
    Stream<List<int>>? s,
    Future<void>? c,
  ) async {
    calls.add((
      method: o.method,
      path: o.path,
      body: o.data,
      auth: o.extra['auth'],
    ));
    return ResponseBody.fromString(
      status == 204 ? '' : jsonEncode({'error': 'x'}),
      status,
      headers: {
        Headers.contentTypeHeader: [Headers.jsonContentType],
      },
    );
  }

  @override
  void close({bool force = false}) {}
}

Future<void> settle() => Future<void>.delayed(const Duration(milliseconds: 20));

void main() {
  late FakeGateway gw;
  late Server server;
  late StreamController<bool> online;
  late FcmService svc;

  setUp(() {
    gw = FakeGateway();
    server = Server();
    online = StreamController<bool>.broadcast();
    final dio = Dio(BaseOptions(baseUrl: 'http://api.invalid'))
      ..httpClientAdapter = server;
    svc = FcmService(
      gateway: gw,
      dio: dio,
      registerPath: '/seller/devices/fcm',
      channels: const [newOrderAlarmChannel],
      online: online.stream,
    );
  });

  tearDown(() async {
    await svc.stop();
  });

  test('start mendaftarkan token sekali ke endpoint seller (auth)', () async {
    await svc.start();
    expect(server.calls, hasLength(1));
    final c = server.calls.single;
    expect(c.method, 'PUT');
    expect(c.path, '/seller/devices/fcm');
    expect(c.body, {'fcm_token': 'tok-1'});
    expect(c.auth, true);
  });

  test('membuat channel new_order_alarm (max, alarm, id-ID)', () async {
    await svc.start();
    expect(gw.channels, hasLength(1));
    final ch = gw.channels.single;
    expect(ch.id, 'new_order_alarm');
    expect(ch.name, 'Pesanan baru');
    expect(ch.max, true);
    expect(ch.alarmSound, true);
  });

  test('start dua kali tidak menggandakan pendaftaran', () async {
    await svc.start();
    await svc.start();
    expect(server.calls, hasLength(1));
  });

  test('daftar ulang saat token refresh', () async {
    await svc.start();
    gw.refresh.add('tok-2');
    await settle();
    expect(server.calls, hasLength(2));
    expect(server.calls.last.body, {'fcm_token': 'tok-2'});
  });

  test('izin ditolak: tidak mendaftar', () async {
    gw.permission = false;
    await svc.start();
    expect(server.calls, isEmpty);
  });

  test('token kosong atau null: tidak mendaftar', () async {
    gw.token = '';
    await svc.start();
    gw.token = null;
    await svc.stop();
    await svc.start();
    gw.refresh.add('');
    await settle();
    expect(server.calls, isEmpty);
  });

  test('belum start (belum login) atau sudah stop: tidak mendaftar', () async {
    gw.refresh.add('tok-x');
    online.add(true);
    await settle();
    expect(server.calls, isEmpty);
    await svc.start();
    await svc.stop();
    server.calls.clear();
    gw.refresh.add('tok-y');
    online.add(true);
    await settle();
    expect(server.calls, isEmpty);
  });

  test('gagal lalu online kembali: diulang sekali, lalu tidak lagi', () async {
    server.status = 500;
    await svc.start();
    expect(server.calls, hasLength(1));
    server.status = 204;
    online.add(false);
    await settle();
    expect(server.calls, hasLength(1));
    online.add(true);
    await settle();
    expect(server.calls, hasLength(2));
    online.add(true);
    await settle();
    expect(server.calls, hasLength(2));
  });
}
