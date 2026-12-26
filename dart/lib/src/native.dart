/// The functions of goftar.h. Dart finds the library by the name of this file, which hook/build.dart gives it.
@DefaultAsset('package:goftar/src/native.dart')
library;

import 'dart:ffi';

import 'package:ffi/ffi.dart';

typedef Handle = Pointer<Void>;
typedef Result = Pointer<Void>;
typedef Progress = Int Function(Uint64 done, Uint64 total, Pointer<Void> context);

typedef Hear = Int Function(Result part, Pointer<Void> context);

@Native<Pointer<Utf8> Function()>(symbol: 'goftar_version')
external Pointer<Utf8> version();
@Native<Handle Function(Pointer<Utf8>, Pointer<Result>)>(symbol: 'goftar_open')
external Handle open(Pointer<Utf8> options, Pointer<Result> error);
@Native<Void Function(Handle)>(symbol: 'goftar_close')
external void close(Handle goftar);
@Native<Result Function(Handle, Pointer<Utf8>, Pointer<NativeFunction<Progress>>, Pointer<Void>)>(symbol: 'goftar_download')
external Result download(Handle goftar, Pointer<Utf8> request, Pointer<NativeFunction<Progress>> progress, Pointer<Void> context);
@Native<Result Function(Handle, Pointer<Utf8>)>(symbol: 'goftar_say')
external Result say(Handle goftar, Pointer<Utf8> request);
@Native<Result Function(Handle, Pointer<Utf8>, Pointer<NativeFunction<Hear>>, Pointer<Void>)>(symbol: 'goftar_stream')
external Result stream(Handle goftar, Pointer<Utf8> request, Pointer<NativeFunction<Hear>> hear, Pointer<Void> context);
@Native<Result Function(Handle, Pointer<Utf8>, Pointer<Float>, Size, Uint32)>(symbol: 'goftar_follow')
external Result follow(Handle goftar, Pointer<Utf8> request, Pointer<Float> sound, int count, int rate);
@Native<Result Function(Handle, Pointer<Utf8>, Pointer<Float>, Size, Uint32)>(symbol: 'goftar_transcribe')
external Result transcribe(Handle goftar, Pointer<Utf8> request, Pointer<Float> sound, int count, int rate);
@Native<Result Function(Handle, Pointer<Utf8>, Pointer<Float>, Size, Uint32)>(symbol: 'goftar_add_voice')
external Result addVoice(Handle goftar, Pointer<Utf8> request, Pointer<Float> clip, int count, int rate);
@Native<Result Function(Handle, Pointer<Utf8>)>(symbol: 'goftar_remove_voice')
external Result removeVoice(Handle goftar, Pointer<Utf8> request);
@Native<Result Function(Handle)>(symbol: 'goftar_voices')
external Result voices(Handle goftar);
@Native<Result Function(Pointer<Uint8>, Size)>(symbol: 'goftar_read_wav')
external Result readWav(Pointer<Uint8> bytes, int count);
@Native<Result Function(Pointer<Float>, Size)>(symbol: 'goftar_write_wav')
external Result writeWav(Pointer<Float> sound, int count);

@Native<Pointer<Utf8> Function(Result)>(symbol: 'goftar_result_error')
external Pointer<Utf8> resultError(Result result);
@Native<Pointer<Utf8> Function(Result)>(symbol: 'goftar_result_json')
external Pointer<Utf8> resultJson(Result result);
@Native<Pointer<Float> Function(Result)>(symbol: 'goftar_result_sound')
external Pointer<Float> resultSound(Result result);
@Native<Size Function(Result)>(symbol: 'goftar_result_count')
external int resultCount(Result result);
@Native<Pointer<Uint8> Function(Result)>(symbol: 'goftar_result_bytes')
external Pointer<Uint8> resultBytes(Result result);
@Native<Size Function(Result)>(symbol: 'goftar_result_size')
external int resultSize(Result result);
@Native<Void Function(Result)>(symbol: 'goftar_result_free')
external void resultFree(Result result);
