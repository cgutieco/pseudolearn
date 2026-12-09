import '../command/director_failure.dart';
import '../command/director_request.dart';
import '../director_timing.dart';
import '../input/gestures.dart';
import '../input/key_presser.dart';
import '../input/pointer_trace.dart';
import '../input/text_typist.dart';
import '../locate/locator.dart';
import '../locate/target.dart';
import 'director_context.dart';
import 'operation.dart';

final Map<String, Operation> inputOperations = {
  'type': (context, request) => _write(context, request, () => typeText(
    request.text('text'),
    seed: request.number('seed', 7).round(),
    pace: request.number('pace', 70).round(),
  )),
  'setText': (context, request) => _write(context, request, () async => replaceAllText(request.text('text'))),
  'key': _key,
};

Future<Map<String, Object?>> _write(
  DirectorContext context,
  DirectorRequest request,
  Future<void> Function() write,
) async {
  final requested = epochMillis();
  await _focus(context, request);
  final began = epochMillis();
  await write();
  final fired = epochMillis();
  if (request.flag('settle', fallback: true)) await context.frames.settle();
  return {'requested': requested, 'began': began, 'fired': began, 'typed': fired, 'settled': epochMillis()};
}

Future<void> _focus(DirectorContext context, DirectorRequest request) async {
  final target = request.values['target'];
  if (target == null) return;
  final location = await locate(Target.fromJson(target), timeout: request.millis('timeout', 10000));
  await press(context.pointer, location.point, hold: tapHold, gesture: 'tap');
  await context.frames.settle();
}

Future<Map<String, Object?>> _key(DirectorContext context, DirectorRequest request) async {
  final modifiers = request.values['modifiers'] ?? const <Object?>[];
  if (modifiers is! List || modifiers.any((entry) => entry is! String)) {
    throw const DirectorFailure('invalid_parameter', 'Modifiers must be a list of names');
  }
  final began = epochMillis();
  for (var count = 0; count < request.number('repeat', 1); count++) {
    pressKey(request.text('key'), modifiers: modifiers.cast<String>());
    await Future<void>.delayed(request.millis('pace', 90));
  }
  if (request.flag('settle', fallback: true)) await context.frames.settle();
  return {'requested': began, 'began': began, 'fired': began, 'settled': epochMillis()};
}
