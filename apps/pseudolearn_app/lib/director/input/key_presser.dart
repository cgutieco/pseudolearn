import 'dart:ui' as ui;
import 'package:flutter/services.dart';
import '../command/director_failure.dart';

typedef _Key = ({PhysicalKeyboardKey physical, LogicalKeyboardKey logical, String? character});

const Map<String, _Key> _keys = {
  'enter': (physical: PhysicalKeyboardKey.enter, logical: LogicalKeyboardKey.enter, character: '\n'),
  'tab': (physical: PhysicalKeyboardKey.tab, logical: LogicalKeyboardKey.tab, character: null),
  'escape': (physical: PhysicalKeyboardKey.escape, logical: LogicalKeyboardKey.escape, character: null),
  'backspace': (physical: PhysicalKeyboardKey.backspace, logical: LogicalKeyboardKey.backspace, character: null),
  'delete': (physical: PhysicalKeyboardKey.delete, logical: LogicalKeyboardKey.delete, character: null),
  'space': (physical: PhysicalKeyboardKey.space, logical: LogicalKeyboardKey.space, character: ' '),
  'f1': (physical: PhysicalKeyboardKey.f1, logical: LogicalKeyboardKey.f1, character: null),
  'up': (physical: PhysicalKeyboardKey.arrowUp, logical: LogicalKeyboardKey.arrowUp, character: null),
  'down': (physical: PhysicalKeyboardKey.arrowDown, logical: LogicalKeyboardKey.arrowDown, character: null),
  'left': (physical: PhysicalKeyboardKey.arrowLeft, logical: LogicalKeyboardKey.arrowLeft, character: null),
  'right': (physical: PhysicalKeyboardKey.arrowRight, logical: LogicalKeyboardKey.arrowRight, character: null),
  'home': (physical: PhysicalKeyboardKey.home, logical: LogicalKeyboardKey.home, character: null),
  'end': (physical: PhysicalKeyboardKey.end, logical: LogicalKeyboardKey.end, character: null),
};

const Map<String, _Key> _modifiers = {
  'shift': (physical: PhysicalKeyboardKey.shiftLeft, logical: LogicalKeyboardKey.shiftLeft, character: null),
  'control': (physical: PhysicalKeyboardKey.controlLeft, logical: LogicalKeyboardKey.controlLeft, character: null),
  'alt': (physical: PhysicalKeyboardKey.altLeft, logical: LogicalKeyboardKey.altLeft, character: null),
  'meta': (physical: PhysicalKeyboardKey.metaLeft, logical: LogicalKeyboardKey.metaLeft, character: null),
};

void pressKey(String name, {List<String> modifiers = const []}) {
  final key = _keys[name] ?? _unknown('key', name, _keys.keys);
  final held = [for (final modifier in modifiers) _modifiers[modifier] ?? _unknown('modifier', modifier, _modifiers.keys)];
  for (final modifier in held) {
    _send(modifier, ui.KeyEventType.down);
  }
  _send(key, ui.KeyEventType.down);
  _send(key, ui.KeyEventType.up);
  for (final modifier in held.reversed) {
    _send(modifier, ui.KeyEventType.up);
  }
}

Never _unknown(String kind, String name, Iterable<String> known) =>
    throw DirectorFailure('unknown_$kind', 'Unknown $kind "$name"; use one of ${known.join(', ')}');

void _send(_Key key, ui.KeyEventType type) {
  ui.PlatformDispatcher.instance.onKeyData?.call(ui.KeyData(
    timeStamp: Duration(microseconds: DateTime.now().microsecondsSinceEpoch),
    type: type,
    physical: key.physical.usbHidUsage,
    logical: key.logical.keyId,
    character: type == ui.KeyEventType.down ? key.character : null,
    synthesized: true,
  ));
}
