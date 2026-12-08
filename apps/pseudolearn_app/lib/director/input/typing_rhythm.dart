import 'dart:math';

const int _afterSpace = 45;
const int _afterBreak = 240;
const int _afterPunctuation = 110;
const String _punctuation = ',;:.()[]{}';

List<Duration> typingDelays(List<String> characters, {required int seed, required int pace}) {
  final random = Random(seed);
  return [
    for (final character in characters)
      Duration(milliseconds: (pace * (0.55 + random.nextDouble() * 0.9)).round() + _pauseAfter(character, pace)),
  ];
}

int _pauseAfter(String character, int pace) {
  if (pace == 0) return 0;
  if (character == ' ') return _afterSpace;
  if (character == '\n') return _afterBreak;
  return _punctuation.contains(character) ? _afterPunctuation : 0;
}
