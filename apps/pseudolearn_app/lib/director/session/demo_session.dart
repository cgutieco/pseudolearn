import 'dart:io';
import 'package:flutter/services.dart' show rootBundle;
import 'package:flutter/widgets.dart';
import 'package:go_router/go_router.dart';
import 'package:path/path.dart' as p;
import 'package:path_provider/path_provider.dart';
import 'package:sqflite/sqflite.dart';
import '../../composition/app_dependencies.dart';
import '../../composition/cubit_scope.dart';
import '../../composition/local_composition.dart';
import '../../composition/local_database.dart';
import '../../data/index/metadata_index.dart';
import '../../data/progress/sqlite_local_progress_store.dart';
import '../../domain/model/documents/document.dart';
import '../../engine/rust/rust_transport.dart';
import '../../presentation/routing/app_router.dart';
import '../adapters/demo_adapters.dart';
import 'demo_seed.dart';

const String _workspaceName = 'director-demo';

final class DemoSession {
  final RustTransport transport;
  final ValueNotifier<Widget> app = ValueNotifier(const SizedBox.shrink());
  GoRouter? _router;
  Database? _database;
  int _generation = 0;

  DemoSession(this.transport);

  GoRouter get router => _router!;

  Future<void> reset(DemoSeed seed) async {
    await _close();
    final directory = await _emptyWorkspace();
    final database = _database = await openLocalDatabase(directory);
    final dependencies = buildLocalDependencies(
      documentsDirectory: directory,
      index: MetadataIndex(database),
      progressStore: SqliteLocalProgressStore(database),
      transport: transport,
      adapters: demoAdapters(start: seed.now, seed: 1),
    );
    await _populate(dependencies, seed);
    final router = _router = buildAppRouter(initialLocation: seed.location);
    app.value = CubitScope(key: ValueKey('demo-${_generation++}'), dependencies: dependencies, router: router);
    await WidgetsBinding.instance.endOfFrame;
  }

  Future<void> _close() async {
    app.value = const SizedBox.shrink();
    WidgetsBinding.instance.scheduleFrame();
    await WidgetsBinding.instance.endOfFrame;
    await _database?.close();
    _database = null;
  }

  Future<Directory> _emptyWorkspace() async {
    final root = await getApplicationDocumentsDirectory();
    final workspace = Directory(p.join(root.path, _workspaceName));
    if (workspace.existsSync()) workspace.deleteSync(recursive: true);
    return workspace..createSync(recursive: true);
  }

  Future<void> _populate(AppDependencies dependencies, DemoSeed seed) async {
    await dependencies.preferences.write(seed.preferences);
    for (final (position, document) in seed.documents.indexed) {
      final stamp = seed.now.subtract(Duration(days: position + 1));
      await dependencies.documentRepository.saveDocument(Document(
        id: document.id,
        title: document.title,
        content: document.content ?? await rootBundle.loadString(document.asset!),
        profileId: document.profile,
        revision: 1,
        createdAt: stamp,
        updatedAt: stamp,
      ));
    }
  }
}
