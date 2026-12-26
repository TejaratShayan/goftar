/// Reads a text aloud, sentence by sentence, and lights up the word that is being said.
///
/// `flutter create --platforms windows,android .` in this folder adds what your system needs; then `flutter run`.
library;

import 'dart:async';

import 'package:audioplayers/audioplayers.dart';
import 'package:flutter/material.dart';
import 'package:goftar/goftar.dart';
import 'package:path_provider/path_provider.dart';

void main() => runApp(
  MaterialApp(
    title: 'گفتار',
    theme: ThemeData(colorSchemeSeed: Colors.teal),
    home: const Directionality(textDirection: TextDirection.rtl, child: Reader()),
  ),
);

class Reader extends StatefulWidget {
  const Reader({super.key});
  @override
  State<Reader> createState() => _ReaderState();
}

class _ReaderState extends State<Reader> {
  final _text = TextEditingController(text: 'یکی بود، یکی نبود. یه روباه کوچولو توی جنگل زندگی می‌کرد. اسمش فندق بود.');
  final _player = AudioPlayer();
  Goftar? _goftar;
  String _state = '';
  double? _progress;
  bool _reading = false;

  /// The sentence that is being said, and which word of it.
  Speech? _said;
  int _word = -1;

  @override
  void dispose() {
    _reading = false;
    _goftar?.close();
    unawaited(_player.dispose());
    _text.dispose();
    super.dispose();
  }

  void _show(void Function() change) {
    if (mounted) setState(change);
  }

  Future<Goftar> _open() async {
    if (_goftar case final goftar?) return goftar;
    final folder = await getApplicationSupportDirectory();
    final goftar = _goftar = Goftar(models: '${folder.path}/goftar');
    await for (final (:done, :total) in goftar.download(languages: {Language.fa})) {
      _show(() {
        _state = 'دانلود مدل‌ها، فقط بار اول';
        _progress = done / total;
      });
    }
    return goftar;
  }

  Future<void> _read() async {
    _show(() => _reading = true);
    try {
      final goftar = await _open();
      _show(() {
        _state = 'ساختن صدا…';
        _progress = null;
      });
      // The next sentence is made while this one is played.
      await for (final part in goftar.stream(_text.text, const Wishes(teller: true, takes: 1))) {
        if (!_reading) break;
        _show(() => _state = '');
        await _play(part);
      }
    } on GoftarException catch (error) {
      _show(() => _state = error.message);
    } finally {
      _show(() {
        _reading = false;
        _said = null;
        if (_progress != null) _progress = null;
      });
    }
  }

  Future<void> _play(Speech part) async {
    _show(() => _said = part);
    final place = _player.onPositionChanged.listen(
      (now) => _show(() => _word = part.words.lastIndexWhere((word) => word.start <= now)),
    );
    final over = Future.any([
      _player.onPlayerComplete.first,
      _player.onPlayerStateChanged.firstWhere((s) => s == PlayerState.stopped),
    ]);
    await _player.play(BytesSource(encodeWav(part), mimeType: 'audio/wav'));
    await over;
    await place.cancel();
  }

  Future<void> _stop() async {
    _reading = false;
    await _player.stop();
  }

  @override
  Widget build(BuildContext context) {
    final colors = Theme.of(context).colorScheme;
    return Scaffold(
      appBar: AppBar(title: const Text('گفتار')),
      body: ListView(
        padding: const EdgeInsets.all(16),
        children: [
          TextField(
            controller: _text,
            minLines: 4,
            maxLines: 10,
            enabled: !_reading,
            decoration: const InputDecoration(labelText: 'متن'),
          ),
          const SizedBox(height: 16),
          FilledButton.icon(
            onPressed: _reading ? _stop : _read,
            icon: Icon(_reading ? Icons.stop : Icons.play_arrow),
            label: Text(_reading ? 'بس است' : 'بخوان'),
          ),
          if (_state.isNotEmpty) ...[
            Padding(padding: const EdgeInsets.symmetric(vertical: 8), child: Text(_state)),
            if (_reading) LinearProgressIndicator(value: _progress),
          ],
          const SizedBox(height: 24),
          if (_said case final said?)
            Text.rich(
              TextSpan(
                children: [
                  for (final (i, word) in said.words.indexed)
                    TextSpan(
                      text: '${word.text} ',
                      style: TextStyle(color: i == _word ? colors.primary : colors.onSurface),
                    ),
                ],
              ),
              style: Theme.of(context).textTheme.headlineSmall,
            ),
        ],
      ),
    );
  }
}
