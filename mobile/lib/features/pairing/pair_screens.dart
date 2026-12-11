import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:mobile_scanner/mobile_scanner.dart';

import '../servers/server_kind.dart';
import 'discovery.dart';
import 'pairing_uri.dart';

/// QR scanning is available on phones only (mobile_scanner has no Linux
/// backend; desktop testers paste the link instead).
bool get qrScanSupported => !kIsWeb && (Platform.isAndroid || Platform.isIOS);

/// Full-screen QR scanner. Pops with a [PairingInfo] when a valid pairing
/// code is seen.
class ScanQrScreen extends StatefulWidget {
  const ScanQrScreen({super.key});

  @override
  State<ScanQrScreen> createState() => _ScanQrScreenState();
}

class _ScanQrScreenState extends State<ScanQrScreen> {
  final _controller = MobileScannerController(
    formats: const [BarcodeFormat.qrCode],
    detectionSpeed: DetectionSpeed.noDuplicates,
  );
  String? _error;
  bool _done = false;

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  void _onDetect(BarcodeCapture capture) {
    if (_done) return;
    for (final code in capture.barcodes) {
      final raw = code.rawValue;
      if (raw == null) continue;
      try {
        final info = PairingInfo.parse(raw);
        _done = true;
        HapticFeedback.mediumImpact();
        Navigator.pop(context, info);
        return;
      } on PairingException catch (e) {
        setState(() => _error = e.message);
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      backgroundColor: Colors.black,
      appBar: AppBar(
        title: const Text('Scan pairing code'),
        backgroundColor: Colors.black,
        foregroundColor: Colors.white,
      ),
      body: Stack(
        fit: StackFit.expand,
        children: [
          MobileScanner(
            controller: _controller,
            onDetect: _onDetect,
            errorBuilder: (context, error) => Center(
              child: Padding(
                padding: const EdgeInsets.all(32),
                child: Text(
                  error.errorCode == MobileScannerErrorCode.permissionDenied
                      ? 'Camera access was denied. Allow camera access in '
                            'Settings, or go back and paste the pairing link.'
                      : 'The camera is unavailable (${error.errorCode.name}). '
                            'Go back and paste the pairing link instead.',
                  style: const TextStyle(color: Colors.white),
                  textAlign: TextAlign.center,
                ),
              ),
            ),
          ),
          Center(
            child: Container(
              width: 240,
              height: 240,
              decoration: BoxDecoration(
                border: Border.all(color: Colors.white70, width: 3),
                borderRadius: BorderRadius.circular(24),
              ),
            ),
          ),
          Positioned(
            left: 24,
            right: 24,
            bottom: 48,
            child: Text(
              _error ?? 'Point the camera at the pairing QR code shown by Clowd or mullama on your computer.',
              textAlign: TextAlign.center,
              style: TextStyle(
                color: _error == null ? Colors.white : Colors.orangeAccent,
                fontSize: 15,
              ),
            ),
          ),
        ],
      ),
    );
  }
}

/// Dialog to paste a `localllm://pair?...` link. Pops with [PairingInfo].
class PasteLinkDialog extends StatefulWidget {
  const PasteLinkDialog({super.key});

  @override
  State<PasteLinkDialog> createState() => _PasteLinkDialogState();
}

class _PasteLinkDialogState extends State<PasteLinkDialog> {
  final _controller = TextEditingController();
  String? _error;

  @override
  void initState() {
    super.initState();
    _prefillFromClipboard();
  }

  Future<void> _prefillFromClipboard() async {
    try {
      final data = await Clipboard.getData(Clipboard.kTextPlain);
      final text = data?.text ?? '';
      if (mounted &&
          _controller.text.isEmpty &&
          text.toLowerCase().contains('localllm://')) {
        _controller.text = text.trim();
      }
    } catch (_) {}
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  void _submit() {
    try {
      Navigator.pop(context, PairingInfo.parse(_controller.text));
    } on PairingException catch (e) {
      setState(() => _error = e.message);
    }
  }

  @override
  Widget build(BuildContext context) {
    return AlertDialog(
      title: const Text('Paste pairing link'),
      content: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          const Text(
            'Copy the pairing link from Clowd (Settings → Remote access) or '
            'from “mullama remote pair” and paste it here. It starts with '
            'localllm://pair.',
          ),
          const SizedBox(height: 16),
          TextField(
            key: const Key('pasteLinkField'),
            controller: _controller,
            autofocus: true,
            minLines: 2,
            maxLines: 5,
            decoration: InputDecoration(
              hintText: 'localllm://pair?v=1&…',
              errorText: _error,
              errorMaxLines: 4,
            ),
            onSubmitted: (_) => _submit(),
          ),
        ],
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(context),
          child: const Text('Cancel'),
        ),
        FilledButton(
          key: const Key('pasteLinkContinue'),
          onPressed: _submit,
          child: const Text('Continue'),
        ),
      ],
    );
  }
}

