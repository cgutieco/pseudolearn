import 'dart:ui';

final class ScreenNode {
  final String identifier;
  final String label;
  final String value;
  final String tooltip;
  final String hint;
  final Rect rect;
  final Set<String> traits;

  const ScreenNode({
    required this.rect,
    this.identifier = '',
    this.label = '',
    this.value = '',
    this.tooltip = '',
    this.hint = '',
    this.traits = const {},
  });

  bool get isInformative =>
      identifier.isNotEmpty ||
      label.isNotEmpty ||
      value.isNotEmpty ||
      tooltip.isNotEmpty ||
      hint.isNotEmpty ||
      traits.isNotEmpty;

  Iterable<String> get texts => [label, value, tooltip, hint].where((text) => text.isNotEmpty);

  Map<String, Object?> toJson() => {
    if (identifier.isNotEmpty) 'id': identifier,
    if (label.isNotEmpty) 'label': label,
    if (value.isNotEmpty) 'value': value,
    if (tooltip.isNotEmpty) 'tooltip': tooltip,
    if (hint.isNotEmpty) 'hint': hint,
    if (traits.isNotEmpty) 'traits': traits.toList(),
    'rect': rectToJson(rect),
  };
}

List<double> rectToJson(Rect rect) => [
  _rounded(rect.left),
  _rounded(rect.top),
  _rounded(rect.width),
  _rounded(rect.height),
];

double _rounded(double value) => (value * 10).roundToDouble() / 10;
