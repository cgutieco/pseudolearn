import 'dart:math';
import 'dart:ui';
import '../director_timing.dart';

double easeInOut(double progress) =>
    progress < 0.5 ? 4 * progress * progress * progress : 1 - pow(-2 * progress + 2, 3) / 2;

int stepsFor(Duration duration) => max(1, duration.inMicroseconds ~/ pointerFrame.inMicroseconds);

List<Offset> curvedPath(Offset from, Offset to, {required int steps, double bend = 0}) {
  final delta = to - from;
  final control = from + delta * 0.5 + Offset(-delta.dy, delta.dx) * bend;
  return [
    for (var step = 1; step <= steps; step++) _bezier((from, control, to), easeInOut(step / steps)),
  ];
}

Duration approachDuration(Offset from, Offset to) =>
    Duration(milliseconds: ((to - from).distance * 0.55 + 140).clamp(200, 650).round());

Offset _bezier((Offset, Offset, Offset) curve, double t) {
  final (from, control, to) = curve;
  return from * ((1 - t) * (1 - t)) + control * (2 * (1 - t) * t) + to * (t * t);
}
