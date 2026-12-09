import 'dart:ui';

int epochMillis() => DateTime.now().millisecondsSinceEpoch;

enum PointerPhase { hover, down, move, up }

final class PointerSample {
  final int time;
  final Offset position;
  final PointerPhase phase;
  final int finger;

  const PointerSample({required this.time, required this.position, required this.phase, this.finger = 0});

  Map<String, Object?> toJson() => {
    't': time,
    'x': (position.dx * 10).round() / 10,
    'y': (position.dy * 10).round() / 10,
    'phase': phase.name,
    if (finger != 0) 'finger': finger,
  };
}

final class PointerTrace {
  final String gesture;
  final List<PointerSample> samples = [];

  PointerTrace(this.gesture);

  Map<String, Object?> toJson() => {
    'gesture': gesture,
    'samples': [for (final sample in samples) sample.toJson()],
  };
}
