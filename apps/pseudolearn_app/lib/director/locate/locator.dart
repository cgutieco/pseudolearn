import 'package:flutter/widgets.dart';
import '../command/director_failure.dart';
import '../director_timing.dart';
import 'semantics_reader.dart';
import 'target.dart';

final class Location {
  final Offset point;
  final Rect box;

  const Location({required this.point, required this.box});
}

Location? locateNow(Target target) {
  final point = target.point;
  if (point != null) return Location(point: point, box: point & Size.zero);
  final boxes = target.key != null ? _boxesByKey(target.key!) : _boxesBySemantics(target);
  final index = target.index < 0 ? boxes.length + target.index : target.index;
  if (index < 0 || index >= boxes.length) return null;
  return Location(point: target.anchorIn(boxes[index]), box: boxes[index]);
}

Future<Location> locate(Target target, {required Duration timeout}) async {
  final clock = Stopwatch()..start();
  while (true) {
    final found = locateNow(target);
    if (found != null) return found;
    if (clock.elapsed >= timeout) {
      throw DirectorFailure('target_not_found', 'Nothing on screen matches ${target.describe()}');
    }
    await Future<void>.delayed(locatorPollInterval);
  }
}

Future<void> waitUntilGone(Target target, {required Duration timeout}) async {
  final clock = Stopwatch()..start();
  while (locateNow(target) != null) {
    if (clock.elapsed >= timeout) {
      throw DirectorFailure('target_still_visible', '${target.describe()} is still on screen');
    }
    await Future<void>.delayed(locatorPollInterval);
  }
}

List<Rect> _boxesBySemantics(Target target) => [
  for (final node in readScreenNodes())
    if (target.matches(node)) node.rect,
];

List<Rect> _boxesByKey(String key) {
  final boxes = <Rect>[];
  void visit(Element element) {
    final widgetKey = element.widget.key;
    if (widgetKey is ValueKey<String> && widgetKey.value == key) _addBox(element, boxes);
    element.debugVisitOnstageChildren(visit);
  }

  WidgetsBinding.instance.rootElement?.visitChildren(visit);
  return boxes;
}

void _addBox(Element element, List<Rect> boxes) {
  final render = element.renderObject;
  if (render is! RenderBox || !render.hasSize) return;
  final rect = MatrixUtils.transformRect(render.getTransformTo(null), Offset.zero & render.size);
  final visible = rect.intersect(Offset.zero & logicalScreenSize());
  if (!visible.isEmpty) boxes.add(visible);
}
