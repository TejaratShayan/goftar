// Package goftar turns Persian and English text into speech and speech into text with full control, on the computer itself.
//
//	g, err := goftar.Open(goftar.Options{})
//	if err != nil { … }
//	defer g.Close()
//	speech, err := g.Say("سلام! حالت چطوره؟", goftar.Wishes{Mood: goftar.Happy})
//	if err != nil { … }
//	err = speech.Save("hello.wav")
//
// It needs no cgo. The shared library comes with
//
//	go run github.com/TejaratShayan/goftar/go/cmd/goftar-library@latest
package goftar

import (
	"errors"
	"iter"
	"os"
	"runtime"
	"sync"
	"time"
	"unsafe"

	"github.com/ebitengine/purego"
)

// Version is that of this package and of the library it was made for.
const Version = "0.1.0"

// Rate is how many samples a second every sound of Goftar has.
const Rate = 24000

// Language of a text or a recording.
type Language string

const (
	Persian Language = "fa"
	English Language = "en"
)

// Mood chooses the clip of a voice, and how long rests are.
type Mood string

const (
	Neutral Mood = "neutral"
	Happy   Mood = "happy"
	Excited Mood = "excited"
	Angry   Mood = "angry"
	Afraid  Mood = "afraid"
	Sad     Mood = "sad"
	Soft    Mood = "soft"
)

// Options say where the models are.
type Options struct {
	Models  string `json:"models,omitempty"` // a folder; ~/.goftar/models by default
	Offline bool   `json:"offline"`          // never use the internet: a file that is missing is an error
}

// Wishes are everything that can be asked of a text. What is left out has a good default; docs/reference.md tells more.
// Fields that are pointers can be set with [Of].
type Wishes struct {
	Voice          string   `json:"voice,omitempty"`
	Language       Language `json:"language,omitempty"` // Persian by default
	Mood           Mood     `json:"mood,omitempty"`
	Teller         bool     `json:"teller"`                     // a narrator rests longer than a character
	Rests          *float64 `json:"rests,omitempty"`            // 0 none, 1 natural (default), 1.4 deliberate
	Speed          float64  `json:"speed,omitempty"`            // 1 is as the model says it
	WordsPerMinute float64  `json:"words_per_minute,omitempty"` // the fastest reading that is accepted
	Pitch          float64  `json:"pitch"`                      // semitones, by the same person
	Loudness       *float64 `json:"loudness,omitempty"`         // LUFS, -18 by default
	KeepLoudness   bool     `json:"-"`                          // leaves the level as the model made it
	Takes          int      `json:"takes,omitempty"`            // how many good takes are compared, 2 by default
	Seed           *uint64  `json:"seed,omitempty"`
	// Other spellings, or sounds in IPA: {"کدوی": "/kæduje/"}.
	Pronunciations map[string]string `json:"-"`
	Markup         *bool             `json:"markup,omitempty"` // whether tags such as <break> are commands, true by default
	Check          *bool             `json:"check,omitempty"`  // whether the recogniser checks takes, true by default
}

// Of gives the address of a value, for the wishes that may be left out: goftar.Of(0.0).
func Of[T any](value T) *T { return &value }

type pronunciation struct {
	Word string `json:"word"`
	Use  string `json:"use"`
}

func (w Wishes) request(text string) string {
	told := struct {
		Text string `json:"text"`
		Wishes
		Pronunciations []pronunciation `json:"pronunciations,omitempty"`
	}{Text: text, Wishes: w}
	for word, use := range w.Pronunciations {
		told.Pronunciations = append(told.Pronunciations, pronunciation{word, use})
	}
	if !w.KeepLoudness {
		return request(told)
	}
	told.Loudness = nil
	whole := request(told)
	return whole[:len(whole)-1] + `,"loudness":null}`
}

// Word is a word and when it is said, in seconds.
type Word struct {
	Text  string  `json:"text"`
	Start float64 `json:"start"`
	End   float64 `json:"end"`
}

// Sound has mono samples from -1 to 1, [Rate] of them a second.
type Sound struct {
	Samples []float32
}

// Duration tells how long the sound is.
func (s Sound) Duration() time.Duration {
	return time.Duration(len(s.Samples)) * time.Second / Rate
}

// WAV gives the sound as a file of 16 bits.
func (s Sound) WAV() ([]byte, error) {
	if err := load(); err != nil {
		return nil, err
	}
	_, file, err := take(native.writeWav(unsafe.SliceData(s.Samples), uintptr(len(s.Samples))), nil)
	runtime.KeepAlive(s.Samples)
	return file, err
}

// Save writes a WAV file.
func (s Sound) Save(path string) error {
	file, err := s.WAV()
	if err != nil {
		return err
	}
	return os.WriteFile(path, file, 0o644)
}

