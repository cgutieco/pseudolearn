import 'package:flutter/gestures.dart';
import 'pointer_trace.dart';

const int _firstSyntheticDevice = 7100;

final class PointerDevice {
  final int finger;
  final int viewId;
  PointerDeviceKind kind;
  Offset position;
  int _pointer = 0;
  bool _added = false;
  final Stopwatch _clock = Stopwatch()..start();

  PointerDevice({required this.viewId, required this.kind, this.finger = 0, this.position = Offset.zero});

  void down(Offset at, PointerTrace trace) {
    _ensureAdded(at);
    _pointer = _nextPointer();
    _send(PointerDownEvent(
      viewId: viewId, pointer: _pointer, device: _device, kind: kind,
      position: at, timeStamp: _clock.elapsed, buttons: kPrimaryButton,
    ));
    _record(trace, at, PointerPhase.down);
  }

  void move(Offset at, PointerTrace trace) {
    _send(PointerMoveEvent(
      viewId: viewId, pointer: _pointer, device: _device, kind: kind,
      position: at, delta: at - position, timeStamp: _clock.elapsed, buttons: kPrimaryButton,
    ));
    _record(trace, at, PointerPhase.move);
  }

  void up(PointerTrace trace) {
    _send(PointerUpEvent(
      viewId: viewId, pointer: _pointer, device: _device, kind: kind,
      position: position, timeStamp: _clock.elapsed,
    ));
    _record(trace, position, PointerPhase.up);
    if (kind == PointerDeviceKind.touch) _remove();
  }

  void hover(Offset at, PointerTrace trace) {
    if (kind == PointerDeviceKind.mouse) {
      _ensureAdded(at);
      _send(PointerHoverEvent(
        viewId: viewId, device: _device, kind: kind,
        position: at, delta: at - position, timeStamp: _clock.elapsed,
      ));
    }
    _record(trace, at, PointerPhase.hover);
  }

  void wheel(Offset delta) {
    _ensureAdded(position);
    _send(PointerScrollEvent(
      viewId: viewId, device: _device, kind: kind,
      position: position, scrollDelta: delta, timeStamp: _clock.elapsed,
    ));
  }

  int get _device => _firstSyntheticDevice + finger;

  static int _lastPointer = 900000;

  static int _nextPointer() => ++_lastPointer;

  void _ensureAdded(Offset at) {
    if (_added) return;
    _send(PointerAddedEvent(viewId: viewId, device: _device, kind: kind, position: at, timeStamp: _clock.elapsed));
    _added = true;
  }

  void _remove() {
    _send(PointerRemovedEvent(viewId: viewId, device: _device, kind: kind, position: position, timeStamp: _clock.elapsed));
    _added = false;
  }

  void _send(PointerEvent event) => GestureBinding.instance.handlePointerEvent(event);

  void _record(PointerTrace trace, Offset at, PointerPhase phase) {
    position = at;
    trace.samples.add(PointerSample(time: epochMillis(), position: at, phase: phase, finger: finger));
  }
}
