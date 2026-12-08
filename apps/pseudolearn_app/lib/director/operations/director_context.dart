import 'package:flutter/foundation.dart';
import 'package:flutter/gestures.dart';
import '../input/pointer_device.dart';
import '../locate/semantics_reader.dart';
import '../screen/frame_monitor.dart';
import '../session/demo_session.dart';

final class DirectorContext {
  final DemoSession session;
  final FrameMonitor frames;
  final ValueNotifier<bool> marker = ValueNotifier(false);
  late final PointerDevice pointer = _device(0);
  late final PointerDevice secondFinger = _device(1);

  DirectorContext({required this.session, required this.frames});

  void usePointer(PointerDeviceKind kind) {
    pointer.kind = kind;
    secondFinger.kind = PointerDeviceKind.touch;
  }

  PointerDevice _device(int finger) => PointerDevice(
    viewId: primaryRenderView().flutterView.viewId,
    kind: PointerDeviceKind.touch,
    finger: finger,
    position: logicalScreenSize().center(Offset.zero),
  );
}