// Report tells what was found out about the take that was chosen.
type Report struct {
	Seed          uint64   `json:"seed"`
	Tried         int      `json:"tried"`          // how many takes were made
	Heard         string   `json:"heard"`          // what the recogniser heard
	Accuracy      *float64 `json:"accuracy"`       // how much that is like the text: 1 is every letter
	Sound         bool     `json:"sound"`          // whether it can be used without listening
	MissedRests   int      `json:"missed_rests"`   // ends of sentences that the voice ran through
	FlatQuestions int      `json:"flat_questions"` // questions that sound like plain sentences
	Hiss          bool     `json:"hiss"`
	Speed         float64  `json:"speed"`
	Traits        struct {
		Pitch      *float64 `json:"pitch"`
		PitchDrift float64  `json:"pitch_drift"`
		ToneDrift  float64  `json:"tone_drift"`
	} `json:"traits"`
	Warnings []string `json:"warnings"` // what could not be done as it was asked
}

// Speech is a sound with its words and what is known about it.
type Speech struct {
	Sound
	Words  []Word
	Report Report
}

// Transcript is what was said in a recording.
type Transcript struct {
	Text  string `json:"text"`
	Words []Word `json:"words"`
}

// Voice can be asked for in [Wishes].
type Voice struct {
	Name  string `json:"name"`
	Moods []Mood `json:"moods"` // those for which it has a clip of its own
	Added bool   `json:"added"`
}

// Audio is a recording to give to Goftar: mono samples and their rate. [ReadWAV] makes one of a file.
type Audio struct {
	Samples []float32
	Rate    int
}

// ReadWAV reads a WAV file of any rate and any number of channels.
func ReadWAV(path string) (Audio, error) {
	file, err := os.ReadFile(path)
	if err != nil {
		return Audio{}, err
	}
	return DecodeWAV(file)
}

// DecodeWAV reads the bytes of a WAV file.
func DecodeWAV(file []byte) (Audio, error) {
	if err := load(); err != nil {
		return Audio{}, err
	}
	samples, _, err := take(native.readWav(unsafe.SliceData(file), uintptr(len(file))), nil)
	runtime.KeepAlive(file)
	return Audio{samples, Rate}, err
}

// Audio gives a sound of Goftar back to it.
func (s Sound) Audio() Audio { return Audio{s.Samples, Rate} }

// ErrClosed is what every call after [Goftar.Close] returns.
var ErrClosed = errors.New("goftar: it is closed")

// Goftar opens its models when they are first needed, and downloads them (about 560 MB) when they are not there.
// It may be used from several goroutines; one sentence is made at a time, on all processors.
type Goftar struct {
	handle uintptr
	using  sync.RWMutex // Close waits until nothing is running
}

// Open loads nothing yet.
func Open(options Options) (*Goftar, error) {
	if err := load(); err != nil {
		return nil, err
	}
	var failed uintptr
	handle := native.open(request(options), &failed)
	if handle == 0 {
		_, _, err := take(failed, nil)
		return nil, err
	}
	return &Goftar{handle: handle}, nil
}

// Close frees the models, when the calls that are running are over.
func (g *Goftar) Close() {
	g.using.Lock()
	defer g.using.Unlock()
	native.close(g.handle)
	g.handle = 0
}

func (g *Goftar) call(run func(handle uintptr) uintptr, told any) ([]float32, error) {
	g.using.RLock()
	defer g.using.RUnlock()
	if g.handle == 0 {
		return nil, ErrClosed
	}
	sound, _, err := take(run(g.handle), told)
	return sound, err
}

// hear is for the calls that take a recording.
func (g *Goftar) hear(call func(uintptr, string, *float32, uintptr, uint32) uintptr, asked string, audio Audio, told any) ([]float32, error) {
	defer runtime.KeepAlive(audio.Samples)
	return g.call(func(handle uintptr) uintptr {
		return call(handle, asked, unsafe.SliceData(audio.Samples), uintptr(len(audio.Samples)), uint32(max(audio.Rate, 0)))
	}, told)
}

// callbacks gives functions a number for the library to call back with, because callbacks of purego are never freed.
type callbacks[F any] struct {
	sync.Mutex
	next  uintptr
	known map[uintptr]F
}

func (c *callbacks[F]) add(function F) (id uintptr, forget func()) {
	c.Lock()
	defer c.Unlock()
	if c.known == nil {
		c.known = map[uintptr]F{}
	}
	c.next++
	id = c.next
	c.known[id] = function
	return id, func() {
		c.Lock()
		defer c.Unlock()
		delete(c.known, id)
	}
}
func (c *callbacks[F]) get(id uintptr) F {
	c.Lock()
	defer c.Unlock()
	return c.known[id]
}

