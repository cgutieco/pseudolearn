import 'package:flutter_test/flutter_test.dart';

import '../../tool/director/director_mcp.dart';

void main() {
  test('every operation is offered as a tool with its required parameters', () {
    final tools = {for (final tool in listedTools()) tool['name']! as String: tool};
    expect(tools.keys, containsAll(['app_start', 'app_stop', 'app_tap', 'app_type', 'app_screenshot', 'app_reset']));
    final tap = tools['app_tap']!['inputSchema']! as Map<String, Object?>;
    expect(tap['required'], ['target']);
  });

  test('answers requests, ignores notifications and rejects unknown methods and tools', () async {
    final initialized = await answerMessage({'id': 1, 'method': 'initialize', 'params': <String, Object?>{}});
    expect(initialized!['result'], isA<Map<String, Object?>>());
    expect(await answerMessage({'method': 'notifications/initialized'}), isNull);
    final unknown = await answerMessage({'id': 2, 'method': 'resources/list'});
    expect(unknown!['error'], isA<Map<String, Object?>>());
    final tool = await answerMessage({'id': 3, 'method': 'tools/call', 'params': <String, Object?>{'name': 'app_fly'}});
    expect((tool!['result']! as Map<String, Object?>)['isError'], isTrue);
  });
}
