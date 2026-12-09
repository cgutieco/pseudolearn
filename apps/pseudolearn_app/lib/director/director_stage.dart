import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';

const Color syncMarkerColor = Color(0xFFFF00FF);

final class DirectorStage extends StatelessWidget {
  final ValueListenable<Widget> app;
  final ValueListenable<bool> marker;

  const DirectorStage({super.key, required this.app, required this.marker});

  @override
  Widget build(BuildContext context) => Directionality(
    textDirection: TextDirection.ltr,
    child: Stack(
      fit: StackFit.expand,
      children: [
        ValueListenableBuilder<Widget>(valueListenable: app, builder: (context, child, _) => child),
        _SyncMarker(visible: marker),
      ],
    ),
  );
}

final class _SyncMarker extends StatelessWidget {
  final ValueListenable<bool> visible;

  const _SyncMarker({required this.visible});

  @override
  Widget build(BuildContext context) => ValueListenableBuilder<bool>(
    valueListenable: visible,
    builder: (context, shown, _) => shown ? const ColoredBox(color: syncMarkerColor) : const SizedBox.shrink(),
  );
}
