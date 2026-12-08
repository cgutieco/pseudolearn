import '../host/local_execution_environment.dart';
import 'dart:io';
import 'package:flutter/services.dart' show rootBundle;
import '../application/review/review_prompting_progress_store.dart';
import '../application/route/progress_updates.dart';
import '../application/route/publishing_progress_store.dart';
import '../data/index/metadata_index.dart';
import '../data/demo/bundled_demo_program_source.dart';
import '../data/route/bundled_route_repository.dart';
import '../data/reference/bundled_reference_repository.dart';
import '../data/platform/platform_app_version_source.dart';
import '../data/preferences/file_preferences_store.dart';
import '../data/progress/sqlite_progress_history.dart';
import '../domain/ports/local_progress_store.dart';
import '../domain/ports/preferences_store.dart';
import '../domain/ports/progress_history.dart';
import '../domain/ports/store_review_prompt.dart';
import 'agent_composition.dart';
import 'agent_services.dart';
import 'app_dependencies.dart';
import '../engine/rust/rust_transport.dart';
import 'engine_services.dart';
import 'local_adapters.dart';
import 'rust_engine_services.dart';
import 'sync_composition.dart';

final class _LocalStores {
  final PreferencesStore preferences;
  final LocalProgressStore progress;
  final ProgressUpdates progressUpdates;
  final ProgressHistory history;

  const _LocalStores({
    required this.preferences,
    required this.progress,
    required this.progressUpdates,
    required this.history,
  });
}

final class _DependencyAssembly {
  final LocalAdapters adapters;
  final _LocalStores stores;
  final SyncServices sync;
  final EngineServices engine;
  final AgentServices agent;

  const _DependencyAssembly({
    required this.adapters,
    required this.stores,
    required this.sync,
    required this.engine,
    required this.agent,
  });
}

AppDependencies buildLocalDependencies({
  required Directory documentsDirectory,
  required MetadataIndex index,
  required LocalProgressStore progressStore,
  required RustTransport transport,
  required LocalAdapters adapters,
}) => _assembleDependencies(
  _DependencyAssembly(
    adapters: adapters,
    stores: _localStores(documentsDirectory, progressStore, index, reviewPrompt: adapters.reviewPrompt),
    sync: buildSyncServices(
      index: index,
      documentsDirectory: documentsDirectory,
      client: adapters.supabaseClient,
      authGateway: adapters.account.authGateway,
      identifiers: adapters.identifiers,
      clock: adapters.clock,
    ),
    engine: buildRustEngineServices(
      transport,
      environment: LocalExecutionEnvironment(documentsDirectory.path),
    ),
    agent: buildAgentServices(
      client: adapters.supabaseClient,
      documentsDirectory: documentsDirectory,
      database: index.database,
      identifiers: adapters.identifiers,
    ),
  ),
);

_LocalStores _localStores(
  Directory documentsDirectory,
  LocalProgressStore progressStore,
  MetadataIndex index, {
  required StoreReviewPrompt reviewPrompt,
}) {
  final updates = ProgressUpdates();
  return _LocalStores(
    preferences: FilePreferencesStore(directory: documentsDirectory),
    progress: PublishingProgressStore(
      inner: ReviewPromptingProgressStore(
        inner: progressStore,
        prompt: reviewPrompt,
      ),
      updates: updates,
    ),
    progressUpdates: updates,
    history: SqliteProgressHistory(index.database),
  );
}

AppDependencies _assembleDependencies(_DependencyAssembly assembly) {
  return AppDependencies(
    clock: assembly.adapters.clock,
    identifiers: assembly.adapters.identifiers,
    preferences: assembly.stores.preferences,
    documentRepository: assembly.sync.repository,
    authGateway: assembly.adapters.account.authGateway,
    incomingLinkSource: assembly.adapters.account.incomingLinks,
    accountDeletionGateway: assembly.adapters.account.deletionGateway,
    localAccountDataPurger: assembly.sync.accountDataPurger,
    remoteProgressStore: assembly.sync.remoteProgressStore,
    syncQueue: assembly.sync.queue,
    connectivityMonitor: assembly.sync.connectivity,
    syncCoordinator: assembly.sync.coordinator,
    programAnalyzer: assembly.engine.analyzer,
    createProgramExecution: assembly.engine.createProgramExecution,
    createObservableExecutionSession: assembly.engine.createObservableExecutionSession,
    flowchartBuilder: assembly.engine.flowchartBuilder,
    structogramBuilder: assembly.engine.structogramBuilder,
    classDiagramBuilder: assembly.engine.classDiagramBuilder,
    completionSource: assembly.engine.completionSource,
    contextualCompletionSource: assembly.engine.contextualCompletionSource,
    sourceEditor: assembly.engine.sourceEditor,
    editorKeySource: assembly.engine.editorKeySource,
    textEntryModality: assembly.adapters.textEntryModality, appVersionSource: const PlatformAppVersionSource(),
    routeRepository: _routeRepository, demoProgramSource: _demoProgramSource,
    routeEvaluators: assembly.engine.routeEvaluators,
    referenceRepository: _referenceRepository,
    syntaxHelpSource: assembly.engine.syntaxHelpSource,
    programExporter: assembly.engine.programExporter,
    localProgressStore: assembly.stores.progress,
    progressUpdates: assembly.stores.progressUpdates,
    progressHistory: assembly.stores.history,
    programConstructReader: assembly.engine.programConstructReader,
    exerciseChecker: assembly.engine.exerciseChecker,
    programTools: assembly.engine.programTools,
    userExerciseRepository: assembly.sync.userExercises,
    agent: assembly.agent,
  );
}

final BundledReferenceRepository _referenceRepository =
    BundledReferenceRepository(assetLoader: rootBundle.loadString);

final BundledRouteRepository _routeRepository = BundledRouteRepository(
  assetLoader: rootBundle.loadString,
);

final BundledDemoProgramSource _demoProgramSource = BundledDemoProgramSource(
  assetLoader: rootBundle.loadString,
);