func number(goesOn bool) uintptr {
	if goesOn {
		return 1
	}
	return 0
}

var (
	downloads callbacks[func(done, total uint64) bool]
	progress  = sync.OnceValue(func() uintptr {
		return purego.NewCallback(func(done, total uint64, id uintptr) uintptr { return number(downloads.get(id)(done, total)) })
	})
	streams callbacks[func(part uintptr) bool]
	hearing = sync.OnceValue(func() uintptr {
		return purego.NewCallback(func(part, id uintptr) uintptr { return number(streams.get(id)(part)) })
	})
)

// Download gets the model files for these languages now, or for both. report may be nil; it stops the download by returning false.
func (g *Goftar) Download(report func(done, total uint64) bool, languages ...Language) error {
	if len(languages) == 0 {
		languages = []Language{Persian, English}
	}
	asked := request(map[string]any{"languages": languages})
	var callback, id uintptr
	if report != nil {
		var forget func()
		callback = progress()
		id, forget = downloads.add(report)
		defer forget()
	}
	_, err := g.call(func(handle uintptr) uintptr { return native.download(handle, asked, callback, id) }, nil)
	return err
}

type spoken struct {
	Words  []Word `json:"words"`
	Report Report `json:"report"`
}

// Say says a text.
func (g *Goftar) Say(text string, wishes Wishes) (*Speech, error) {
	var told spoken
	sound, err := g.call(func(handle uintptr) uintptr { return native.say(handle, wishes.request(text)) }, &told)
	if err != nil {
		return nil, err
	}
	return &Speech{Sound{sound}, told.Words, told.Report}, nil
}

// Stream says a text part by part, so that it can be played while the rest is being made:
//
//	for part, err := range g.Stream(text, goftar.Wishes{}) { … }
//
// A part is a sentence with the rest behind it, and the times of its words count from its start. With Check false the parts are what the
// model has just made, a fraction of a second each. Mistakes in the text are told before the first part; after an error nothing follows.
func (g *Goftar) Stream(text string, wishes Wishes) iter.Seq2[*Speech, error] {
	type made struct {
		speech *Speech
		err    error
	}
	return func(yield func(*Speech, error) bool) {
		parts, over := make(chan made, 256), make(chan struct{})
		id, forget := streams.add(func(part uintptr) bool {
			var told spoken
			sound, _, err := take(part, &told)
			speech := &Speech{Sound{sound}, told.Words, told.Report}
			select {
			case parts <- made{speech, err}:
				return true
			case <-over:
				return false
			}
		})
		go func() {
			defer close(parts)
			defer forget()
			if _, err := g.call(func(handle uintptr) uintptr { return native.stream(handle, wishes.request(text), hearing(), id) }, nil); err != nil {
				select {
				case parts <- made{nil, err}:
				case <-over:
				}
			}
		}()
		defer func() {
			close(over)
			for range parts { // until the library has stopped
			}
		}()
		for part := range parts {
			if !yield(part.speech, part.err) {
				return
			}
		}
	}
}

// Follow makes a recording, or the sound of another model, follow its text: rests, drawn-out words, tags, pitch and level.
func (g *Goftar) Follow(text string, audio Audio, wishes Wishes) (*Speech, error) {
	var told spoken
	sound, err := g.hear(native.follow, wishes.request(text), audio, &told)
	if err != nil {
		return nil, err
	}
	return &Speech{Sound{sound}, told.Words, told.Report}, nil
}

// Transcribe writes down what is said, and when each word is said. Long recordings are fine.
func (g *Goftar) Transcribe(audio Audio, language Language) (*Transcript, error) {
	told := new(Transcript)
	_, err := g.hear(native.transcribe, request(map[string]any{"language": language}), audio, told)
	if err != nil {
		return nil, err
	}
	return told, nil
}

// AddVoice makes a voice of 3 to 5 seconds of clean speech of one person. Ask people before you copy their voice.
func (g *Goftar) AddVoice(name string, clip Audio, mood Mood) error {
	_, err := g.hear(native.addVoice, request(map[string]any{"name": name, "mood": mood}), clip, nil)
	return err
}

// RemoveVoice forgets a voice that was added.
func (g *Goftar) RemoveVoice(name string) error {
	_, err := g.call(func(handle uintptr) uintptr { return native.removeVoice(handle, request(map[string]any{"name": name})) }, nil)
	return err
}

// Voices lists what can be asked for.
func (g *Goftar) Voices() ([]Voice, error) {
	var voices []Voice
	_, err := g.call(native.voices, &voices)
	return voices, err
}
