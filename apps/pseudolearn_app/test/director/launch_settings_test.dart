import 'package:flutter_test/flutter_test.dart';
import 'package:pseudolearn_app/director/launch_settings.dart';

void main() {
  test('environment wins over the launch file', () {
    final settings = LaunchSettings.read(
      {'PSEUDOLEARN_DIRECTOR_PORT': '9100', 'PSEUDOLEARN_DIRECTOR_TOKEN': 'env'},
      launchFile: '{"port": 9200, "token": "file"}',
    );
    expect(settings.port, 9100);
    expect(settings.token, 'env');
  });

  test('the launch file supplies port and token without environment', () {
    final settings = LaunchSettings.read(const {}, launchFile: '{"port": 9200, "token": "file"}');
    expect(settings.port, 9200);
    expect(settings.token, 'file');
  });

  test('a missing or damaged launch file leaves the server without token', () {
    for (final contents in [null, '', 'not json', '[1]']) {
      final settings = LaunchSettings.read(const {}, launchFile: contents);
      expect(settings.port, 8765);
      expect(settings.token, isEmpty);
    }
  });
}
