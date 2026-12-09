final class ToolFailure implements Exception {
  final String message;

  const ToolFailure(this.message);

  @override
  String toString() => message;
}
