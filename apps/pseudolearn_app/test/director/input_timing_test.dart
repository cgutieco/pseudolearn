import 'dart:ui';
import 'package:flutter_test/flutter_test.dart';
import 'package:pseudolearn_app/director/input/motion_path.dart';
import 'package:pseudolearn_app/director/input/typing_rhythm.dart';

void main() {
  test('the same seed reproduces the same rhythm and another seed does not', () {
    final characters = 'Escribir "hola";\n'.split('');
    final first = typingDelays(characters, seed: 7, pace: 70);
    expect(typingDelays(characters, seed: 7, pace: 70), first);
    expect(typingDelays(characters, seed: 8, pace: 70), isNot(first));
    expect(first.last, greaterThan(const Duration(milliseconds: 240)));
  });

  test('no pace means no waiting and no characters means no delays', () {
    expect(typingDelays(['a', ' ', '\n'], seed: 1, pace: 0), everyElement(Duration.zero));
    expect(typingDelays(const [], seed: 1, pace: 70), isEmpty);
  });

  test('a curved path ends exactly on its destination', () {
    final path = curvedPath(Offset.zero, const Offset(100, 40), steps: 12, bend: 0.1);
    expect(path, hasLength(12));
    expect(path.last, const Offset(100, 40));
    expect(stepsFor(Duration.zero), 1);
  });

  test('approach time stays within its limits', () {
    expect(approachDuration(Offset.zero, Offset.zero).inMilliseconds, 200);
    expect(approachDuration(Offset.zero, const Offset(9000, 0)).inMilliseconds, 650);
  });
}
