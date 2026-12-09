import 'dart:ui';
import '../command/director_failure.dart';
import '../command/director_request.dart';
import 'screen_node.dart';

final class Target {
  final String? identifier;
  final String? key;
  final String? label;
  final String? contains;
  final String? trait;
  final Offset? point;
  final Offset fraction;
  final int index;

  const Target({
    this.identifier,
    this.key,
    this.label,
    this.contains,
    this.trait,
    this.point,
    this.fraction = const Offset(0.5, 0.5),
    this.index = 0,
  });

  factory Target.fromJson(Object? json) {
    final request = nestedRequest(json);
    if (request == null) {
      throw const DirectorFailure('invalid_target', 'A target must be an object such as {"id": "document.run"}');
    }
    final target = Target(
      identifier: request.optionalText('id'),
      key: request.optionalText('key'),
      label: request.optionalText('label'),
      contains: request.optionalText('contains'),
      trait: request.optionalText('trait'),
      point: _pair(request.values['point']),
      fraction: _pair(request.values['at']) ?? const Offset(0.5, 0.5),
      index: request.number('index', 0).round(),
    );
    if (target.isEmpty) {
      throw const DirectorFailure('invalid_target', 'A target needs id, key, label, contains, trait or point');
    }
    return target;
  }

  bool get isEmpty =>
      [identifier, key, label, contains, trait].every((value) => value == null) && point == null;

  bool matches(ScreenNode node) =>
      (identifier == null || node.identifier == identifier) &&
      (label == null || node.texts.any((text) => text.trim() == label)) &&
      (contains == null || node.texts.any((text) => text.toLowerCase().contains(contains!.toLowerCase()))) &&
      (trait == null || node.traits.contains(trait));

  Offset anchorIn(Rect rect) =>
      Offset(rect.left + rect.width * fraction.dx, rect.top + rect.height * fraction.dy);

  String describe() => [
    if (identifier != null) 'id=$identifier',
    if (key != null) 'key=$key',
    if (label != null) 'label=$label',
    if (contains != null) 'contains=$contains',
    if (trait != null) 'trait=$trait',
    if (point != null) 'point=${point!.dx},${point!.dy}',
  ].join(' ');

  static Offset? _pair(Object? value) {
    if (value is! List || value.length != 2 || value.any((entry) => entry is! num)) return null;
    return Offset((value[0] as num).toDouble(), (value[1] as num).toDouble());
  }
}
