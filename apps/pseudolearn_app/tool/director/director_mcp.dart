import 'dart:convert';
import 'dart:io';
import 'director_catalog.dart';
import 'director_client.dart';
import 'director_failure.dart';
import 'director_lifecycle.dart';
import 'director_session.dart';

const String _prefix = 'app_';

Future<void> serveModelContext() async {
  final lines = stdin.transform(utf8.decoder).transform(const LineSplitter());
  await for (final line in lines) {
    if (line.trim().isEmpty) continue;
    final answer = await answerMessage(jsonDecode(line) as Map<String, Object?>);
    if (answer != null) stdout.writeln(jsonEncode(answer));
  }
}

Future<Map<String, Object?>?> answerMessage(Map<String, Object?> message) async {
  final id = message['id'];
  if (id == null) return null;
  final params = message['params'] as Map<String, Object?>? ?? const {};
  final result = switch (message['method']) {
    'initialize' => {
      'protocolVersion': params['protocolVersion'] ?? '2025-06-18',
      'capabilities': {'tools': <String, Object?>{}},
      'serverInfo': {'name': 'pseudolearn-app', 'version': '1.0.0'},
    },
    'ping' => <String, Object?>{},
    'tools/list' => {'tools': listedTools()},
    'tools/call' => await _call(params),
    _ => null,
  };
  if (result == null) {
    return {'jsonrpc': '2.0', 'id': id, 'error': {'code': -32601, 'message': 'Method not found'}};
  }
  return {'jsonrpc': '2.0', 'id': id, 'result': result};
}

List<Map<String, Object?>> listedTools() => [
  _tool(
    '${_prefix}start',
    'Launch the PseudoLearn demo app on the iOS simulator or macOS with disposable sample data',
    {'platform': {'type': 'string'}, 'build': {'type': 'boolean'}, 'seed': {'type': 'object'}},
    ['platform'],
  ),
  _tool('${_prefix}stop', 'Quit the demo app', const {}, const []),
  for (final entry in operationCatalog)
    _tool('$_prefix${entry.operation}', entry.summary, entry.properties, entry.required),
];

Map<String, Object?> _tool(String name, String description, Map<String, Object?> properties, List<String> required) => {
  'name': name,
  'description': description,
  'inputSchema': {'type': 'object', 'properties': properties, if (required.isNotEmpty) 'required': required},
};

Future<Map<String, Object?>> _call(Map<String, Object?> params) async {
  final name = (params['name'] as String? ?? '').replaceFirst(_prefix, '');
  final arguments = params['arguments'] as Map<String, Object?>? ?? const {};
  try {
    return {'content': [await _content(name, arguments)]};
  } on ToolFailure catch (failure) {
    return {'isError': true, 'content': [_textContent(failure.message)]};
  }
}

Future<Map<String, Object?>> _content(String name, Map<String, Object?> arguments) async {
  if (name == 'start') {
    final started = await startDemo(
      arguments['platform'] as String? ?? 'ios',
      build: arguments['build'] as bool? ?? false,
      seed: arguments['seed'] as Map<String, Object?>? ?? const {},
    );
    return _textContent(jsonEncode(started['screen']));
  }
  if (name == 'stop') {
    await stopDemo();
    return _textContent('stopped');
  }
  if (!operationCatalog.any((entry) => entry.operation == name)) {
    throw ToolFailure('Unknown tool "$_prefix$name"');
  }
  final result = await sendCommand(DirectorSession.current(), {...arguments, 'op': name});
  if (name == 'screenshot') return {'type': 'image', 'data': result['png'], 'mimeType': 'image/png'};
  return _textContent(jsonEncode(result));
}

Map<String, Object?> _textContent(String text) => {'type': 'text', 'text': text};
