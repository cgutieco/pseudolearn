import 'dart:convert';
import 'dart:io';
import 'command_dispatcher.dart';

const String directorTokenHeader = 'x-director-token';

final class DirectorServer {
  final CommandDispatcher dispatcher;
  final String token;

  const DirectorServer({required this.dispatcher, required this.token});

  Future<HttpServer> start(int port) async {
    final server = await HttpServer.bind(InternetAddress.loopbackIPv4, port);
    server.listen(_handle);
    return server;
  }

  Future<void> _handle(HttpRequest request) async {
    final response = request.response..headers.contentType = ContentType.json;
    if (request.headers.value(directorTokenHeader) != token) {
      response.statusCode = HttpStatus.unauthorized;
      return response.close();
    }
    if (request.method != 'POST' || request.uri.path != '/command') {
      response.statusCode = HttpStatus.notFound;
      return response.close();
    }
    final command = await _decode(request);
    if (command == null) {
      response.statusCode = HttpStatus.badRequest;
      return response.close();
    }
    response.write(jsonEncode(await dispatcher.dispatch(command)));
    return response.close();
  }

  Future<Map<String, Object?>?> _decode(HttpRequest request) async {
    try {
      final body = jsonDecode(await utf8.decodeStream(request));
      return body is Map<String, Object?> ? body : null;
    } on FormatException {
      return null;
    }
  }
}
