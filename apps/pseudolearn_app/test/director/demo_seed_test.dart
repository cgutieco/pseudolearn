import 'package:flutter_test/flutter_test.dart';
import 'package:pseudolearn_app/director/command/director_failure.dart';
import 'package:pseudolearn_app/director/command/director_request.dart';
import 'package:pseudolearn_app/director/session/demo_seed.dart';
import 'package:pseudolearn_app/domain/model/profiles/syntax_profile_id.dart';
import 'package:pseudolearn_app/domain/model/settings/app_theme_mode.dart';
import 'package:pseudolearn_app/domain/model/settings/ui_language_id.dart';

void main() {
  test('an empty seed is repeatable and has a sample program', () {
    final seed = DemoSeed.fromJson(const DirectorRequest({}));
    expect(seed.now, DateTime.parse('2026-01-15T09:41:00'));
    expect(seed.location, '/biblioteca');
    expect(seed.preferences.hasSeenOnboarding, isTrue);
    expect(seed.preferences.agentLauncherShown, isFalse);
    expect(seed.documents.single.asset, 'assets/demo/guided_demo_es.pseudo');
  });

  test('language, theme and documents are taken from the request', () {
    final seed = DemoSeed.fromJson(const DirectorRequest({
      'language': 'en',
      'theme': 'dark',
      'documents': [
        {'id': 'a', 'title': 'A', 'profile': 'english', 'content': ''},
      ],
    }));
    expect(seed.preferences.language, UiLanguageId.english);
    expect(seed.preferences.themeMode, AppThemeMode.dark);
    expect(seed.documents.single.profile, SyntaxProfileId.english);
    expect(seed.documents.single.content, isEmpty);
  });

  test('unknown values are rejected', () {
    for (final values in <Map<String, Object?>>[
      {'language': 'fr'},
      {'theme': 'sepia'},
      {'documents': ['x']},
      {'documents': [{'id': 'a'}]},
    ]) {
      expect(() => DemoSeed.fromJson(DirectorRequest(values)), throwsA(isA<DirectorFailure>()), reason: '$values');
    }
  });
}
