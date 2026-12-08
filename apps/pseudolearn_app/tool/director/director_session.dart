import 'dart:convert';
import 'dart:io';
import 'director_failure.dart';
import 'director_paths.dart';

final class DirectorSession {
  final String platform;
  final int port;
  final String token;
  final String bundleId;
  final String? device;
  final int? processId;

  const DirectorSession({
    required this.platform,
    required this.port,
    required this.token,
    required this.bundleId,
    this.device,
    this.processId,
  });

  factory DirectorSession.fromJson(Map<String, Object?> json) => DirectorSession(
    platform: json['platform']! as String,
    port: json['port']! as int,
    token: json['token']! as String,
    bundleId: json['bundleId']! as String,
    device: json['device'] as String?,
    processId: json['processId'] as int?,
  );

  static DirectorSession current() {
    final file = File(sessionFile);
    if (!file.existsSync()) {
      throw const ToolFailure('No demo app is running; start one with "start ios" or "start macos"');
    }
    return DirectorSession.fromJson(jsonDecode(file.readAsStringSync()) as Map<String, Object?>);
  }

  static DirectorSession? running() => File(sessionFile).existsSync() ? current() : null;

  Map<String, Object?> toJson() => {
    'platform': platform,
    'port': port,
    'token': token,
    'url': 'http://127.0.0.1:$port/command',
    'bundleId': bundleId,
    if (device != null) 'device': device,
    if (processId != null) 'processId': processId,
  };

  void save() {
    File(sessionFile)
      ..createSync(recursive: true)
      ..writeAsStringSync(jsonEncode(toJson()));
    Process.runSync('chmod', ['600', sessionFile]);
  }

  static void forget() {
    final file = File(sessionFile);
    if (file.existsSync()) file.deleteSync();
  }
}
