import 'dart:io';
import 'package:flutter/widgets.dart';
import 'package:path_provider/path_provider.dart';
import 'composition/cubit_scope.dart';
import 'composition/local_adapters.dart';
import 'composition/local_composition.dart';
import 'composition/local_database.dart';
import 'data/index/metadata_index.dart';
import 'data/platform/platform_database_factory.dart';
import 'data/progress/sqlite_local_progress_store.dart';
import 'engine/rust/native_rust_transport.dart';
import 'engine/rust/rust_transport.dart';

Future<Directory> resolveDocumentsDirectory() async {
  return getApplicationDocumentsDirectory();
}

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  RustTransport? openedTransport;
  try {
    await initializeNativeBridge();
    initializePlatformDatabaseFactory();
    final directory = await resolveDocumentsDirectory();
    final database = await openLocalDatabase(directory);
    final index = MetadataIndex(database);
    final progressStore = SqliteLocalProgressStore(database);
    final transport = openNativeTransport();
    openedTransport = transport;
    AppLifecycleListener(onDetach: () => closeAppTransport(transport));
    runApp(
      CubitScope(
        dependencies: buildLocalDependencies(
          documentsDirectory: directory,
          index: index,
          progressStore: progressStore,
          transport: transport,
          adapters: platformAdapters(),
        ),
      ),
    );
  } on Object catch (error, stack) {
    closeAppTransport(openedTransport);
    FlutterError.reportError(
      FlutterErrorDetails(exception: error, stack: stack),
    );
  }
}

void closeAppTransport(RustTransport? transport) {
  try {
    transport?.close();
  } on Object catch (error, stack) {
    FlutterError.reportError(
      FlutterErrorDetails(exception: error, stack: stack),
    );
  }
}
