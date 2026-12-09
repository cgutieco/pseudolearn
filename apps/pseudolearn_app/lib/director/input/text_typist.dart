import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import '../command/director_failure.dart';
import 'typing_rhythm.dart';

EditableTextState focusedEditable() {
  final context = FocusManager.instance.primaryFocus?.context;
  final editable = context?.findAncestorStateOfType<EditableTextState>();
  if (editable == null) {
    throw const DirectorFailure('no_text_focus', 'No text field has focus; tap one or pass a target');
  }
  return editable;
}

void insertText(String inserted) {
  final editable = focusedEditable();
  if (editable.widget.readOnly) {
    throw const DirectorFailure('read_only_field', 'The focused text field is read only');
  }
  if (inserted == '\n' && editable.widget.maxLines == 1) {
    editable.performAction(editable.widget.textInputAction ?? TextInputAction.done);
    return;
  }
  final value = editable.textEditingValue;
  final selection = value.selection.isValid ? value.selection : TextSelection.collapsed(offset: value.text.length);
  editable.userUpdateTextEditingValue(
    TextEditingValue(
      text: value.text.replaceRange(selection.start, selection.end, inserted),
      selection: TextSelection.collapsed(offset: selection.start + inserted.length),
    ),
    SelectionChangedCause.keyboard,
  );
}

void replaceAllText(String text) {
  final editable = focusedEditable();
  editable.userUpdateTextEditingValue(
    editable.textEditingValue.copyWith(selection: TextSelection(baseOffset: 0, extentOffset: editable.textEditingValue.text.length)),
    SelectionChangedCause.keyboard,
  );
  insertText(text);
}

Future<void> typeText(String text, {required int seed, required int pace}) async {
  final characters = text.characters.toList();
  final delays = typingDelays(characters, seed: seed, pace: pace);
  for (var position = 0; position < characters.length; position++) {
    insertText(characters[position]);
    await Future<void>.delayed(delays[position]);
  }
}
