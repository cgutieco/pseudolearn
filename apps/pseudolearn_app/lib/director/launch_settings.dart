import 'dart:convert';
import 'dart:io';
import 'package:path/path.dart' as p;

const String launchFileName = 'director-launch.json';
const String _definedPort = String.fromEnvironment('DIRECTOR_PORT');
const String _definedToken = String.fromEnvironment('DIRECTOR_TOKEN');
const int _defaultPort = 8765;

final class LaunchSettings {
  final int port;
  final String token;

  const LaunchSettings({required this.port, required this.token});

  factory LaunchSettings.read(Map<String, String> environment, {String? launchFile}) {
    final written = _decode(launchFile);
    final port = environment['PSEUDOLEARN_DIRECTOR_PORT'] ?? written['port']?.toString() ?? _definedPort;
    final token = environment['PSEUDOLEARN_DIRECTOR_TOKEN'] ?? written['token']?.toString() ?? _definedToken;
    return LaunchSettings(port: int.tryParse(port) ?? _defaultPort, token: token);
  }

  static LaunchSettings current(Directory documents) {
    final file = File(p.join(documents.path, launchFileName));
    final contents = file.existsSync() ? file.readAsStringSync() : null;
    if (contents != null) file.deleteSync();
    return LaunchSettings.read(Platform.environment, launchFile: contents);
  }

  static Map<String, Object?> _decode(String? contents) {
    try {
      final decoded = jsonDecode(contents ?? '{}');
      return decoded is Map<String, Object?> ? decoded : const {};
    } on FormatException {
      return const {};
    }
  }
}
