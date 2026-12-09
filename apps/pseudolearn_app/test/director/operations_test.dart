import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:pseudolearn_app/director/command/director_failure.dart';
import 'package:pseudolearn_app/director/input/key_presser.dart';
import 'package:pseudolearn_app/director/input/text_typist.dart';
import 'package:pseudolearn_app/director/locate/locator.dart';
import 'package:pseudolearn_app/director/locate/semantics_reader.dart';
import 'package:pseudolearn_app/director/locate/target.dart';

Widget _host(Widget child) => MaterialApp(home: Scaffold(body: Center(child: child)));

void main() {
  testWidgets('finds an element by identifier, label and widget key', (tester) async {
    final semantics = tester.ensureSemantics();
    await tester.pumpWidget(_host(Semantics(
      identifier: 'probe.button',
      child: TextButton(key: const ValueKey('probe-key'), onPressed: () {}, child: const Text('Probe')),
    )));
    final byId = locateNow(const Target(identifier: 'probe.button'));
    final byKey = locateNow(const Target(key: 'probe-key'));
    expect(byId, isNotNull);
    expect(byKey!.point, offsetMoreOrLessEquals(byId!.point, epsilon: 1));
    expect(byId.point, offsetMoreOrLessEquals(tester.getCenter(find.byType(TextButton)), epsilon: 1));
    expect(locateNow(const Target(label: 'Missing')), isNull);
    expect(locateNow(const Target(identifier: 'probe.button', index: 3)), isNull);
    expect(readScreenNodes().map((node) => node.identifier), contains('probe.button'));
    semantics.dispose();
  });

  testWidgets('types at the cursor and reports the change like a keyboard', (tester) async {
    final changes = <String>[];
    final controller = TextEditingController(text: 'ac');
    await tester.pumpWidget(_host(TextField(controller: controller, autofocus: true, onChanged: changes.add)));
    await tester.pump();
    controller.selection = const TextSelection.collapsed(offset: 1);
    insertText('b');
    expect(controller.text, 'abc');
    replaceAllText('nuevo');
    expect(controller.text, 'nuevo');
    expect(changes.last, 'nuevo');
    pressKey('backspace');
    await tester.pump();
    expect(controller.text, 'nuev');
  });

  testWidgets('refuses to type without focus or into a read only field', (tester) async {
    await tester.pumpWidget(_host(const Text('nothing')));
    expect(() => insertText('a'), throwsA(isA<DirectorFailure>()));
    expect(() => pressKey('hyper'), throwsA(isA<DirectorFailure>()));
    await tester.pumpWidget(_host(const TextField(readOnly: true, autofocus: true)));
    await tester.pump();
    expect(() => insertText('a'), throwsA(isA<DirectorFailure>()));
  });
}
