import 'package:flutter/gestures.dart';
import '../command/director_failure.dart';
import '../command/director_request.dart';
import '../director_timing.dart';
import '../input/gestures.dart';
import '../input/pointer_trace.dart';
import '../locate/locator.dart';
import '../locate/screen_node.dart';
import '../locate/target.dart';
import 'director_context.dart';
import 'operation.dart';

const Map<String, Offset> _directions = {
  'up': Offset(0, -1),
  'down': Offset(0, 1),
  'left': Offset(-1, 0),
  'right': Offset(1, 0),
};

final Map<String, Operation> pointerOperations = {
  'tap': (context, request) => _gesture(context, request, (location) =>
      press(context.pointer, location.point, hold: tapHold, gesture: 'tap')),
  'longPress': (context, request) => _gesture(context, request, (location) =>
      press(context.pointer, location.point, hold: request.millis('duration', 700), gesture: 'longPress')),
  'hover': (context, request) => _gesture(context, request, (location) async {
    final trace = PointerTrace('hover');
    await glide(context.pointer, location.point, trace);
    context.pointer.hover(location.point, trace);
    return GestureOutcome(trace, epochMillis());
  }),
  'swipe': _swipe,
  'drag': _drag,
  'scroll': _scroll,
  'pinch': _pinch,
};

Future<Map<String, Object?>> _swipe(DirectorContext context, DirectorRequest request) {
  final direction = _directions[request.text('direction')];
  if (direction == null) {
    throw const DirectorFailure('invalid_parameter', 'Direction must be up, down, left or right');
  }
  final travel = direction * request.number('distance', 240);
  return _gesture(context, request, (location) => dragAlong(
    context.pointer,
    (location.point - travel / 2, location.point + travel / 2),
    duration: request.millis('duration', 350),
    gesture: 'swipe',
  ));
}

Future<Map<String, Object?>> _drag(DirectorContext context, DirectorRequest request) async {
  final destination = await locate(
    Target.fromJson(request.values['to']),
    timeout: request.millis('timeout', 10000),
  );
  return _gesture(context, request, (location) => dragAlong(
    context.pointer,
    (location.point, destination.point),
    duration: request.millis('duration', 700),
    hold: request.millis('hold', 120),
    gesture: 'drag',
  ));
}

Future<Map<String, Object?>> _scroll(DirectorContext context, DirectorRequest request) {
  final delta = Offset(request.number('dx', 0), request.number('dy', 0));
  final duration = request.millis('duration', 600);
  return _gesture(context, request, (location) => context.pointer.kind == PointerDeviceKind.mouse
      ? wheelScroll(context.pointer, location.point, delta: delta, duration: duration)
      : dragAlong(
          context.pointer,
          (location.point + delta / 2, location.point - delta / 2),
          duration: duration,
          gesture: 'swipe',
        ));
}

Future<Map<String, Object?>> _pinch(DirectorContext context, DirectorRequest request) {
  final scale = request.number('scale', 1.5);
  final spread = request.number('spread', 120);
  return _gesture(context, request, (location) => pinchAround(
    (context.pointer, context.secondFinger),
    location.point,
    spread: (spread, spread * scale),
    duration: request.millis('duration', 700),
  ));
}

Future<Map<String, Object?>> _gesture(
  DirectorContext context,
  DirectorRequest request,
  Future<GestureOutcome> Function(Location location) perform,
) async {
  final requested = epochMillis();
  final location = await locate(
    Target.fromJson(request.values['target']),
    timeout: request.millis('timeout', 10000),
  );
  final began = epochMillis();
  final outcome = await perform(location);
  if (request.flag('settle', fallback: true)) await context.frames.settle();
  return {
    'requested': requested,
    'began': began,
    'fired': outcome.fired,
    'settled': epochMillis(),
    'point': [location.point.dx, location.point.dy],
    'box': rectToJson(location.box),
    'trace': outcome.trace.toJson(),
  };
}
