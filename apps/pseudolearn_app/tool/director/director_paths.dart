import 'dart:io';
import 'package:path/path.dart' as p;

final String appRoot = p.dirname(p.dirname(p.dirname(Platform.script.toFilePath())));

final String directorHome = p.join(appRoot, 'build', 'director');

final String sessionFile = p.join(directorHome, 'session.json');
