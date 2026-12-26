import 'dart:typed_data';

/// Samples a second of every sound that Goftar gives back.
const rate = 24000;

enum Language { fa, en }

enum Mood { neutral, happy, excited, angry, afraid, sad, soft }

class GoftarException implements Exception {
  const GoftarException(this.message);
  final String message;
  @override
  String toString() => 'GoftarException: $message';
}

/// Everything that can be asked of speech; docs/reference.md tells more.
class Wishes {
  const Wishes({
    this.voice,
    this.language = Language.fa,
    this.mood = Mood.neutral,
    this.teller = false,
    this.rests = 1,
    this.speed,
    this.wordsPerMinute,
    this.pitch = 0,
    this.loudness = -18,
    this.takes = 2,
    this.seed = 1,
    this.pronunciations = const {},
    this.markup = true,
    this.check = true,
  });

  final String? voice;
  final Language language;
  final Mood mood;

  /// A narrator rests longer than a character.
  final bool teller;

  /// How much of a natural rest is made: 0 none, 1 natural, 1.4 deliberate.
  final double rests;

  /// 1 is as the model says it, 0.8 slower.
  final double? speed;

  /// The fastest reading that is accepted; a faster one is slowed down, by a third at most.
  final double? wordsPerMinute;

  /// Semitones, by the same person.
  final double pitch;

  /// LUFS; null leaves the level alone.
  final double? loudness;

  /// How many good takes are compared. More is better and slower.
  final int takes;
  final int seed;

  /// Other spellings, or sounds in IPA: `{'کدوی': '/kæduje/'}`.
  final Map<String, String> pronunciations;

  /// Whether tags such as `<break time="500ms"/>` are commands.
  final bool markup;

  /// Whether takes are checked by the recogniser. Without it no rest and no tag can be placed.
  final bool check;

  Map<String, Object?> toRequest(String text) => {
    'text': text,
    'voice': voice,
    'language': language.name,
    'mood': mood.name,
    'teller': teller,
    'rests': rests,
    'speed': speed,
    'words_per_minute': wordsPerMinute,
    'pitch': pitch,
    'loudness': loudness,
    'takes': takes,
    'seed': seed,
    'pronunciations': [
      for (final MapEntry(:key, :value) in pronunciations.entries) {'word': key, 'use': value},
    ],
    'markup': markup,
    'check': check,
  };
}

/// Mono samples from -1 to 1 with their rate.
class Audio {
  const Audio(this.samples, {required this.rate});
  final Float32List samples;
  final int rate;
}

/// A sound that Goftar gave back.
class Sound extends Audio {
  const Sound(super.samples) : super(rate: 24000);
  Duration get duration => Duration(microseconds: samples.length * Duration.microsecondsPerSecond ~/ rate);
}

/// A word and when it is said.
class Word {
  const Word(this.text, this.start, this.end);
  Word.fromJson(Map<String, Object?> json) : this(json['text']! as String, _time(json['start']), _time(json['end']));
  final String text;
  final Duration start, end;

  static Duration _time(Object? seconds) => Duration(microseconds: ((seconds! as num) * Duration.microsecondsPerSecond).round());
  static List<Word> list(Object? json) => [
    for (final word in json! as List<Object?>) Word.fromJson(word! as Map<String, Object?>),
  ];
}

class Speech extends Sound {
  const Speech(super.samples, this.words, this.report);
  final List<Word> words;
  final Report report;
}

class Transcript {
  const Transcript(this.text, this.words);
  final String text;
  final List<Word> words;
}

class Voice {
  const Voice(this.name, this.moods, {required this.added});
  final String name;

  /// The moods for which it has a clip of its own.
  final List<Mood> moods;
  final bool added;
}

/// What was found out about the take that was chosen.
class Report {
  Report.fromJson(Map<String, Object?> json)
    : seed = json['seed']! as int,
      tried = json['tried']! as int,
      heard = json['heard'] as String?,
      accuracy = (json['accuracy'] as num?)?.toDouble(),
      sound = json['sound']! as bool,
      missedRests = json['missed_rests']! as int,
      flatQuestions = json['flat_questions']! as int,
      hiss = json['hiss']! as bool,
      speed = (json['speed']! as num).toDouble(),
      warnings = (json['warnings']! as List<Object?>).cast();

  final int seed;

  /// How many takes were made.
  final int tried;

  /// What the recogniser heard, and how much that is like the text: 1 is every letter.
  final String? heard;
  final double? accuracy;

  /// Whether the take can be used without listening.
  final bool sound;

  /// Ends of sentences that the voice ran through.
  final int missedRests;

  /// Questions that sound like plain sentences.
  final int flatQuestions;
  final bool hiss;
  final double speed;

  /// What could not be done as it was asked.
  final List<String> warnings;
}
