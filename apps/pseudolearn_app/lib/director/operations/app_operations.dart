import 'package:flutter/gestures.dart';
import '../command/director_failure.dart';
import '../command/director_request.dart';
import '../input/pointer_trace.dart';
import '../input/silent_text_input.dart';
import '../locate/semantics_reader.dart';
import '../session/demo_seed.dart';
import 'director_context.dart';
import 'operation.dart';

const Map<String, PointerDeviceKind> _pointerKinds = {
  'touch': PointerDeviceKind.touch,
  'mouse': PointerDeviceKind.mouse,
};

final Map<String, Operation> appOperations = {
  'info': (context, request) async => _info(context),
  'navigate': _navigate,
  'back': _back,
  'reset': (context, request) async {
    silenceSystemTextInput();
    await context.session.reset(DemoSeed.fromJson(request));
    await context.frames.settle();
    return _info(context);
  },
  'configure': (context, request) async {
    final kind = _pointerKinds[request.text('pointer')];
    if (kind == null) throw const DirectorFailure('invalid_parameter', 'Pointer must be touch or mouse');
    context.usePointer(kind);
    return _info(context);
  },
};

Map<String, Object?> _info(DirectorContext context) {
  final size = logicalScreenSize();
  return {
    'location': context.session.router.routerDelegate.currentConfiguration.uri.toString(),
    'width': size.width,
    'height': size.height,
    'pixelRatio': primaryRenderView().flutterView.devicePixelRatio,
    'pointer': context.pointer.kind.name,
    'time': epochMillis(),
  };
}

Future<Map<String, Object?>> _navigate(DirectorContext context, DirectorRequest request) async {
  final location = request.text('location');
  final began = epochMillis();
  if (request.flag('push')) {
    context.session.router.push<void>(location).ignore();
  } else {
    context.session.router.go(location);
  }
  await context.frames.settle();
  return {'requested': began, 'began': began, 'fired': began, 'settled': epochMillis()};
}

Future<Map<String, Object?>> _back(DirectorContext context, DirectorRequest request) async {
  if (!context.session.router.canPop()) {
    throw const DirectorFailure('nothing_to_pop', 'There is no previous screen');
  }
  final began = epochMillis();
  context.session.router.pop();
  await context.frames.settle();
  return {'requested': began, 'began': began, 'fired': began, 'settled': epochMillis()};
}
