/// Persian and English text to speech and speech to text with full control, on the device itself.
///
/// ```dart
/// final goftar = Goftar();
/// final speech = await goftar.say('سلام! حالت چطوره؟', const Wishes(mood: Mood.happy));
/// await File('hello.wav').writeAsBytes(encodeWav(speech));
/// goftar.close();
/// ```
library;

import 'dart:convert';
import 'dart:ffi';
import 'dart:isolate';
import 'dart:typed_data';

import 'package:ffi/ffi.dart';

import 'src/native.dart' as native;
import 'src/types.dart';

export 'src/types.dart';

typedef _Answer = ({Object? told, Float32List sound, Uint8List bytes});

/// Copies what a call gave back, and frees it.
_Answer _take(native.Result result) {
  try {
    final error = native.resultError(result);
    if (error != nullptr) throw GoftarException(error.toDartString());
    final (count, size) = (native.resultCount(result), native.resultSize(result));
    return (
      told: jsonDecode(native.resultJson(result).toDartString()),
      sound: count == 0 ? Float32List(0) : Float32List.fromList(native.resultSound(result).asTypedList(count)),
      bytes: size == 0 ? Uint8List(0) : Uint8List.fromList(native.resultBytes(result).asTypedList(size)),
    );
  } finally {
    native.resultFree(result);
  }
}

String get goftarVersion => native.version().toDartString();

/// A sound of Goftar as a WAV file of 16 bits.
Uint8List encodeWav(Sound sound) =>
    using((arena) => _take(native.writeWav(_lend(arena, sound.samples), sound.samples.length)).bytes);

/// Reads a WAV file of any rate and any number of channels.
Sound decodeWav(Uint8List file) => using((arena) {
  final bytes = arena<Uint8>(file.length + 1)..asTypedList(file.length).setAll(0, file);
  return Sound(_take(native.readWav(bytes, file.length)).sound);
});

Pointer<Float> _lend(Arena arena, Float32List samples) =>
    arena<Float>(samples.length + 1)..asTypedList(samples.length).setAll(0, samples);

typedef _Hearing = native.Result Function(Pointer<Void>, Pointer<Utf8>, Pointer<Float>, int, int);

/// Opens the models when they are first needed, and downloads them (about 560 MB) when they are not there.
///
/// Calls run in isolates of their own, so the interface goes on meanwhile. They may overlap; one sentence is made at a time.
class Goftar {
  /// [models] is the folder of the models. On a computer it is `~/.goftar/models` by default; on a phone give a folder of the app, such as
  /// `getApplicationSupportDirectory()` of path_provider. With [offline] a missing file is an error.
  Goftar({String? models, bool offline = false}) : _handle = _open({'models': models, 'offline': offline});

  static int _open(Map<String, Object?> options) => using((arena) {
    final error = arena<native.Result>()..value = nullptr;
    final handle = native.open(jsonEncode(options).toNativeUtf8(allocator: arena), error);
    if (handle == nullptr) _take(error.value);
    return handle.address;
  });

  final int _handle;
  int _running = 0;
  bool _closed = false;

  /// Frees the models, as soon as nothing is running.
  void close() {
    if (_closed) return;
    _closed = true;
    _free();
  }

  void _free() {
    if (_closed && _running == 0) native.close(Pointer.fromAddress(_handle));
  }

  Future<T> _keep<T>(Future<T> Function(int handle) run) async {
    if (_closed) throw const GoftarException('Goftar is closed');
    _running++;
    try {
      return await run(_handle);
    } finally {
      _running--;
      _free();
    }
  }

  /// Says a text.
  Future<Speech> say(String text, [Wishes wishes = const Wishes()]) =>
      _keep((handle) => _speech(handle, jsonEncode(wishes.toRequest(text))));

  // The functions below are static, so that nothing but what they need is sent to the isolate.
  static Future<Speech> _speech(int handle, String request) => Isolate.run(
    () => using((arena) => _spoken(_take(native.say(Pointer.fromAddress(handle), request.toNativeUtf8(allocator: arena))))),
  );

  static Speech _spoken(_Answer answer) {
    final told = answer.told! as Map<String, Object?>;
    return Speech(answer.sound, Word.list(told['words']), Report.fromJson(told['report']! as Map<String, Object?>));
  }

  static Future<_Answer> _hear(_Hearing call, int handle, Map<String, Object?> asked, Audio audio) {
    final (request, samples, rate) = (jsonEncode(asked), audio.samples, audio.rate);
    return Isolate.run(
      () => using(
        (arena) => _take(
          call(Pointer.fromAddress(handle), request.toNativeUtf8(allocator: arena), _lend(arena, samples), samples.length, rate),
        ),
      ),
    );
  }

