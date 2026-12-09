final class DirectorFailure implements Exception {
  final String code;
  final String message;

  const DirectorFailure(this.code, this.message);

  Map<String, Object?> toJson() => {'code': code, 'message': message};

  @override
  String toString() => '$code: $message';
}
