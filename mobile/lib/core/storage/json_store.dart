import 'dart:convert';
import 'dart:io';

/// Minimal JSON document store keyed by relative path.
abstract class JsonStore {
  Future<Object?> read(String relativePath);
  Future<void> write(String relativePath, Object? json);
  Future<void> delete(String relativePath);

  /// Relative paths of `*.json` documents directly inside [relativeDir].
  Future<List<String>> list(String relativeDir);
  Future<void> deleteDir(String relativeDir);
}

/// JSON files rooted at a directory (the app-support dir). Writes are atomic
/// (temp file + rename) so a crash mid-write never corrupts history.
class FileJsonStore implements JsonStore {
  FileJsonStore(this.root);

  final Directory root;

  File _file(String relativePath) => File('${root.path}/$relativePath');

  @override
  Future<Object?> read(String relativePath) async {
    final file = _file(relativePath);
    if (!await file.exists()) return null;
    try {
      return jsonDecode(await file.readAsString());
    } on FormatException {
      return null; // corrupted file: treat as missing rather than crash
    }
  }

  @override
  Future<void> write(String relativePath, Object? json) async {
    final file = _file(relativePath);
    await file.parent.create(recursive: true);
    final tmp = File('${file.path}.tmp');
    await tmp.writeAsString(jsonEncode(json), flush: true);
    await tmp.rename(file.path);
  }

  @override
  Future<void> delete(String relativePath) async {
    final file = _file(relativePath);
    if (await file.exists()) await file.delete();
  }

  @override
  Future<List<String>> list(String relativeDir) async {
    final dir = Directory('${root.path}/$relativeDir');
    if (!await dir.exists()) return const [];
    return [
      await for (final entity in dir.list())
        if (entity is File && entity.path.endsWith('.json'))
          '$relativeDir/${entity.uri.pathSegments.last}',
    ];
  }

  @override
  Future<void> deleteDir(String relativeDir) async {
    final dir = Directory('${root.path}/$relativeDir');
    if (await dir.exists()) await dir.delete(recursive: true);
  }
}

/// In-memory store (tests). Round-trips through JSON text so tests catch
/// serialisation bugs.
class MemoryJsonStore implements JsonStore {
  final Map<String, String> files = {};

  @override
  Future<Object?> read(String relativePath) async {
    final text = files[relativePath];
    return text == null ? null : jsonDecode(text);
  }

  @override
  Future<void> write(String relativePath, Object? json) async =>
      files[relativePath] = jsonEncode(json);

  @override
  Future<void> delete(String relativePath) async => files.remove(relativePath);

  @override
  Future<List<String>> list(String relativeDir) async => [
    for (final k in files.keys)
      if (k.startsWith('$relativeDir/') &&
          k.endsWith('.json') &&
          !k.substring(relativeDir.length + 1).contains('/'))
        k,
  ];

  @override
  Future<void> deleteDir(String relativeDir) async =>
      files.removeWhere((k, _) => k.startsWith('$relativeDir/'));
}
