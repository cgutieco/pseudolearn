import 'dart:convert';
import 'dart:io';
import 'director_catalog.dart';
import 'director_client.dart';
import 'director_failure.dart';
import 'director_lifecycle.dart';
import 'director_mcp.dart';
import 'director_session.dart';

const String _usage = '''
Controls the PseudoLearn demo app.

  build <ios|macos>
  start <ios|macos> [--build] [--seed file.json] [--window 1440x900]
  stop
  send '<json command>'
  screenshot <file.png>
  tree
  operations
  mcp
''';

Future<void> main(List<String> arguments) async {
  try {
    await _run(arguments);
  } on ToolFailure catch (failure) {
    stderr.writeln(failure.message);
    exitCode = 1;
  }
}

Future<void> _run(List<String> arguments) async {
  switch (arguments) {
    case ['build', final platform]:
      await buildDemo(platform);
    case ['start', final platform, ...final options]:
      _print(await startDemo(
        platform,
        build: options.contains('--build'),
        seed: _seed(_option(options, '--seed')),
        windowSize: _option(options, '--window') ?? '1440x900',
      ));
    case ['stop']:
      await stopDemo();
    case ['send', final command]:
      _print(await sendCommand(DirectorSession.current(), jsonDecode(command) as Map<String, Object?>));
    case ['screenshot', final path]:
      final shot = await sendCommand(DirectorSession.current(), {'op': 'screenshot'});
      File(path).writeAsBytesSync(base64Decode(shot['png']! as String));
      stdout.writeln('$path ${shot['width']}x${shot['height']}');
    case ['tree']:
      final tree = await sendCommand(DirectorSession.current(), {'op': 'tree'});
      for (final node in tree['nodes']! as List) {
        stdout.writeln(jsonEncode(node));
      }
    case ['operations']:
      for (final entry in operationCatalog) {
        stdout.writeln('${entry.operation.padRight(11)} ${entry.summary}');
      }
    case ['mcp']:
      await serveModelContext();
    default:
      stderr.write(_usage);
      exitCode = 64;
  }
}

String? _option(List<String> options, String name) {
  final position = options.indexOf(name);
  return position >= 0 && position + 1 < options.length ? options[position + 1] : null;
}

Map<String, Object?> _seed(String? path) {
  if (path == null) return const {};
  final file = File(path);
  if (!file.existsSync()) throw ToolFailure('Seed file not found: $path');
  return jsonDecode(file.readAsStringSync()) as Map<String, Object?>;
}

void _print(Map<String, Object?> value) => stdout.writeln(jsonEncode(value));
