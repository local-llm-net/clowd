/// Errors surfaced by [LlmClient]. [message] is always safe to show to users.
sealed class ApiException implements Exception {
  const ApiException(this.message);
  final String message;

  @override
  String toString() => '$runtimeType: $message';
}

/// 401/403: the token was rejected - the user needs to re-pair.
class UnauthorizedException extends ApiException {
  const UnauthorizedException()
    : super(
        'The server rejected this device\'s token. Re-pair to reconnect '
        '(scan the QR code again).',
      );
}

/// 503: the server is up but has no model loaded.
class NoModelLoadedException extends ApiException {
  NoModelLoadedException([String? detail])
    : super(
        detail == null || detail.isEmpty
            ? 'No model is loaded on the desktop. Load a model in Clowd/mullama and try again.'
            : 'No model is loaded on the desktop: $detail',
      );
}

/// Could not reach the server at all (DNS, refused, timeout, network down).
class ServerUnreachableException extends ApiException {
  const ServerUnreachableException([String? detail])
    : super(
        detail == null
            ? 'Can\'t reach your server. Check that your computer is on and '
                  'that you are on the same network or connected to Tailscale.'
            : 'Can\'t reach your server ($detail).',
      );
}

/// Any other HTTP error, or an error payload inside the stream.
class ServerErrorException extends ApiException {
  const ServerErrorException(super.message, {this.statusCode});
  final int? statusCode;
}

/// The server answered with something we could not understand.
class ProtocolException extends ApiException {
  const ProtocolException(super.message);
}
