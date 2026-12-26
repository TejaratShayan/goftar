# Dart and Flutter

```yaml
dependencies:
  goftar:
    git: { url: https://github.com/TejaratShayan/goftar, path: dart, ref: v0.1.0 }
```

Dart 3.10 or newer (Flutter 3.38). The library for the system you build for is downloaded by the build and put into the app; there is nothing else to set up.

| Windows x64 | macOS arm64, Linux | Android arm64 | iOS, web |
|---|---|---|---|
| tried | built, not tried with speech | built, **not tried on a phone yet** | not supported yet |

```dart
import 'dart:io';
import 'package:goftar/goftar.dart';
import 'package:path_provider/path_provider.dart';

final folder = await getApplicationSupportDirectory(); // needed on phones; on a computer Goftar has a folder of its own
final goftar = Goftar(models: '${folder.path}/goftar');

await for (final (:done, :total) in goftar.download(languages: {Language.fa})) {
  setState(() => progress = done / total); // leaving the loop stops the download; the next one goes on
}

final speech = await goftar.say('سلام! حالت چطوره؟', const Wishes(mood: Mood.happy, takes: 3));
await File('${folder.path}/hello.wav').writeAsBytes(encodeWav(speech)); // play it with just_audio or audioplayers
```

Every call runs in an isolate, so the interface does not stop. Keep one `Goftar` for the whole app and `close()` it at the end.

```dart
final clip = decodeWav(await File('sara.wav').readAsBytes());
await goftar.addVoice('sara', clip);
final heard = await goftar.transcribe(Audio(samples, rate: 16000)); // Float32List, mono
final better = await goftar.follow('صبر کن<break time="1s"/> من هم میام.', clip);
```

While it is still being made, sentence by sentence, or with `check: false` within a third of a second ([what differs](reference.md#streams)):

```dart
await for (final part in goftar.stream(text, const Wishes(takes: 1))) {
  await play(part); // the next one is made meanwhile; leaving the loop stops the rest
}
```

[An app that reads a text aloud and lights up each word](../examples/flutter/lib/main.dart).

`speech.words` has the `Duration` of each word, to light it up while the sound plays.

**On phones:** the models need about 530 MB of storage and more than that of memory while they work. Download them over Wi-Fi, after asking. Android apps need `<uses-permission android:name="android.permission.INTERNET"/>` for the download.

**A library that you built yourself:**

```yaml
hooks:
  user_defines:
    goftar:
      library: path/to/libgoftar.so
```

[All wishes, tags and the report](reference.md)