  /// Makes a recording, or the sound of another model, follow its text: rests, drawn-out words, tags, pitch and level.
  Future<Speech> follow(String text, Audio audio, [Wishes wishes = const Wishes()]) =>
      _keep((handle) async => _spoken(await _hear(native.follow, handle, wishes.toRequest(text), audio)));

  /// Writes down what is said, and when each word is said. Long recordings are fine.
  Future<Transcript> transcribe(Audio audio, {Language language = Language.fa}) => _keep((handle) async {
    final told = (await _hear(native.transcribe, handle, {'language': language.name}, audio)).told! as Map<String, Object?>;
    return Transcript(told['text']! as String, Word.list(told['words']));
  });

  /// Makes a voice of 3 to 5 seconds of clean speech of one person. Ask people before you copy their voice.
  Future<void> addVoice(String name, Audio clip, {Mood mood = Mood.neutral}) =>
      _keep((handle) => _hear(native.addVoice, handle, {'name': name, 'mood': mood.name}, clip));

  void removeVoice(String name) {
    if (_closed) throw const GoftarException('Goftar is closed');
    using(
      (arena) =>
          _take(native.removeVoice(Pointer.fromAddress(_handle), jsonEncode({'name': name}).toNativeUtf8(allocator: arena))),
    );
  }

  List<Voice> get voices {
    if (_closed) throw const GoftarException('Goftar is closed');
    return [
      for (final voice
          in (_take(native.voices(Pointer.fromAddress(_handle))).told! as List<Object?>).cast<Map<String, Object?>>())
        Voice(voice['name']! as String, [
          for (final mood in voice['moods']! as List<Object?>) Mood.values.byName(mood! as String),
        ], added: voice['added']! as bool),
    ];
  }

  /// Gets the model files for these languages now. The stream tells how many bytes of how many are there; who stops listening stops the
  /// download, and the next one goes on where it was.
  Stream<({int done, int total})> download({Set<Language> languages = const {Language.fa, Language.en}}) {
    final request = jsonEncode({
      'languages': [for (final language in languages) language.name],
    });
    return _parts((handle, goesOn, tell) => _download(handle, request, goesOn, tell));
  }

  /// Says a text part by part, so that it can be played while the rest is being made.
  ///
  /// A part is a sentence with the rest behind it, and the times of its words count from its start. With [Wishes.check] false the parts are
  /// what the model has just made, a fraction of a second each. Mistakes in the text are told before the first part. Who stops listening
  /// stops the speech.
  Stream<Speech> stream(String text, [Wishes wishes = const Wishes()]) {
    final request = jsonEncode(wishes.toRequest(text));
    return _parts((handle, goesOn, tell) => _stream(handle, request, goesOn, tell));
  }

  /// What a call sends to a port while it runs. The number at the address becomes 0 when nobody listens any more.
  Stream<T> _parts<T>(Future<void> Function(int handle, int goesOn, SendPort tell) run) async* {
    final goesOn = calloc<Int32>()..value = 1;
    final port = ReceivePort();
    final (address, tell) = (goesOn.address, port.sendPort);
    final over = _keep((handle) => run(handle, address, tell)).whenComplete(port.close);
    // An error is thrown below, after the last message.
    over.ignore();
    try {
      await for (final message in port) {
        yield message as T;
      }
      await over;
    } finally {
      goesOn.value = 0;
      await over.then((_) {}, onError: (_) {});
      calloc.free(goesOn);
    }
  }

  static Future<void> _stream(int handle, String request, int goesOn, SendPort tell) => Isolate.run(() {
    final goes = Pointer<Int32>.fromAddress(goesOn);
    final callback = NativeCallable<native.Hear>.isolateLocal((native.Result part, Pointer<Void> _) {
      tell.send(_spoken(_take(part)));
      return goes.value;
    }, exceptionalReturn: 0);
    try {
      using(
        (arena) => _take(
          native.stream(Pointer.fromAddress(handle), request.toNativeUtf8(allocator: arena), callback.nativeFunction, nullptr),
        ),
      );
    } finally {
      callback.close();
    }
  });

  static Future<void> _download(int handle, String request, int goesOn, SendPort tell) => Isolate.run(() {
    final goes = Pointer<Int32>.fromAddress(goesOn);
    final callback = NativeCallable<native.Progress>.isolateLocal((int done, int total, Pointer<Void> _) {
      tell.send((done: done, total: total));
      return goes.value;
    }, exceptionalReturn: 0);
    try {
      using(
        (arena) => _take(
          native.download(Pointer.fromAddress(handle), request.toNativeUtf8(allocator: arena), callback.nativeFunction, nullptr),
        ),
      );
    } finally {
      callback.close();
    }
  });
}