/// Manual pairing: server URL + token. Also used for a server found via
/// mDNS (URL and name pre-filled; the token is never advertised).
class ManualEntryScreen extends StatefulWidget {
  const ManualEntryScreen({super.key, this.discovered});
  final DiscoveredServer? discovered;

  @override
  State<ManualEntryScreen> createState() => _ManualEntryScreenState();
}

class _ManualEntryScreenState extends State<ManualEntryScreen> {
  final _formKey = GlobalKey<FormState>();
  late final _url = TextEditingController(text: widget.discovered?.baseUrl);
  late final _name = TextEditingController(text: widget.discovered?.name);
  final _token = TextEditingController();
  bool _obscure = true;

  @override
  void dispose() {
    _url.dispose();
    _name.dispose();
    _token.dispose();
    super.dispose();
  }

  void _submit() {
    if (!_formKey.currentState!.validate()) return;
    final token = _token.text.trim();
    // A full pairing link pasted into the token box is fine too.
    if (token.toLowerCase().startsWith('localllm://')) {
      try {
        Navigator.pop(context, PairingInfo.parse(token));
      } on PairingException catch (e) {
        ScaffoldMessenger.of(context)
            .showSnackBar(SnackBar(content: Text(e.message)));
      }
      return;
    }
    final url = normaliseBaseUrl(_url.text)!;
    final name = _name.text.trim();
    Navigator.pop(
      context,
      PairingInfo(
        kind: widget.discovered?.kind ?? ServerKind.unknown,
        name: name.isEmpty ? Uri.parse(url).host : name,
        token: token,
        urls: [url],
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final discovered = widget.discovered;
    return Scaffold(
      appBar: AppBar(
        title: Text(
          discovered == null ? 'Enter manually' : 'Pair ${discovered.name}',
        ),
      ),
      body: Form(
        key: _formKey,
        child: ListView(
          padding: const EdgeInsets.all(20),
          children: [
            Text(
              discovered == null
                  ? 'Enter the address of your Clowd or mullama server and the '
                        'access token shown on its pairing screen.'
                  : 'Found on your network. For security the access token is '
                        'never broadcast — copy it from the pairing screen on '
                        'your computer, or paste the whole pairing link.',
              style: theme.textTheme.bodyMedium?.copyWith(
                color: theme.colorScheme.onSurfaceVariant,
              ),
            ),
            const SizedBox(height: 20),
            TextFormField(
              key: const Key('manualUrl'),
              controller: _url,
              keyboardType: TextInputType.url,
              autocorrect: false,
              decoration: const InputDecoration(
                labelText: 'Server URL',
                hintText: 'http://192.168.1.20:11435',
                prefixIcon: Icon(Icons.link_rounded),
              ),
              validator: (v) => normaliseBaseUrl(v ?? '') == null
                  ? 'Enter an http:// or https:// address'
                  : null,
            ),
            const SizedBox(height: 14),
            TextFormField(
              key: const Key('manualToken'),
              controller: _token,
              obscureText: _obscure,
              autocorrect: false,
              enableSuggestions: false,
              decoration: InputDecoration(
                labelText: 'Access token',
                prefixIcon: const Icon(Icons.key_rounded),
                suffixIcon: IconButton(
                  tooltip: _obscure ? 'Show token' : 'Hide token',
                  icon: Icon(
                    _obscure
                        ? Icons.visibility_rounded
                        : Icons.visibility_off_rounded,
                  ),
                  onPressed: () => setState(() => _obscure = !_obscure),
                ),
              ),
              validator: (v) =>
                  (v ?? '').trim().isEmpty ? 'The token is required' : null,
            ),
            const SizedBox(height: 14),
            TextFormField(
              controller: _name,
              decoration: const InputDecoration(
                labelText: 'Name (optional)',
                hintText: 'My desktop',
                prefixIcon: Icon(Icons.label_outline_rounded),
              ),
            ),
            const SizedBox(height: 24),
            FilledButton.icon(
              key: const Key('manualContinue'),
              onPressed: _submit,
              icon: const Icon(Icons.link_rounded),
              label: const Text('Continue'),
            ),
          ],
        ),
      ),
    );
  }
}
