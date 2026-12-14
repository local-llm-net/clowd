import 'dart:convert';
import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter_secure_storage/flutter_secure_storage.dart';

/// Where per-server bearer tokens live. Tokens never go into the JSON
/// server list or conversation files.
abstract class TokenStore {
  Future<String?> read(String serverId);
  Future<void> write(String serverId, String token);
  Future<void> delete(String serverId);
}

/// Android Keystore / iOS Keychain (and libsecret on Linux).
class SecureTokenStore implements TokenStore {
  SecureTokenStore([FlutterSecureStorage? storage])
    : _storage = storage ?? const FlutterSecureStorage();

  final FlutterSecureStorage _storage;
  static String _key(String id) => 'server-token:$id';

  @override
  Future<String?> read(String serverId) => _storage.read(key: _key(serverId));

  @override
  Future<void> write(String serverId, String token) =>
      _storage.write(key: _key(serverId), value: token);

  @override
  Future<void> delete(String serverId) => _storage.delete(key: _key(serverId));
}

/// Linux desktop is a *testing* target. Headless sessions (CI, Xvfb) often
/// have no Secret Service, so fall back to a 0600 file in the app-support
/// directory when libsecret is unavailable. Never used on Android/iOS.
class FallbackTokenStore implements TokenStore {
  FallbackTokenStore({required this.primary, required this.fallbackFile});

  final TokenStore primary;
  final File fallbackFile;
  bool _usePrimary = true;

  Future<T> _run<T>(Future<T> Function(TokenStore s) op) async {
    if (_usePrimary) {
      try {
        return await op(primary);
      } catch (e) {
        debugPrint('Secure storage unavailable ($e); using file token store.');
        _usePrimary = false;
      }
    }
    return op(_FileTokenStore(fallbackFile));
  }

  @override
  Future<String?> read(String serverId) => _run((s) => s.read(serverId));

  @override
  Future<void> write(String serverId, String token) =>
      _run((s) => s.write(serverId, token));

  @override
  Future<void> delete(String serverId) => _run((s) => s.delete(serverId));
}

class _FileTokenStore implements TokenStore {
  _FileTokenStore(this.file);
  final File file;

  Future<Map<String, dynamic>> _load() async {
    if (!await file.exists()) return {};
    try {
      final json = jsonDecode(await file.readAsString());
      return json is Map<String, dynamic> ? json : {};
    } on FormatException {
      return {};
    }
  }

  Future<void> _save(Map<String, dynamic> map) async {
    await file.parent.create(recursive: true);
    await file.writeAsString(jsonEncode(map), flush: true);
    if (Platform.isLinux || Platform.isMacOS) {
      await Process.run('chmod', ['600', file.path]);
    }
  }

  @override
  Future<String?> read(String serverId) async =>
      (await _load())[serverId] as String?;

  @override
  Future<void> write(String serverId, String token) async {
    final map = await _load();
    map[serverId] = token;
    await _save(map);
  }

  @override
  Future<void> delete(String serverId) async {
    final map = await _load();
    if (map.remove(serverId) != null) await _save(map);
  }
}

/// In-memory store for tests.
class MemoryTokenStore implements TokenStore {
  final Map<String, String> tokens = {};

  @override
  Future<String?> read(String serverId) async => tokens[serverId];

  @override
  Future<void> write(String serverId, String token) async =>
      tokens[serverId] = token;

  @override
  Future<void> delete(String serverId) async => tokens.remove(serverId);
}
