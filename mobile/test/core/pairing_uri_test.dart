import 'package:clowd_companion/features/pairing/pairing_uri.dart';
import 'package:clowd_companion/features/servers/server_kind.dart';
import 'package:flutter_test/flutter_test.dart';

String link(Map<String, Object> params) {
  final parts = <String>[];
  params.forEach((k, v) {
    for (final value in v is List ? v : [v]) {
      parts.add('$k=${Uri.encodeQueryComponent('$value')}');
    }
  });
  return 'localllm://pair?${parts.join('&')}';
}

void main() {
  group('PairingInfo.parse - valid links', () {
    test('parses a full clowd link with URLs in preference order', () {
      final info = PairingInfo.parse(
        link({
          'v': 1,
          'kind': 'clowd',
          'name': "Dipankar's Desktop",
          'token': 'tok_abc123',
          'u': [
            'http://192.168.1.20:11435',
            'https://desktop.tail1234.ts.net',
            'http://100.101.102.103:11435',
          ],
        }),
      );
      expect(info.kind, ServerKind.clowd);
      expect(info.name, "Dipankar's Desktop");
      expect(info.token, 'tok_abc123');
      expect(info.urls, [
        'http://192.168.1.20:11435',
        'https://desktop.tail1234.ts.net',
        'http://100.101.102.103:11435',
      ]);
    });

    test('parses mullama kind and decodes percent-encoded name', () {
      final info = PairingInfo.parse(
        'localllm://pair?v=1&kind=mullama&name=Home%20Lab%20%F0%9F%A6%99'
        '&token=t&u=http%3A%2F%2F10.0.0.5%3A8080',
      );
      expect(info.kind, ServerKind.mullama);
      expect(info.name, 'Home Lab 🦙');
      expect(info.urls, ['http://10.0.0.5:8080']);
    });

    test('normalises trailing slashes and /v1, drops duplicates', () {
      final info = PairingInfo.parse(
        link({
          'v': 1,
          'kind': 'clowd',
          'token': 't',
          'u': [
            'http://192.168.1.2:11435/',
            'http://192.168.1.2:11435/v1',
            'http://192.168.1.2:11435/v1/',
            'https://box.tailnet.ts.net/api/v1',
          ],
        }),
      );
      expect(info.urls, [
        'http://192.168.1.2:11435',
        'https://box.tailnet.ts.net/api',
      ]);
    });

    test('name defaults to the first host when missing', () {
      final info = PairingInfo.parse(
        link({'v': 1, 'kind': 'clowd', 'token': 't', 'u': 'http://10.1.2.3:1'}),
      );
      expect(info.name, '10.1.2.3');
    });

    test('keeps a literal + in the token (opaque value)', () {
      final info = PairingInfo.parse(
        'localllm://pair?v=1&kind=clowd&token=ab+cd%2Fef%3D&u=http://h:1',
      );
      expect(info.token, 'ab+cd/ef=');
    });

    test('tolerates whitespace, quotes and surrounding text', () {
      final raw = link({
        'v': 1,
        'kind': 'clowd',
        'token': 't',
        'u': 'http://192.168.0.9:11435',
      });
      expect(PairingInfo.parse('  $raw \n').urls, ['http://192.168.0.9:11435']);
      expect(PairingInfo.parse('"$raw"').token, 't');
      expect(PairingInfo.parse('<$raw>').token, 't');
      expect(
        PairingInfo.parse('Pair your phone with this link: $raw. Thanks!').kind,
        ServerKind.clowd,
      );
    });

    test('scheme, host and kind are case-insensitive', () {
      final info = PairingInfo.parse(
        'LOCALLLM://Pair?v=1&kind=CLOWD&token=t&u=http://h:1',
      );
      expect(info.kind, ServerKind.clowd);
    });

    test('skips invalid u values when at least one is valid', () {
      final info = PairingInfo.parse(
        link({
          'v': 1,
          'kind': 'clowd',
          'token': 't',
          'u': ['ftp://nope', 'http://192.168.1.4:11435'],
        }),
      );
      expect(info.urls, ['http://192.168.1.4:11435']);
    });

    test('toString does not leak the token', () {
      final info = PairingInfo.parse(
        link({'v': 1, 'kind': 'clowd', 'token': 'secret', 'u': 'http://h:1'}),
      );
      expect(info.toString(), isNot(contains('secret')));
    });
  });

  group('PairingInfo.parse - rejected links', () {
    void expectRejected(
      String input, {
      String? contains,
      bool needsUpdate = false,
    }) {
      expect(
        () => PairingInfo.parse(input),
        throwsA(
          isA<PairingException>()
              .having((e) => e.needsAppUpdate, 'needsAppUpdate', needsUpdate)
              .having(
                (e) => e.message.toLowerCase(),
                'message',
                contains == null ? anything : contains_(contains),
              ),
        ),
      );
    }

    test('newer spec version asks the user to update the app', () {
      expectRejected(
        link({'v': 2, 'kind': 'clowd', 'token': 't', 'u': 'http://h:1'}),
        contains: 'update the app',
        needsUpdate: true,
      );
    });

    test('missing, non-numeric and zero versions', () {
      expectRejected(
        link({'kind': 'clowd', 'token': 't', 'u': 'http://h:1'}),
        contains: 'version',
      );
      expectRejected(
        link({'v': 'one', 'kind': 'clowd', 'token': 't', 'u': 'http://h:1'}),
        contains: 'version',
      );
      expectRejected(
        link({'v': 0, 'kind': 'clowd', 'token': 't', 'u': 'http://h:1'}),
        contains: 'version',
      );
    });

    test('missing or unsupported kind', () {
      expectRejected(
        link({'v': 1, 'token': 't', 'u': 'http://h:1'}),
        contains: 'kind of server',
      );
      expectRejected(
        link({'v': 1, 'kind': 'ollama', 'token': 't', 'u': 'http://h:1'}),
        contains: 'unsupported server type',
      );
    });

    test('missing or empty token', () {
      expectRejected(
        link({'v': 1, 'kind': 'clowd', 'u': 'http://h:1'}),
        contains: 'token',
      );
      expectRejected(
        'localllm://pair?v=1&kind=clowd&token=&u=http://h:1',
        contains: 'token',
      );
      expectRejected(
        'localllm://pair?v=1&kind=clowd&token=%20%20&u=http://h:1',
        contains: 'token',
      );
    });

    test('token with whitespace/control characters', () {
      expectRejected(
        'localllm://pair?v=1&kind=clowd&token=a%20b&u=http://h:1',
        contains: 'invalid characters',
      );
    });

    test('no u, or only unusable u values', () {
      expectRejected(
        link({'v': 1, 'kind': 'clowd', 'token': 't'}),
        contains: 'no server address',
      );
      expectRejected(
        link({
          'v': 1,
          'kind': 'clowd',
          'token': 't',
          'u': ['ftp://files', 'mailto:x@y'],
        }),
        contains: 'not a valid',
      );
    });

    test('not a pairing link at all', () {
      expectRejected('', contains: 'pairing link');
      expectRejected('hello world', contains: 'pairing link');
      expectRejected(
        'https://example.com/pair?v=1&kind=clowd&token=t&u=http://h:1',
        contains: 'pairing link',
      );
      expectRejected(
        'localllm://connect?v=1&kind=clowd&token=t&u=http://h:1',
        contains: 'pairing link',
      );
    });

    test('malformed percent-encoding does not crash', () {
      expect(
        () => PairingInfo.parse(
          'localllm://pair?v=1&kind=clowd&token=t&u=%E0%A4%A',
        ),
        throwsA(isA<PairingException>()),
      );
    });
  });

  group('normaliseBaseUrl', () {
    test('adds http:// when the scheme is missing', () {
      expect(normaliseBaseUrl('192.168.1.5:11435'), 'http://192.168.1.5:11435');
    });
    test('strips query and fragment', () {
      expect(normaliseBaseUrl('http://h:1/?a=b#c'), 'http://h:1');
    });
    test('rejects non-http schemes and empty hosts', () {
      expect(normaliseBaseUrl('ws://h:1'), isNull);
      expect(normaliseBaseUrl('http://'), isNull);
      expect(normaliseBaseUrl('   '), isNull);
    });
    test('keeps IPv6 literals bracketed', () {
      expect(
        normaliseBaseUrl('http://[fd7a:115c:a1e0::1]:11435/v1'),
        'http://[fd7a:115c:a1e0::1]:11435',
      );
    });
  });
}

// `contains` is shadowed by the helper's named parameter above.
Matcher contains_(Object expected) => contains(expected);
