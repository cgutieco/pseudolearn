import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';
import 'package:path_provider/path_provider.dart';
import '../data/platform/platform_database_factory.dart';
import '../engine/rust/native_rust_transport.dart';
import 'command/director_request.dart';
import 'director_stage.dart';
import 'input/silent_text_input.dart';
import 'launch_settings.dart';
import 'operations/director_context.dart';
import 'screen/frame_monitor.dart';
import 'server/command_dispatcher.dart';
import 'server/director_server.dart';
import 'session/demo_seed.dart';
import 'session/demo_session.dart';

Future<void> bootDirector() async {
  WidgetsFlutterBinding.ensureInitialized();
  SemanticsBinding.instance.ensureSemantics();
  silenceSystemTextInput();
  EditableText.debugDeterministicCursor = true;
  await initializeNativeBridge();
  initializePlatformDatabaseFactory();
  final frames = FrameMonitor()..start();
  final context = DirectorContext(session: DemoSession(openNativeTransport()), frames: frames);
  runApp(DirectorStage(app: context.session.app, marker: context.marker));
  await context.session.reset(DemoSeed.fromJson(const DirectorRequest({})));
  await _serve(context, LaunchSettings.current(await getApplicationDocumentsDirectory()));
}

Future<void> _serve(DirectorContext context, LaunchSettings settings) async {
  if (settings.token.isEmpty) {
    FlutterError.reportError(FlutterErrorDetails(
      exception: StateError('PSEUDOLEARN_DIRECTOR_TOKEN is missing; the director server stays closed'),
    ));
    return;
  }
  await DirectorServer(dispatcher: CommandDispatcher(context), token: settings.token).start(settings.port);
  debugPrint('director listening on ${settings.port}');
}
