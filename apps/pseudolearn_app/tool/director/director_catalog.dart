const Map<String, Object?> _target = {
  'type': 'object',
  'description': 'Element on screen. Give id (stable identifier), label (exact visible or accessible text), '
      'contains (substring), key (widget key), trait (button, textField, selected...) or point [x,y]. '
      'index picks one of several matches (-1 is the last); at [fx,fy] picks a spot inside it.',
  'properties': {
    'id': {'type': 'string'},
    'label': {'type': 'string'},
    'contains': {'type': 'string'},
    'key': {'type': 'string'},
    'trait': {'type': 'string'},
    'point': {'type': 'array', 'items': {'type': 'number'}},
    'at': {'type': 'array', 'items': {'type': 'number'}},
    'index': {'type': 'integer'},
  },
};

const Map<String, Object?> _text = {'type': 'string'};
const Map<String, Object?> _number = {'type': 'number'};
const Map<String, Object?> _flag = {'type': 'boolean'};

final class CatalogEntry {
  final String operation;
  final String summary;
  final Map<String, Object?> properties;
  final List<String> required;

  const CatalogEntry(this.operation, this.summary, {this.properties = const {}, this.required = const []});
}

const List<CatalogEntry> operationCatalog = [
  CatalogEntry('tree', 'List every element on screen with its identifier, texts, traits and rectangle'),
  CatalogEntry('screenshot', 'See the current screen as an image', properties: {'maxWidth': _number}),
  CatalogEntry('info', 'Current route, screen size, pixel ratio and pointer kind'),
  CatalogEntry('tap', 'Tap or click an element', properties: {'target': _target}, required: ['target']),
  CatalogEntry('longPress', 'Press and hold an element', properties: {'target': _target, 'duration': _number}, required: ['target']),
  CatalogEntry('hover', 'Move the pointer over an element', properties: {'target': _target}, required: ['target']),
  CatalogEntry('swipe', 'Swipe across an element', properties: {'target': _target, 'direction': _text, 'distance': _number, 'duration': _number}, required: ['target', 'direction']),
  CatalogEntry('drag', 'Drag from one element or point to another', properties: {'target': _target, 'to': _target, 'duration': _number}, required: ['target', 'to']),
  CatalogEntry('scroll', 'Scroll the content under an element by dx and dy logical pixels', properties: {'target': _target, 'dx': _number, 'dy': _number, 'duration': _number}, required: ['target']),
  CatalogEntry('pinch', 'Zoom with two fingers; scale above 1 zooms in', properties: {'target': _target, 'scale': _number, 'duration': _number}, required: ['target']),
  CatalogEntry('type', 'Type text character by character into the focused field or the target. pace is milliseconds per character', properties: {'text': _text, 'target': _target, 'pace': _number, 'seed': _number}, required: ['text']),
  CatalogEntry('setText', 'Replace the whole content of a field at once', properties: {'text': _text, 'target': _target}, required: ['text']),
  CatalogEntry('key', 'Press a key: enter, tab, escape, backspace, delete, space, f1, arrows, home, end', properties: {'key': _text, 'modifiers': {'type': 'array', 'items': _text}, 'repeat': _number}, required: ['key']),
  CatalogEntry('waitFor', 'Wait until an element appears, or disappears with gone', properties: {'target': _target, 'gone': _flag, 'timeout': _number}, required: ['target']),
  CatalogEntry('locate', 'Return where an element is without touching it', properties: {'target': _target}, required: ['target']),
  CatalogEntry('settle', 'Wait until the screen stops changing'),
  CatalogEntry('navigate', 'Go to a route such as /biblioteca/documento/<id>, /conocimiento, /progreso or /ajustes', properties: {'location': _text, 'push': _flag}, required: ['location']),
  CatalogEntry('back', 'Return to the previous screen'),
  CatalogEntry('reset', 'Wipe the demo workspace and seed it again', properties: {
    'language': _text,
    'theme': _text,
    'location': _text,
    'editorFontSize': _number,
    'agent': _flag,
    'assistance': _flag,
    'onboardingSeen': _flag,
    'now': _text,
    'documents': {
      'type': 'array',
      'items': {
        'type': 'object',
        'properties': {'id': _text, 'title': _text, 'profile': _text, 'content': _text},
        'required': ['id', 'title', 'content'],
      },
    },
  }),
];
