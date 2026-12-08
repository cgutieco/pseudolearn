import '../command/director_request.dart';
import 'director_context.dart';

typedef Operation = Future<Map<String, Object?>> Function(DirectorContext context, DirectorRequest request);
