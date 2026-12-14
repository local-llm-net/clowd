enum MessageRole { user, assistant }

enum MessageStatus { done, streaming, error, stopped }

class ChatMessage {
  const ChatMessage({
    required this.id,
    required this.role,
    required this.content,
    required this.createdAt,
    this.status = MessageStatus.done,
    this.error,
    this.model,
  });

  final String id;
  final MessageRole role;
  final String content;
  final DateTime createdAt;
  final MessageStatus status;

  /// User-facing error text when [status] is [MessageStatus.error].
  final String? error;

  /// Model that produced an assistant message.
  final String? model;

  ChatMessage copyWith({
    String? content,
    MessageStatus? status,
    String? error,
    bool clearError = false,
    String? model,
  }) => ChatMessage(
    id: id,
    role: role,
    content: content ?? this.content,
    createdAt: createdAt,
    status: status ?? this.status,
    error: clearError ? null : (error ?? this.error),
    model: model ?? this.model,
  );

  Map<String, dynamic> toJson() => {
    'id': id,
    'role': role.name,
    'content': content,
    'createdAt': createdAt.toIso8601String(),
    // A reply that was mid-stream when the app died is persisted as stopped.
    'status':
        (status == MessageStatus.streaming ? MessageStatus.stopped : status)
            .name,
    'error': ?error,
    'model': ?model,
  };

  static ChatMessage? fromJson(Object? json) {
    if (json is! Map<String, dynamic>) return null;
    final role = MessageRole.values.asNameMap()[json['role']];
    if (role == null || json['id'] is! String) return null;
    return ChatMessage(
      id: json['id'] as String,
      role: role,
      content: json['content'] as String? ?? '',
      createdAt:
          DateTime.tryParse(json['createdAt'] as String? ?? '') ??
          DateTime.now(),
      status:
          MessageStatus.values.asNameMap()[json['status']] ??
          MessageStatus.done,
      error: json['error'] as String?,
      model: json['model'] as String?,
    );
  }
}

const double kDefaultTemperature = 0.7;

class Conversation {
  const Conversation({
    required this.id,
    required this.title,
    required this.serverId,
    required this.createdAt,
    required this.updatedAt,
    this.model,
    this.systemPrompt = '',
    this.temperature = kDefaultTemperature,
    this.messages = const [],
  });

  final String id;
  final String title;
  final String serverId;
  final String? model;
  final String systemPrompt;
  final double temperature;
  final DateTime createdAt;
  final DateTime updatedAt;
  final List<ChatMessage> messages;

  static const untitled = 'New chat';

  Conversation copyWith({
    String? title,
    String? serverId,
    String? model,
    String? systemPrompt,
    double? temperature,
    DateTime? updatedAt,
    List<ChatMessage>? messages,
  }) => Conversation(
    id: id,
    title: title ?? this.title,
    serverId: serverId ?? this.serverId,
    model: model ?? this.model,
    systemPrompt: systemPrompt ?? this.systemPrompt,
    temperature: temperature ?? this.temperature,
    createdAt: createdAt,
    updatedAt: updatedAt ?? this.updatedAt,
    messages: messages ?? this.messages,
  );

  String get preview {
    for (final m in messages.reversed) {
      if (m.content.trim().isNotEmpty) {
        return m.content.trim().replaceAll(RegExp(r'\s+'), ' ');
      }
    }
    return '';
  }

  Map<String, dynamic> toJson() => {
    'id': id,
    'title': title,
    'serverId': serverId,
    'model': ?model,
    'systemPrompt': systemPrompt,
    'temperature': temperature,
    'createdAt': createdAt.toIso8601String(),
    'updatedAt': updatedAt.toIso8601String(),
    'messages': [for (final m in messages) m.toJson()],
  };

  static Conversation? fromJson(Object? json) {
    if (json is! Map<String, dynamic>) return null;
    if (json['id'] is! String || json['serverId'] is! String) return null;
    final now = DateTime.now();
    return Conversation(
      id: json['id'] as String,
      title: json['title'] as String? ?? untitled,
      serverId: json['serverId'] as String,
      model: json['model'] as String?,
      systemPrompt: json['systemPrompt'] as String? ?? '',
      temperature:
          (json['temperature'] as num?)?.toDouble() ?? kDefaultTemperature,
      createdAt: DateTime.tryParse(json['createdAt'] as String? ?? '') ?? now,
      updatedAt: DateTime.tryParse(json['updatedAt'] as String? ?? '') ?? now,
      messages: [
        for (final m in (json['messages'] as List?) ?? const [])
          ?ChatMessage.fromJson(m),
      ],
    );
  }
}

/// Short title from the first user message.
String titleFromMessage(String text) {
  final oneLine = text.trim().replaceAll(RegExp(r'\s+'), ' ');
  if (oneLine.isEmpty) return Conversation.untitled;
  return oneLine.length <= 48 ? oneLine : '${oneLine.substring(0, 47)}…';
}
