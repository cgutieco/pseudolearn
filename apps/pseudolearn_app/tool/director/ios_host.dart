import 'dart:convert';
import 'dart:io';
import 'package:path/path.dart' as p;
import 'director_failure.dart';
import 'director_paths.dart';
import 'director_session.dart';
import 'shell.dart';

const String _simulatorName = 'PseudoLearn Director';
const String _deviceType = 'iPhone 18 Pro';
const String _bundleId = 'com.pseudolearn.app';

final String _builtApp = p.join(appRoot, 'build', 'ios', 'iphonesimulator', 'Runner.app');

Future<void> buildIosDemo() async {
  await runTool(
    'flutter',
    ['build', 'ios', '--simulator', '--debug', '-t', 'lib/main_demo.dart'],
    workingDirectory: appRoot,
    environment: {'FLUTTER_XCODE_ARCHS': 'arm64'},
  );
}

Future<DirectorSession> startIosDemo({
  required int port,
  required String token,
  required String appearance,
}) async {
  if (!Directory(_builtApp).existsSync()) {
    throw const ToolFailure('The iOS demo app is not built; run "build ios"');
  }
  final device = await _prepareSimulator(appearance);
  await runTool('xcrun', ['simctl', 'install', device, _builtApp]);
  final container = await runTool('xcrun', ['simctl', 'get_app_container', device, _bundleId, 'data']);
  File(p.join(container, 'Documents', 'director-launch.json'))
    ..createSync(recursive: true)
    ..writeAsStringSync(jsonEncode({'port': port, 'token': token}));
  await runTool('xcrun', ['simctl', 'launch', '--terminate-running-process', device, _bundleId]);
  return DirectorSession(platform: 'ios', port: port, token: token, bundleId: _bundleId, device: device);
}

Future<void> stopIosDemo(DirectorSession session) async {
  await runTool('xcrun', ['simctl', 'terminate', session.device!, session.bundleId]);
}

Future<String> _prepareSimulator(String appearance) async {
  final device = await _findSimulator() ?? await runTool(
    'xcrun',
    ['simctl', 'create', _simulatorName, _deviceType],
  );
  await runTool('xcrun', ['simctl', 'bootstatus', device, '-b']);
  await runTool('xcrun', ['simctl', 'ui', device, 'appearance', appearance]);
  await runTool('xcrun', [
    'simctl', 'status_bar', device, 'override',
    '--time', '9:41',
    '--dataNetwork', 'wifi', '--wifiMode', 'active', '--wifiBars', '3',
    '--cellularMode', 'active', '--cellularBars', '4', '--operatorName', '',
    '--batteryState', 'charged', '--batteryLevel', '100',
  ]);
  return device;
}

Future<String?> _findSimulator() async {
  final listing = jsonDecode(
    await runTool('xcrun', ['simctl', 'list', 'devices', 'available', '--json']),
  ) as Map<String, Object?>;
  for (final devices in (listing['devices']! as Map<String, Object?>).values) {
    for (final device in (devices! as List).cast<Map<String, Object?>>()) {
      if (device['name'] == _simulatorName) return device['udid']! as String;
    }
  }
  return null;
}
