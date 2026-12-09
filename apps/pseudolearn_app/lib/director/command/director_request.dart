import 'director_failure.dart';

final class DirectorRequest {
  final Map<String, Object?> values;

  const DirectorRequest(this.values);

  String text(String name) =>
      optionalText(name) ?? (throw DirectorFailure('missing_parameter', 'Parameter "$name" is required'));

  String? optionalText(String name) => _typed<String>(name);

  double number(String name, double fallback) => _typed<num>(name)?.toDouble() ?? fallback;

  Duration millis(String name, int fallback) =>
      Duration(milliseconds: number(name, fallback.toDouble()).round());

  bool flag(String name, {bool fallback = false}) => _typed<bool>(name) ?? fallback;

  T? _typed<T>(String name) {
    final value = values[name];
    if (value == null || value is T) return value as T?;
    throw DirectorFailure('invalid_parameter', 'Parameter "$name" has the wrong type');
  }
}

DirectorRequest? nestedRequest(Object? value) => value is Map<String, Object?> ? DirectorRequest(value) : null;
