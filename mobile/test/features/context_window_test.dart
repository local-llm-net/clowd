import 'package:clowd_companion/features/chat/chat_models.dart';
import 'package:clowd_companion/features/chat/context_window.dart';
import 'package:flutter_test/flutter_test.dart';

ChatMessage msg(
  MessageRole role,
  String content, {
  MessageStatus status = MessageStatus.done,
}) => ChatMessage(
  id: content,
  role: role,
  content: content,
  createdAt: DateTime(2026),
  status: status,
);

void main() {
  test('includes the system prompt first, then the whole short history', () {
    final out = buildRequestMessages(
      systemPrompt: '  Be brief.  ',
      history: [
        msg(MessageRole.user, 'q1'),
        msg(MessageRole.assistant, 'a1'),
        msg(MessageRole.user, 'q2'),
      ],
    );
    expect(out.map((m) => '${m.role}:${m.content}'), [
      'system:Be brief.',
      'user:q1',
      'assistant:a1',
      'user:q2',
    ]);
  });

  test('omits an empty system prompt', () {
    final out = buildRequestMessages(
      systemPrompt: '   ',
      history: [msg(MessageRole.user, 'hi')],
    );
    expect(out.single.role, 'user');
  });

  test('drops the oldest turns when over budget', () {
    final long = 'x' * 40;
    final out = buildRequestMessages(
      systemPrompt: '',
      charBudget: 100,
      history: [
        msg(MessageRole.user, 'old-$long'),
        msg(MessageRole.assistant, 'old-reply-$long'),
        msg(MessageRole.user, 'new-$long'),
      ],
    );
    expect(out.length, 1);
    expect(out.single.content, startsWith('new-'));
  });

  test('never drops the latest user message, even if it alone is too long', () {
    final out = buildRequestMessages(
      systemPrompt: '',
      charBudget: 10,
      history: [
        msg(MessageRole.user, 'short'),
        msg(MessageRole.user, 'y' * 500),
      ],
    );
    expect(out.single.content.length, 500);
  });

  test('does not start the window with an orphaned assistant reply', () {
    final out = buildRequestMessages(
      systemPrompt: '',
      charBudget: 30,
      history: [
        msg(MessageRole.user, 'aaaaaaaaaaaaaaaaaaaa'),
        msg(MessageRole.assistant, 'bbbbbbbbbb'),
        msg(MessageRole.user, 'cccccccccc'),
      ],
    );
    expect(out.map((m) => m.role), ['user']);
  });

  test('skips failed and empty assistant messages', () {
    final out = buildRequestMessages(
      systemPrompt: '',
      history: [
        msg(MessageRole.user, 'q'),
        msg(MessageRole.assistant, 'half', status: MessageStatus.error),
        msg(MessageRole.assistant, '  '),
        msg(MessageRole.user, 'q again'),
      ],
    );
    expect(out.map((m) => m.content), ['q', 'q again']);
  });

  test('conversation JSON round-trip; streaming persists as stopped', () {
    final c = Conversation(
      id: 'c1',
      title: 'T',
      serverId: 's1',
      model: 'm',
      systemPrompt: 'sys',
      temperature: 0.3,
      createdAt: DateTime.utc(2026, 1, 2),
      updatedAt: DateTime.utc(2026, 1, 3),
      messages: [
        msg(MessageRole.user, 'q'),
        msg(MessageRole.assistant, 'partial', status: MessageStatus.streaming),
      ],
    );
    final back = Conversation.fromJson(c.toJson())!;
    expect(back.title, 'T');
    expect(back.temperature, 0.3);
    expect(back.systemPrompt, 'sys');
    expect(back.messages.last.status, MessageStatus.stopped);
    expect(back.messages.first.content, 'q');
  });

  test('titleFromMessage trims and shortens', () {
    expect(titleFromMessage('  hello\n world '), 'hello world');
    expect(titleFromMessage('a' * 100).length, 48);
    expect(titleFromMessage('   '), Conversation.untitled);
  });
}
