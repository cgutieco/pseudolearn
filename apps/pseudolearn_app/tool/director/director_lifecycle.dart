import 'dart:io';
import 'dart:math';
import 'director_client.dart';
import 'director_failure.dart';
import 'director_session.dart';
import 'ios_host.dart';
import 'macos_host.dart';

Future<void> buildDemo(String platform) => switch (platform) {
  'ios' => buildIosDemo(),
  'macos' => buildMacosDemo(),
  _ => throw ToolFailure('Unknown platform "$platform"; use ios or macos'),
};

Future<Map<String, Object?>> startDemo(
  String platform, {
  Map<String, Object?> seed = const {},
  bool build = false,
  String windowSize = '1440x900',
}) async {
  await stopDemo();
  if (build) await buildDemo(platform);
  final port = await _freePort();
  final token = _newToken();
  final session = switch (platform) {
    'ios' => await startIosDemo(port: port, token: token, appearance: '${seed['theme'] ?? 'light'}'),
    'macos' => await startMacosDemo(port: port, token: token, windowSize: windowSize),
    _ => throw ToolFailure('Unknown platform "$platform"; use ios or macos'),
  };
  session.save();
  await waitForDirector(session);
  await sendCommand(session, {'op': 'configure', 'pointer': platform == 'ios' ? 'touch' : 'mouse'});
  final screen = await sendCommand(session, {...seed, 'op': 'reset'});
  return {...session.toJson(), 'screen': screen};
}

Future<void> stopDemo() async {
  final session = DirectorSession.running();
  if (session == null) return;
  try {
    await (session.platform == 'ios' ? stopIosDemo(session) : stopMacosDemo(session));
  } on ToolFailure catch (failure) {
    stderr.writeln('The demo app was already gone: ${failure.message.split('\n').first}');
  }
  DirectorSession.forget();
}

Future<int> _freePort() async {
  final socket = await ServerSocket.bind(InternetAddress.loopbackIPv4, 0);
  final port = socket.port;
  await socket.close();
  return port;
}

String _newToken() {
  final random = Random.secure();
  return List.generate(24, (_) => random.nextInt(256).toRadixString(16).padLeft(2, '0')).join();
}
