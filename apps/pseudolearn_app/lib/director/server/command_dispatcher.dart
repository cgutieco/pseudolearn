import '../command/director_failure.dart';
import '../command/director_request.dart';
import '../operations/app_operations.dart';
import '../operations/director_context.dart';
import '../operations/input_operations.dart';
import '../operations/operation.dart';
import '../operations/pointer_operations.dart';
import '../operations/screen_operations.dart';

final class CommandDispatcher {
  final DirectorContext context;
  final Map<String, Operation> operations = {
    ...appOperations,
    ...inputOperations,
    ...pointerOperations,
    ...screenOperations,
  };
  Future<void> _previous = Future<void>.value();

  CommandDispatcher(this.context);

  Future<Map<String, Object?>> dispatch(Map<String, Object?> command) {
    final result = _previous.then((_) => _run(DirectorRequest(command)));
    _previous = result.then((_) {});
    return result;
  }

  Future<Map<String, Object?>> _run(DirectorRequest request) async {
    try {
      final name = request.text('op');
      final operation = operations[name] ??
          (throw DirectorFailure('unknown_operation', 'Unknown operation "$name"; use one of ${operations.keys.join(', ')}'));
      return {'ok': true, 'result': await operation(context, request)};
    } on DirectorFailure catch (failure) {
      return {'ok': false, 'error': failure.toJson()};
    } on Object catch (error) {
      return {'ok': false, 'error': DirectorFailure('operation_crashed', '$error').toJson()};
    }
  }
}
