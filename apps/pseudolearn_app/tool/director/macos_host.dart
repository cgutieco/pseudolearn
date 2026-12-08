import 'dart:io';
import 'package:path/path.dart' as p;
import 'director_failure.dart';
import 'director_paths.dart';
import 'director_session.dart';
import 'shell.dart';

const String _bundleId = 'com.pseudolearn.app.demo';

final String _builtApp = p.join(appRoot, 'build', 'macos', 'Build', 'Products', 'Debug', 'PseudoLearn.app');
final String _demoApp = p.join(directorHome, 'PseudoLearn Demo.app');
final String _executable = p.join(_demoApp, 'Contents', 'MacOS', 'PseudoLearn');

Future<void> buildMacosDemo() async {
  await runTool('flutter', ['build', 'macos', '--debug', '-t', 'lib/main_demo.dart'], workingDirectory: appRoot);
  Directory(directorHome).createSync(recursive: true);
  if (Directory(_demoApp).existsSync()) Directory(_demoApp).deleteSync(recursive: true);
  await runTool('ditto', [_builtApp, _demoApp]);
  await runTool('/usr/libexec/PlistBuddy', [
    '-c', 'Set :CFBundleIdentifier $_bundleId',
    p.join(_demoApp, 'Contents', 'Info.plist'),
  ]);
  final profile = File(p.join(_demoApp, 'Contents', 'embedded.provisionprofile'));
  if (profile.existsSync()) profile.deleteSync();
  await runTool('codesign', [
    '--force', '--deep', '--sign', '-',
    '--entitlements', p.join(appRoot, 'tool', 'director', 'demo.entitlements'),
    _demoApp,
  ]);
}

Future<DirectorSession> startMacosDemo({
  required int port,
  required String token,
  required String windowSize,
}) async {
  if (!File(_executable).existsSync()) {
    throw const ToolFailure('The macOS demo app is not built; run "build macos"');
  }
  final process = await Process.start(
    _executable,
    const [],
    environment: {
      'PSEUDOLEARN_DIRECTOR_PORT': '$port',
      'PSEUDOLEARN_DIRECTOR_TOKEN': token,
      'PSEUDOLEARN_WINDOW_SIZE': windowSize,
    },
    mode: ProcessStartMode.detached,
  );
  return DirectorSession(platform: 'macos', port: port, token: token, bundleId: _bundleId, processId: process.pid);
}

Future<void> stopMacosDemo(DirectorSession session) async {
  Process.killPid(session.processId!);
}
