import 'dart:io';
import 'director_failure.dart';

Future<String> runTool(
  String executable,
  List<String> arguments, {
  String? workingDirectory,
  Map<String, String>? environment,
}) async {
  final result = await Process.run(
    executable,
    arguments,
    workingDirectory: workingDirectory,
    environment: environment,
  );
  if (result.exitCode != 0) {
    final output = '${result.stderr}\n${result.stdout}'.trim().split('\n');
    final tail = output.skip(output.length > 25 ? output.length - 25 : 0).join('\n');
    throw ToolFailure('$executable ${arguments.join(' ')} failed (${result.exitCode}):\n$tail');
  }
  return '${result.stdout}'.trim();
}
