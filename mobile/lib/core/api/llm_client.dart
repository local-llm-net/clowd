import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:http/http.dart' as http;

import 'api_exception.dart';
import 'sse.dart';

/// Parsed `GET /health` body (spec v1: `status`, `kind`, `version`,
/// `model_loaded`). Every field is optional so older/foreign servers work.
class HealthInfo {
  const HealthInfo({
    this.status,
    this.kind,
    this.version,
    this.modelLoaded,
    this.modelName,
  });

  final String? status;
  final String? kind;
  final String? version;

  /// `true`/`false`, or null if the server did not say.
  final bool? modelLoaded;

  /// Set when `model_loaded` carries a model name instead of a boolean.
  final String? modelName;

  factory HealthInfo.fromJson(Map<String, dynamic> json) {
    String? str(String key) => json[key] is String ? json[key] as String : null;
    final loaded = json['model_loaded'];
    return HealthInfo(
      status: str('status'),
      kind: str('kind'),
      version: str('version'),
      modelLoaded: switch (loaded) {
        bool b => b,
        String s => s.isNotEmpty,
        _ => null,
      },
      modelName: loaded is String && loaded.isNotEmpty ? loaded : null,
    );
  }
}

class ChatMessagePayload {
  const ChatMessagePayload(this.role, this.content);
  final String role;
  final String content;
  Map<String, dynamic> toJson() => {'role': role, 'content': content};
}

/// Minimal OpenAI-compatible client for one server base URL.
class LlmClient {
  LlmClient({
    required this.httpClient,
    required this.baseUrl,
    required this.token,
    this.requestTimeout = const Duration(seconds: 20),
  });

  final http.Client httpClient;

  /// Base URL without trailing slash and without `/v1`.
  final String baseUrl;
  final String token;

  /// Timeout for non-streaming requests and for the *first byte* of a
  /// streaming response (the model may need a moment to start).
  final Duration requestTimeout;

  Uri _uri(String path) => Uri.parse('$baseUrl$path');

  Map<String, String> get _authHeaders => {
    'Authorization': 'Bearer $token',
    'Accept': 'application/json',
  };

  /// Unauthenticated health check. Throws [ApiException].
  Future<HealthInfo> health({
    Duration timeout = const Duration(milliseconds: 2500),
  }) async {
    final response = await _guard(
      () => httpClient
          .get(_uri('/health'), headers: const {'Accept': 'application/json'})
          .timeout(timeout),
    );
    if (response.statusCode != 200) {
      throw ServerErrorException(
        'Health check failed (HTTP ${response.statusCode}).',
        statusCode: response.statusCode,
      );
    }
    final json = _decodeObject(response.body);
    if (json == null) {
      throw const ProtocolException('The health check returned invalid JSON.');
    }
    return HealthInfo.fromJson(json);
  }

  /// `GET /v1/models` -> list of model ids.
  Future<List<String>> models() async {
    final response = await _guard(
      () => httpClient
          .get(_uri('/v1/models'), headers: _authHeaders)
          .timeout(requestTimeout),
    );
    _throwForStatus(response.statusCode, response.body);
    final json = _decodeObject(response.body);
    final data = json?['data'];
    if (data is! List) {
      throw const ProtocolException('The model list was not understood.');
    }
    return [
      for (final m in data)
        if (m is Map && m['id'] is String) m['id'] as String,
    ];
  }

  /// Streams a chat completion. Falls back transparently when the server
  /// ignores `stream: true` and answers with a single JSON completion.
  ///
  /// Completing [abortTrigger] cancels the request (the stream then ends
  /// with an [http.RequestAbortedException], which callers treat as "stopped").
  Stream<ChatDelta> streamChat({
    required String model,
    required List<ChatMessagePayload> messages,
    double? temperature,
    Future<void>? abortTrigger,
  }) async* {
    final request = http.AbortableRequest(
      'POST',
      _uri('/v1/chat/completions'),
      abortTrigger: abortTrigger,
    );
    request.headers.addAll({
      ..._authHeaders,
      'Accept': 'text/event-stream, application/json',
      'Content-Type': 'application/json',
    });
    request.body = jsonEncode({
      'model': model,
      'messages': [for (final m in messages) m.toJson()],
      'stream': true,
      'temperature': ?temperature,
    });

    final response = await _guard(
      () => httpClient.send(request).timeout(requestTimeout),
    );
    if (response.statusCode != 200) {
      final body = await _readBody(response);
      _throwForStatus(response.statusCode, body);
    }
    final contentType = response.headers['content-type'] ?? '';
    if (contentType.contains('text/event-stream')) {
      yield* chatDeltas(sseDataEvents(_mapStreamErrors(response.stream)));
      return;
    }
    // Non-streaming fallback: one JSON object (or an SSE body served with the
    // wrong content type, which we sniff for).
    final body = await _readBody(response);
    final trimmed = body.trimLeft();
    if (trimmed.startsWith('data:')) {
      yield* chatDeltas(Stream.fromIterable([...?_sseFromString(body)]));
      return;
    }
    final json = _decodeObject(body);
    if (json == null) {
      throw const ProtocolException('The server returned an unreadable reply.');
    }
    final error = errorMessageFromJson(json);
    if (error != null) throw ServerErrorException(error);
    final delta = deltaFromChunk(json);
    if (delta != null) yield delta;
  }

  static List<String>? _sseFromString(String body) {
    final decoder = SseDecoder();
    return [...decoder.add(body), ...decoder.close()];
  }

  Stream<List<int>> _mapStreamErrors(Stream<List<int>> stream) =>
      stream.handleError(
        (Object e) => throw const ServerUnreachableException(
          'the connection dropped mid-reply',
        ),
        test: (e) =>
            e is SocketException ||
            e is HttpException ||
            (e is http.ClientException && e is! http.RequestAbortedException),
      );

  Future<String> _readBody(http.StreamedResponse response) async {
    try {
      return await response.stream.bytesToString().timeout(requestTimeout);
    } on TimeoutException {
      return '';
    }
  }

  static Map<String, dynamic>? _decodeObject(String body) {
    try {
      final json = jsonDecode(body);
      return json is Map<String, dynamic> ? json : null;
    } on FormatException {
      return null;
    }
  }

  static void _throwForStatus(int status, String body) {
    if (status >= 200 && status < 300) return;
    final json = _decodeObject(body);
    final message = json == null ? null : errorMessageFromJson(json);
    if (status == 401 || status == 403) throw const UnauthorizedException();
    if (status == 503) throw NoModelLoadedException(message);
    throw ServerErrorException(
      message ?? 'The server returned HTTP $status.',
      statusCode: status,
    );
  }

  /// Maps transport failures onto [ServerUnreachableException].
  static Future<T> _guard<T>(Future<T> Function() run) async {
    try {
      return await run();
    } on TimeoutException {
      throw const ServerUnreachableException('timed out');
    } on SocketException catch (e) {
      throw ServerUnreachableException(e.osError?.message ?? e.message);
    } on HandshakeException {
      throw const ServerUnreachableException('TLS handshake failed');
    } on http.RequestAbortedException {
      rethrow;
    } on http.ClientException catch (e) {
      throw ServerUnreachableException(e.message);
    }
  }
}
