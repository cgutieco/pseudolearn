import 'package:flutter/widgets.dart';
import '../command/director_request.dart';
import '../input/pointer_trace.dart';
import '../locate/locator.dart';
import '../locate/screen_node.dart';
import '../locate/semantics_reader.dart';
import '../locate/target.dart';
import '../screen/screen_capture.dart';
import 'director_context.dart';
import 'operation.dart';

final Map<String, Operation> screenOperations = {
  'tree': (context, request) async => {'nodes': [for (final node in readScreenNodes()) node.toJson()]},
  'screenshot': (context, request) => captureScreen(maxWidth: request.number('maxWidth', 1400)),
  'waitFor': _waitFor,
  'locate': _locate,
  'settle': (context, request) async {
    await context.frames.settle(
      quiet: request.millis('quiet', 300),
      limit: request.millis('limit', 4000),
    );
    return {'settled': epochMillis()};
  },
  'marker': _marker,
};

Future<Map<String, Object?>> _waitFor(DirectorContext context, DirectorRequest request) async {
  final requested = epochMillis();
  final target = Target.fromJson(request.values['target']);
  final timeout = request.millis('timeout', 30000);
  if (request.flag('gone')) {
    await waitUntilGone(target, timeout: timeout);
  } else {
    await locate(target, timeout: timeout);
  }
  return {'requested': requested, 'found': epochMillis()};
}

Future<Map<String, Object?>> _locate(DirectorContext context, DirectorRequest request) async {
  final location = await locate(
    Target.fromJson(request.values['target']),
    timeout: request.millis('timeout', 10000),
  );
  return {'point': [location.point.dx, location.point.dy], 'box': rectToJson(location.box)};
}

Future<Map<String, Object?>> _marker(DirectorContext context, DirectorRequest request) async {
  context.marker.value = true;
  await WidgetsBinding.instance.endOfFrame;
  final shown = epochMillis();
  await Future<void>.delayed(request.millis('duration', 400));
  context.marker.value = false;
  await WidgetsBinding.instance.endOfFrame;
  return {'shown': shown, 'hidden': epochMillis()};
}
