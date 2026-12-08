import 'dart:io';
import 'package:path/path.dart' as p;
import 'package:sqflite/sqflite.dart';
import '../data/index/index_schema.dart';

Future<Database> openLocalDatabase(Directory directory) async {
  final dbPath = p.join(directory.path, 'pseudolearn_index.db');
  return openDatabase(
    dbPath,
    version: IndexSchema.currentVersion,
    onCreate: (db, version) async {
      await IndexSchema.createAllTables(db);
    },
    onUpgrade: (db, oldVersion, newVersion) async {
      await IndexSchema.migrate(db, oldVersion, newVersion);
    },
  );
}
