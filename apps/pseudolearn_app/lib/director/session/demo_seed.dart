import '../../domain/model/profiles/syntax_profile_id.dart';
import '../../domain/model/settings/app_preferences.dart';
import '../../domain/model/settings/app_theme_mode.dart';
import '../../domain/model/settings/ui_language_id.dart';
import '../command/director_failure.dart';
import '../command/director_request.dart';

const Map<String, UiLanguageId> _languages = {'es': UiLanguageId.spanish, 'en': UiLanguageId.english};

const String _defaultInstant = '2026-01-15T09:41:00';

final class DemoDocument {
  final String id;
  final String title;
  final SyntaxProfileId profile;
  final String? content;
  final String? asset;

  const DemoDocument({required this.id, required this.title, required this.profile, this.content, this.asset});

  factory DemoDocument.fromJson(Object? json) {
    final request = nestedRequest(json);
    if (request == null) {
      throw const DirectorFailure('invalid_seed', 'Every seeded document must be an object');
    }
    return DemoDocument(
      id: request.text('id'),
      title: request.text('title'),
      profile: _named(SyntaxProfileId.values, request.optionalText('profile') ?? 'classicSpanish'),
      content: request.optionalText('content'),
      asset: request.optionalText('asset'),
    );
  }
}

final class DemoSeed {
  final String language;
  final AppThemeMode theme;
  final double editorFontSize;
  final bool showsAgent;
  final bool onboardingSeen;
  final bool assistance;
  final DateTime now;
  final String location;
  final List<DemoDocument> documents;

  const DemoSeed({
    required this.language,
    required this.theme,
    required this.editorFontSize,
    required this.showsAgent,
    required this.onboardingSeen,
    required this.assistance,
    required this.now,
    required this.location,
    required this.documents,
  });

  factory DemoSeed.fromJson(DirectorRequest request) {
    final language = request.optionalText('language') ?? 'es';
    if (!_languages.containsKey(language)) {
      throw const DirectorFailure('invalid_seed', 'Seed language must be "es" or "en"');
    }
    final documents = request.values['documents'];
    return DemoSeed(
      language: language,
      theme: _named(AppThemeMode.values, request.optionalText('theme') ?? 'light'),
      editorFontSize: request.number('editorFontSize', 14),
      showsAgent: request.flag('agent'),
      onboardingSeen: request.flag('onboardingSeen', fallback: true),
      assistance: request.flag('assistance'),
      now: DateTime.tryParse(request.optionalText('now') ?? '') ?? DateTime.parse(_defaultInstant),
      location: request.optionalText('location') ?? '/biblioteca',
      documents: documents is List
          ? [for (final entry in documents) DemoDocument.fromJson(entry)]
          : _defaultDocuments(language),
    );
  }

  AppPreferences get preferences => const AppPreferences.defaults().copyWith(
    language: _languages[language],
    themeMode: theme,
    editorFontSize: editorFontSize,
    hasSeenOnboarding: onboardingSeen,
    agentLauncherShown: showsAgent,
    editorAssistance: assistance,
  );
}

List<DemoDocument> _defaultDocuments(String language) => [
  DemoDocument(
    id: 'demo-guided',
    title: language == 'es' ? 'Promedio de notas' : 'Grade average',
    profile: language == 'es' ? SyntaxProfileId.classicSpanish : SyntaxProfileId.english,
    asset: 'assets/demo/guided_demo_$language.pseudo',
  ),
];

T _named<T extends Enum>(List<T> values, String name) => values.firstWhere(
  (value) => value.name == name,
  orElse: () => throw DirectorFailure(
    'invalid_seed',
    'Unknown value "$name"; use one of ${values.map((value) => value.name).join(', ')}',
  ),
);
