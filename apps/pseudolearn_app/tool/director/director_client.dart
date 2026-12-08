import 'dart:convert';
import 'dart:io';
import 'director_failure.dart';
import 'director_session.dart';

Future<Map<String, Object?>> sendCommand(
  DirectorSession session,
  Map<String, Object?> command,
) async {
  final client = HttpClient()..connectionTimeout = const Duration(seconds: 3);
  try {
    final request = await client.postUrl(Uri.parse('http://127.0.0.1:${session.port}/command'));
    request.headers
      ..set('x-director-token', session.token)
      ..contentType = ContentType.json;
    request.add(utf8.encode(jsonEncode(command)));
    final response = await request.close();
    final body = await utf8.decodeStream(response);
    if (response.statusCode != HttpStatus.ok) {
      throw ToolFailure('The demo app rejected the command (HTTP ${response.statusCode})');
    }
    return _unwrap(jsonDecode(body) as Map<String, Object?>);
  } on SocketException {
    throw const ToolFailure('The demo app is not answering; run "start" again');
  } finally {
    client.close(force: true);
  }
}

Future<Map<String, Object?>> waitForDirector(DirectorSession session) async {
  final clock = Stopwatch()..start();
  while (true) {
    try {
      return await sendCommand(session, {'op': 'info'});
    } on Object {
      if (clock.elapsed > const Duration(seconds: 90)) rethrow;
      await Future<void>.delayed(const Duration(milliseconds: 400));
    }
  }
}

Map<String, Object?> _unwrap(Map<String, Object?> answer) {
  if (answer['ok'] == true) return answer['result']! as Map<String, Object?>;
  final error = answer['error']! as Map<String, Object?>;
  throw ToolFailure('${error['code']}: ${error['message']}');
}
