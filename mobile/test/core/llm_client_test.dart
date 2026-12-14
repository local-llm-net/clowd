import 'dart:convert';

import 'package:clowd_companion/core/api/api_exception.dart';
import 'package:clowd_companion/core/api/llm_client.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';

const base = 'http://192.168.1.20:11435';

LlmClient clientFor(MockClientHandler handler) =>
    LlmClient(httpClient: MockClient(handler), baseUrl: base, token: 'tok');

LlmClient streamingClientFor(MockClientStreamHandler handler) => LlmClient(
  httpClient: MockClient.streaming(handler),
  baseUrl: base,
  token: 'tok',
);

const messages = [ChatMessagePayload('user', 'hi')];

void main() {
  group('health', () {
    test('is unauthenticated and parses spec fields', () async {
      late http.Request seen;
      final health = await clientFor((req) async {
        seen = req;
        return http.Response(
          jsonEncode({
            'status': 'ok',
            'kind': 'clowd',
            'version': '0.4.0',
            'model_loaded': true,
          }),
          200,
        );
      }).health();
      expect(seen.url.toString(), '$base/health');
      expect(seen.headers.containsKey('Authorization'), isFalse);
      expect(health.kind, 'clowd');
      expect(health.version, '0.4.0');
      expect(health.modelLoaded, isTrue);
    });

    test('model_loaded may carry a model name', () async {
      final health = await clientFor(
        (_) async => http.Response('{"model_loaded":"qwen3.5-4b"}', 200),
      ).health();
      expect(health.modelLoaded, isTrue);
      expect(health.modelName, 'qwen3.5-4b');
    });

    test('non-200 and invalid JSON are errors', () async {
      await expectLater(
        clientFor((_) async => http.Response('nope', 404)).health(),
        throwsA(isA<ServerErrorException>()),
      );
      await expectLater(
        clientFor((_) async => http.Response('<html>', 200)).health(),
        throwsA(isA<ProtocolException>()),
      );
    });

    test('transport failures map to ServerUnreachableException', () async {
      await expectLater(
        clientFor((_) async => throw http.ClientException('Connection refused'))
            .health(),
        throwsA(isA<ServerUnreachableException>()),
      );
    });
  });

  group('models', () {
    test('sends the bearer token and parses OpenAI format', () async {
      late http.Request seen;
      final models = await clientFor((req) async {
        seen = req;
        return http.Response(
          jsonEncode({
            'object': 'list',
            'data': [
              {'id': 'qwen2.5-0.5b', 'object': 'model'},
              {'id': 'llama3.2-1b', 'object': 'model'},
            ],
          }),
          200,
        );
      }).models();
      expect(seen.url.toString(), '$base/v1/models');
      expect(seen.headers['Authorization'], 'Bearer tok');
      expect(models, ['qwen2.5-0.5b', 'llama3.2-1b']);
    });

    test('401 means re-pair', () async {
      await expectLater(
        clientFor((_) async => http.Response('{"error":"unauthorized"}', 401))
            .models(),
        throwsA(
          isA<UnauthorizedException>().having(
            (e) => e.message,
            'message',
            contains('Re-pair'),
          ),
        ),
      );
    });
  });

  group('streamChat', () {
    http.StreamedResponse sse(List<String> events) => http.StreamedResponse(
      Stream.fromIterable([
        for (final e in events) utf8.encode('data: $e\n\n'),
      ]),
      200,
      headers: {'content-type': 'text/event-stream; charset=utf-8'},
    );

    test('posts an OpenAI streaming request and yields deltas', () async {
      late Map<String, dynamic> body;
      late http.BaseRequest seen;
      final client = streamingClientFor((req, bodyStream) async {
        seen = req;
        body = jsonDecode(await utf8.decodeStream(bodyStream));
        return sse([
          '{"choices":[{"delta":{"content":"Hel"}}]}',
          '{"choices":[{"delta":{"content":"lo"}}]}',
          '[DONE]',
        ]);
      });
      final out = await client
          .streamChat(model: 'm', messages: messages, temperature: 0.7)
          .map((d) => d.content)
          .join();
      expect(out, 'Hello');
      expect(seen.url.toString(), '$base/v1/chat/completions');
      expect(seen.headers['Authorization'], 'Bearer tok');
      expect(body['stream'], isTrue);
      expect(body['model'], 'm');
      expect(body['temperature'], 0.7);
      expect(body['messages'], [
        {'role': 'user', 'content': 'hi'},
      ]);
    });

    test('falls back to a non-stream JSON completion', () async {
      final client = clientFor(
        (_) async => http.Response(
          jsonEncode({
            'object': 'chat.completion',
            'choices': [
              {
                'message': {'role': 'assistant', 'content': 'Whole answer'},
                'finish_reason': 'stop',
              },
            ],
          }),
          200,
          headers: {'content-type': 'application/json'},
        ),
      );
      final out = await client
          .streamChat(model: 'm', messages: messages)
          .map((d) => d.content)
          .join();
      expect(out, 'Whole answer');
    });

    test('sniffs SSE served with the wrong content type', () async {
      final client = clientFor(
        (_) async => http.Response(
          'data: {"choices":[{"delta":{"content":"x"}}]}\n\ndata: [DONE]\n\n',
          200,
          headers: {'content-type': 'text/plain'},
        ),
      );
      expect(
        await client.streamChat(model: 'm', messages: messages).single,
        isA<dynamic>().having((d) => d.content, 'content', 'x'),
      );
    });

    test('401 -> re-pair, 503 -> no model loaded', () async {
      await expectLater(
        clientFor((_) async => http.Response('', 401))
            .streamChat(model: 'm', messages: messages)
            .toList(),
        throwsA(isA<UnauthorizedException>()),
      );
      await expectLater(
        clientFor(
          (_) async =>
              http.Response('{"error":{"message":"no model loaded"}}', 503),
        ).streamChat(model: 'm', messages: messages).toList(),
        throwsA(
          isA<NoModelLoadedException>().having(
            (e) => e.message,
            'message',
            contains('No model is loaded on the desktop'),
          ),
        ),
      );
    });

    test('other HTTP errors surface the server message', () async {
      await expectLater(
        clientFor(
          (_) async => http.Response(
            '{"error":{"message":"model \'x\' not found"}}',
            404,
          ),
        ).streamChat(model: 'x', messages: messages).toList(),
        throwsA(
          isA<ServerErrorException>()
              .having((e) => e.message, 'message', "model 'x' not found")
              .having((e) => e.statusCode, 'status', 404),
        ),
      );
    });

    test('a JSON error body with HTTP 200 is still an error', () async {
      await expectLater(
        clientFor(
          (_) async => http.Response(
            '{"error":{"message":"boom"}}',
            200,
            headers: {'content-type': 'application/json'},
          ),
        ).streamChat(model: 'm', messages: messages).toList(),
        throwsA(isA<ServerErrorException>()),
      );
    });
  });
}
