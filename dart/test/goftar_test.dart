import 'dart:io';
import 'dart:typed_data';

import 'package:goftar/goftar.dart';
import 'package:test/test.dart';

void main() {
  final models = Platform.environment['GOFTAR_MODELS'];
  Matcher tells(String message) => throwsA(isA<GoftarException>().having((e) => e.message, 'message', contains(message)));

  test('mistakes are told before anything is loaded', () async {
    final goftar = Goftar(models: Directory.systemTemp.createTempSync('goftar').path, offline: true);
    expect(goftarVersion, matches(r'^\d+\.\d+\.\d+$'));
    await expectLater(goftar.say('<foo>سلام'), tells('<foo> is not supported'));
    await expectLater(goftar.say('سلام'), tells('is missing in'));
    await expectLater(goftar.download().drain<void>(), tells('is missing in'));
    await expectLater(goftar.stream('سلام').first, tells('is missing in'));
    await expectLater(goftar.stream('سلام', const Wishes(check: false, pitch: 2)).first, tells('pitch needs whole'));
    goftar.close();
    goftar.close();
    await expectLater(goftar.say('سلام'), tells('closed'));
    expect(() => goftar.voices, tells('closed'));
  });

  test('a WAV file gives the same sound back', () {
    final sound = decodeWav(encodeWav(Sound(Float32List.fromList([0, 0.5, -0.5]))));
    expect(sound.samples[1], closeTo(0.5, 0.001));
    expect(() => decodeWav(Uint8List(3)), tells('not a WAV file'));
  });

  test('says, hears, copies a voice and follows a text', skip: models == null ? 'GOFTAR_MODELS is not set' : false, () async {
    final goftar = Goftar();
    addTearDown(goftar.close);
    final speech = await goftar.say('سلام! حالت چطوره؟', const Wishes(takes: 1));
    expect(speech.report.sound, isTrue);
    expect(speech.words, hasLength(3));
    const text = 'یه روز سرد بود. برف هم می‌اومد. همه خونه بودن.';
    final sentences = await goftar.stream(text, const Wishes(takes: 1)).toList();
    expect([for (final part in sentences) part.words.length], [4, 3, 3]);
    final live = await goftar.stream(text, const Wishes(check: false)).take(4).toList();
    expect(live, everyElement(predicate<Speech>((part) => part.samples.isNotEmpty)));
    await goftar.addVoice('copy', speech);
    expect(goftar.voices.where((voice) => voice.added).map((voice) => voice.name), ['copy']);
    final (copied, slow) = await (
      goftar.say('فردا می‌بینمت.', const Wishes(voice: 'copy', takes: 1)),
      goftar.follow('سلام! حالت چطوره؟', speech, const Wishes(speed: 0.8)),
    ).wait;
    expect((await goftar.transcribe(copied)).text, contains('فردا'));
    expect(slow.duration, greaterThan(speech.duration));
    goftar.removeVoice('copy');
    final last = await goftar.download(languages: {Language.fa}).last;
    expect(last.done, last.total);
    // Whoever stops listening stops the download.
    expect((await goftar.download().first).total, greaterThan(500000000));
  });
}
