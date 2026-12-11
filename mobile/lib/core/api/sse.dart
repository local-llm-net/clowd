import 'dart:async';
import 'dart:convert';

import 'api_exception.dart';

/// Incremental Server-Sent Events decoder.
///
/// Feed it arbitrary byte/string chunks (network packets can split lines,
/// multi-byte UTF-8 characters and even `\r\n` pairs anywhere) and it yields
/// the `data` payload of each complete event. Only the fields an
/// OpenAI-compatible server uses are handled; `event:`, `id:`, `retry:` and
/// comment lines are ignored.
class SseDecoder {
  final StringBuffer _line = StringBuffer();
  final List<String> _data = [];
  bool _lastWasCr = false;

  /// Adds a decoded text chunk and returns any events completed by it.
  List<String> add(String chunk) {
    final events = <String>[];
    for (var i = 0; i < chunk.length; i++) {
      final ch = chunk[i];
      if (ch == '\n') {
        if (_lastWasCr) {
          // Second half of a \r\n that was split across chunks/positions.
          _lastWasCr = false;
          continue;
        }
        _endLine(events);
      } else if (ch == '\r') {
        _endLine(events);
        _lastWasCr = true;
        continue;
      } else {
        _line.write(ch);
      }
      _lastWasCr = false;
    }
    return events;
  }

  /// Flushes a trailing event that was not terminated by a blank line
  /// (some servers just close the connection after the last `data:` line).
  List<String> close() {
    final events = <String>[];
    if (_line.isNotEmpty) _endLine(events);
    if (_data.isNotEmpty) {
      events.add(_data.join('\n'));
      _data.clear();
    }
    return events;
  }

  void _endLine(List<String> events) {
    final line = _line.toString();
    _line.clear();
    if (line.isEmpty) {
      if (_data.isNotEmpty) {
        events.add(_data.join('\n'));
        _data.clear();
      }
      return;
    }
    if (line.startsWith(':')) return; // comment / keep-alive
    final colon = line.indexOf(':');
    final field = colon == -1 ? line : line.substring(0, colon);
    var value = colon == -1 ? '' : line.substring(colon + 1);
    if (value.startsWith(' ')) value = value.substring(1);
    if (field == 'data') _data.add(value);
  }
}

/// Converts a byte stream into SSE `data` payloads.
Stream<String> sseDataEvents(Stream<List<int>> bytes) async* {
  final decoder = SseDecoder();
  await for (final text in bytes.cast<List<int>>().transform(utf8.decoder)) {
    for (final event in decoder.add(text)) {
      yield event;
    }
  }
  for (final event in decoder.close()) {
    yield event;
  }
}

/// One piece of an assistant reply.
class ChatDelta {
  const ChatDelta({this.content = '', this.finishReason, this.model});
  final String content;
  final String? finishReason;
  final String? model;
}

/// Turns SSE `data` payloads of an OpenAI `chat.completion.chunk` stream into
/// [ChatDelta]s. Stops at `[DONE]`; throws [ServerErrorException] for error
/// payloads and [ProtocolException] for unparseable chunks.
Stream<ChatDelta> chatDeltas(Stream<String> dataEvents) async* {
  await for (final data in dataEvents) {
    final trimmed = data.trim();
    if (trimmed.isEmpty) continue;
    if (trimmed == '[DONE]') return;
    final Object? json;
    try {
      json = jsonDecode(trimmed);
    } on FormatException {
      throw ProtocolException(
        'The server sent an unreadable stream chunk: ${_clip(trimmed)}',
      );
    }
    if (json is! Map<String, dynamic>) continue;
    final error = errorMessageFromJson(json);
    if (error != null) throw ServerErrorException(error);
    final delta = deltaFromChunk(json);
    if (delta != null) yield delta;
  }
}

/// Extracts the content of a streaming chunk or a full (non-stream)
/// completion. Returns null if there is nothing to emit.
ChatDelta? deltaFromChunk(Map<String, dynamic> json) {
  final choices = json['choices'];
  if (choices is! List || choices.isEmpty) return null;
  final choice = choices.first;
  if (choice is! Map) return null;
  final holder = choice['delta'] ?? choice['message'];
  var content = '';
  if (holder is Map) {
    final c = holder['content'];
    if (c is String) content = c;
  } else if (choice['text'] is String) {
    content = choice['text'] as String;
  }
  final finish = choice['finish_reason'];
  if (content.isEmpty && finish is! String) return null;
  return ChatDelta(
    content: content,
    finishReason: finish is String ? finish : null,
    model: json['model'] is String ? json['model'] as String : null,
  );
}

/// Understands `{"error": {"message": ...}}`, `{"error": "..."}` and
/// `{"detail": "..."}` shapes.
String? errorMessageFromJson(Map<String, dynamic> json) {
  final error = json['error'];
  if (error is Map) {
    final msg = error['message'];
    if (msg is String && msg.isNotEmpty) return msg;
    return 'The server reported an error.';
  }
  if (error is String && error.isNotEmpty) return error;
  final detail = json['detail'];
  if (detail is String && detail.isNotEmpty && !json.containsKey('choices')) {
    return detail;
  }
  return null;
}

String _clip(String s) => s.length > 80 ? '${s.substring(0, 80)}…' : s;
