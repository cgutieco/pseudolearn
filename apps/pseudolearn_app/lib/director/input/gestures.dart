import 'dart:ui';
import '../director_timing.dart';
import 'motion_path.dart';
import 'pointer_device.dart';
import 'pointer_trace.dart';

final class GestureOutcome {
  final PointerTrace trace;
  final int fired;

  const GestureOutcome(this.trace, this.fired);
}

Future<void> glide(PointerDevice pointer, Offset to, PointerTrace trace) async {
  if (pointer.kind != PointerDeviceKind.mouse) return;
  final from = pointer.position;
  final steps = stepsFor(approachDuration(from, to));
  for (final point in curvedPath(from, to, steps: steps, bend: 0.08)) {
    pointer.hover(point, trace);
    await Future<void>.delayed(pointerFrame);
  }
}

Future<GestureOutcome> press(
  PointerDevice pointer,
  Offset at, {
  required Duration hold,
  required String gesture,
}) async {
  final trace = PointerTrace(gesture);
  await glide(pointer, at, trace);
  pointer.down(at, trace);
  await Future<void>.delayed(hold);
  final fired = epochMillis();
  pointer.up(trace);
  return GestureOutcome(trace, fired);
}

Future<GestureOutcome> dragAlong(
  PointerDevice pointer,
  (Offset, Offset) path, {
  required Duration duration,
  required String gesture,
  Duration hold = Duration.zero,
}) async {
  final trace = PointerTrace(gesture);
  final (from, to) = path;
  await glide(pointer, from, trace);
  pointer.down(from, trace);
  await Future<void>.delayed(hold);
  final fired = epochMillis();
  for (final point in curvedPath(from, to, steps: stepsFor(duration))) {
    await Future<void>.delayed(pointerFrame);
    pointer.move(point, trace);
  }
  await Future<void>.delayed(pointerFrame * 2);
  pointer.up(trace);
  return GestureOutcome(trace, fired);
}

Future<GestureOutcome> wheelScroll(
  PointerDevice pointer,
  Offset at, {
  required Offset delta,
  required Duration duration,
}) async {
  final trace = PointerTrace('scroll');
  await glide(pointer, at, trace);
  pointer.hover(at, trace);
  final fired = epochMillis();
  final steps = stepsFor(duration);
  var travelled = Offset.zero;
  for (var step = 1; step <= steps; step++) {
    final next = delta * easeInOut(step / steps);
    pointer.wheel(next - travelled);
    travelled = next;
    await Future<void>.delayed(pointerFrame);
  }
  pointer.hover(at, trace);
  return GestureOutcome(trace, fired);
}

Future<GestureOutcome> pinchAround(
  (PointerDevice, PointerDevice) fingers,
  Offset center, {
  required (double, double) spread,
  required Duration duration,
}) async {
  final (left, right) = fingers;
  final trace = PointerTrace('pinch');
  final (start, end) = spread;
  Offset side(double distance, int direction) => center + Offset(direction * distance / 2, 0);
  left.down(side(start, -1), trace);
  right.down(side(start, 1), trace);
  final fired = epochMillis();
  final steps = stepsFor(duration);
  for (var step = 1; step <= steps; step++) {
    await Future<void>.delayed(pointerFrame);
    final distance = start + (end - start) * easeInOut(step / steps);
    left.move(side(distance, -1), trace);
    right.move(side(distance, 1), trace);
  }
  left.up(trace);
  right.up(trace);
  return GestureOutcome(trace, fired);
}
