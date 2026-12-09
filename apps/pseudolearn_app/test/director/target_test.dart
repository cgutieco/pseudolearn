import 'dart:ui';
import 'package:flutter_test/flutter_test.dart';
import 'package:pseudolearn_app/director/command/director_failure.dart';
import 'package:pseudolearn_app/director/locate/screen_node.dart';
import 'package:pseudolearn_app/director/locate/target.dart';

const ScreenNode _run = ScreenNode(
  rect: Rect.fromLTWH(10, 20, 40, 40),
  identifier: 'execution.run',
  tooltip: 'Ejecutar',
  traits: {'button'},
);

void main() {
  test('matches by identifier, exact text, substring and trait', () {
    expect(Target.fromJson({'id': 'execution.run'}).matches(_run), isTrue);
    expect(Target.fromJson({'label': 'Ejecutar'}).matches(_run), isTrue);
    expect(Target.fromJson({'contains': 'ejecu'}).matches(_run), isTrue);
    expect(Target.fromJson({'trait': 'button'}).matches(_run), isTrue);
  });

  test('every given condition has to hold', () {
    expect(Target.fromJson({'id': 'execution.run', 'label': 'Detener'}).matches(_run), isFalse);
    expect(Target.fromJson({'label': 'Ejecu'}).matches(_run), isFalse);
  });

  test('anchors inside the rectangle by fraction', () {
    final target = Target.fromJson({'id': 'x', 'at': [0.25, 1]});
    expect(target.anchorIn(_run.rect), const Offset(20, 60));
  });

  test('rejects empty and malformed targets', () {
    for (final json in [null, 'run', <String, Object?>{}, {'at': [0.5, 0.5]}, {'point': [1]}]) {
      expect(() => Target.fromJson(json), throwsA(isA<DirectorFailure>()), reason: '$json');
    }
    expect(() => Target.fromJson({'id': 3}), throwsA(isA<DirectorFailure>()));
  });
}
