import 'package:flutter/services.dart';

final class _SilentTextInputControl with TextInputControl {}

void silenceSystemTextInput() => TextInput.setInputControl(_SilentTextInputControl());
