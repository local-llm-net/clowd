import 'dart:async';
import 'dart:convert';

import 'package:clowd_companion/core/api/api_exception.dart';
import 'package:clowd_companion/core/api/sse.dart';
import 'package:flutter_test/flutter_test.dart';

String chunk(String content, {String? finish}) => jsonEncode({
  'id': 'chatcmpl-1',
  'object': 'chat.completion.chunk',
  'model': 'qwen2.5-0.5b',
  'choices': [
    {
      'index': 0,
      'delta': {'content': content},
      'finish_reason': finish,
    },
  ],
});

/// Splits [text] into byte chunks of [size] (so multi-byte characters and
/// line endings get cut at arbitrary points).
Stream<List<int>> bytesIn(String text, int size) {
  final bytes = utf8.encode(text);
  return Stream.fromIterable([
    for (var i = 0; i < bytes.length; i += size)
      bytes.sublist(i, i + size > bytes.length ? bytes.length : i + size),
  ]);
}

Future<String> collect(Stream<List<int>> bytes) async {
  final deltas = await chatDeltas(sseDataEvents(bytes)).toList();
  return deltas.map((d) => d.content).join();
}

void main() {
  group('SseDecoder', () {
    test('emits an event per blank-line-terminated block', () {
      final d = SseDecoder();
      expect(d.add('data: one\n\ndata: two\n\n'), ['one', 'two']);
    });

    test('handles lines split across chunks', () {
      final d = SseDecoder();
      expect(d.add('da'), isEmpty);
      expect(d.add('ta: hel'), isEmpty);
      expect(d.add('lo\n'), isEmpty);
      expect(d.add('\n'), ['hello']);
    });

    test('handles CRLF, including a CR/LF pair split across chunks', () {
      final d = SseDecoder();
      expect(d.add('data: a\r'), isEmpty);
      expect(d.add('\n\r'), ['a']);
      expect(d.add('\ndata: b\r\n\r\n'), ['b']);
    });

    test('joins multiple data lines with newlines', () {
      final d = SseDecoder();
      expect(d.add('data: line1\ndata: line2\n\n'), ['line1\nline2']);
    });

    test('ignores comments, event/id/retry fields and keep-alives', () {
      final d = SseDecoder();
      expect(d.add(': ping\n\nevent: message\nid: 7\nretry: 10\ndata: x\n\n'), [
        'x',
      ]);
    });

    test('data without a space after the colon', () {
      expect(SseDecoder().add('data:{"a":1}\n\n'), ['{"a":1}']);
    });

    test('close() flushes an unterminated final event', () {
      final d = SseDecoder();
      expect(d.add('data: last'), isEmpty);
      expect(d.close(), ['last']);
    });
  });

  group('chat stream parsing', () {
    final body = StringBuffer()
      ..write(
        'data: ${jsonEncode({
          'choices': [
            {
              'delta': {'role': 'assistant'},
              'finish_reason': null,
            },
          ],
        })}\n\n',
      )
      ..write('data: ${chunk('Hello')}\n\n')
      ..write('data: ${chunk(', wörld 👋')}\n\n')
      ..write('data: ${chunk('!', finish: 'stop')}\n\n')
      ..write('data: [DONE]\n\n');

    for (final size in [1, 2, 3, 7, 64, 100000]) {
      test('reassembles content with $size-byte chunks', () async {
        expect(
          await collect(bytesIn(body.toString(), size)),
          'Hello, wörld 👋!',
        );
      });
    }

    test('stops at [DONE] and ignores anything after it', () async {
      final text =
          'data: ${chunk('a')}\n\ndata: [DONE]\n\ndata: ${chunk('b')}\n\n';
      expect(await collect(bytesIn(text, 5)), 'a');
    });

    test('works when the server closes without [DONE]', () async {
      final text = 'data: ${chunk('a')}\n\ndata: ${chunk('b')}';
      expect(await collect(bytesIn(text, 4)), 'ab');
    });

    test('exposes finish_reason and model', () async {
      final deltas = await chatDeltas(
        Stream.fromIterable([chunk('x', finish: 'length')]),
      ).toList();
      expect(deltas.single.finishReason, 'length');
      expect(deltas.single.model, 'qwen2.5-0.5b');
    });

    test('error payload mid-stream throws ServerErrorException', () async {
      final text =
          'data: ${chunk('partial')}\n\n'
          'data: {"error":{"message":"context length exceeded","type":"invalid_request_error"}}\n\n';
      final received = <String>[];
      await expectLater(
        chatDeltas(sseDataEvents(bytesIn(text, 9)))
            .forEach((d) => received.add(d.content)),
        throwsA(
          isA<ServerErrorException>().having(
            (e) => e.message,
            'message',
            'context length exceeded',
          ),
        ),
      );
      expect(received, ['partial']);
    });

    test('string-shaped error payload', () async {
      await expectLater(
        chatDeltas(Stream.value('{"error":"model not found"}')).toList(),
        throwsA(
          isA<ServerErrorException>().having(
            (e) => e.message,
            'message',
            'model not found',
          ),
        ),
      );
    });

    test('garbage chunk throws ProtocolException', () async {
      await expectLater(
        chatDeltas(Stream.value('{not json')).toList(),
        throwsA(isA<ProtocolException>()),
      );
    });

    test('non-object JSON and empty choices are skipped', () async {
      final deltas = await chatDeltas(
        Stream.fromIterable(['[]', '{"choices":[]}', chunk('ok')]),
      ).toList();
      expect(deltas.map((d) => d.content), ['ok']);
    });
  });

  group('deltaFromChunk', () {
    test('reads a full non-stream completion (message.content)', () {
      final d = deltaFromChunk({
        'choices': [
          {
            'message': {'role': 'assistant', 'content': 'Hi there'},
            'finish_reason': 'stop',
          },
        ],
      });
      expect(d?.content, 'Hi there');
      expect(d?.finishReason, 'stop');
    });

    test('reads legacy text completions', () {
      expect(
        deltaFromChunk({
          'choices': [
            {'text': 'legacy'},
          ],
        })?.content,
        'legacy',
      );
    });
  });
}
