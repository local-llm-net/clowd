import '../../core/api/llm_client.dart';
import 'chat_models.dart';

/// Rough character budget for the history we send (~12k tokens at ~4
/// chars/token), leaving the model room to answer. Local models commonly run
/// with 8k-32k contexts; the server truncates further if needed.
const int kDefaultHistoryCharBudget = 48000;

/// Builds the `messages` array for a request: optional system prompt, then
/// as much of the conversation as fits in [charBudget], dropping the
/// *oldest* turns first. The most recent user message is always kept.
///
/// Failed/empty assistant messages are skipped so a previous error does not
/// pollute the context.
List<ChatMessagePayload> buildRequestMessages({
  required String systemPrompt,
  required List<ChatMessage> history,
  int charBudget = kDefaultHistoryCharBudget,
}) {
  final usable = [
    for (final m in history)
      if (m.content.trim().isNotEmpty &&
          !(m.role == MessageRole.assistant && m.status == MessageStatus.error))
        m,
  ];
  final system = systemPrompt.trim();
  var remaining = charBudget - system.length;
  final kept = <ChatMessage>[];
  for (var i = usable.length - 1; i >= 0; i--) {
    final m = usable[i];
    if (kept.isNotEmpty && m.content.length > remaining) break;
    kept.add(m);
    remaining -= m.content.length;
  }
  // Don't start the window with an orphaned assistant reply.
  while (kept.length > 1 && kept.last.role == MessageRole.assistant) {
    kept.removeLast();
  }
  return [
    if (system.isNotEmpty) ChatMessagePayload('system', system),
    for (final m in kept.reversed)
      ChatMessagePayload(
        m.role == MessageRole.user ? 'user' : 'assistant',
        m.content,
      ),
  ];
}
