import 'package:flutter/scheduler.dart';
import '../director_timing.dart';

final class FrameMonitor {
  final Stopwatch _sinceLastFrame = Stopwatch()..start();

  void start() => SchedulerBinding.instance.addPersistentFrameCallback((_) => _sinceLastFrame.reset());

  Future<void> settle({
    Duration quiet = settleQuietPeriod,
    Duration limit = settleLimit,
  }) async {
    final clock = Stopwatch()..start();
    _sinceLastFrame.reset();
    while (_sinceLastFrame.elapsed < quiet && clock.elapsed < limit) {
      await Future<void>.delayed(settlePollInterval);
    }
  }
}
