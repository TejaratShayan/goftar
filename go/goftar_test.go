package goftar

import (
	"encoding/json"
	"os"
	"strings"
	"testing"
)

func open(t *testing.T, options Options) *Goftar {
	t.Helper()
	if _, err := findLibrary(); err != nil {
		t.Skip(err)
	}
	g, err := Open(options)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(g.Close)
	return g
}

func TestWishesThatAreLeftOutAreNotSent(t *testing.T) {
	var sent map[string]any
	if err := json.Unmarshal([]byte(Wishes{Rests: Of(0.0), KeepLoudness: true, Pronunciations: map[string]string{"کدوی": "/kæduje/"}}.request("سلام")), &sent); err != nil {
		t.Fatal(err)
	}
	if _, there := sent["takes"]; there || sent["rests"] != 0.0 || sent["text"] != "سلام" {
		t.Errorf("%v", sent)
	}
	if loudness, there := sent["loudness"]; !there || loudness != nil {
		t.Errorf("loudness must be null: %v", sent)
	}
}

func TestMistakesAreToldBeforeAnythingIsLoaded(t *testing.T) {
	g := open(t, Options{Models: t.TempDir(), Offline: true})
	for text, told := range map[string]string{"<foo>سلام": "<foo> is not supported", "؟": "no word", "سلام": "is missing in"} {
		if _, err := g.Say(text, Wishes{}); err == nil || !strings.Contains(err.Error(), told) {
			t.Errorf("%s: %v", text, err)
		}
	}
}

func TestAStreamTellsMistakesBeforeItsFirstPart(t *testing.T) {
	g := open(t, Options{Models: t.TempDir(), Offline: true})
	for told, wishes := range map[string]Wishes{"pitch needs whole": {Check: Of(false), Pitch: 2}, "is missing in": {}} {
		count := 0
		for _, err := range g.Stream("یه روز سرد بود. برف هم می‌اومد.", wishes) {
			if count++; err == nil || !strings.Contains(err.Error(), told) {
				t.Errorf("%v instead of %s", err, told)
			}
		}
		if count != 1 {
			t.Errorf("%d answers", count)
		}
	}
}

func TestWAVGivesTheSameSoundBack(t *testing.T) {
	open(t, Options{})
	file, err := Sound{[]float32{0, 0.5, -0.5}}.WAV()
	if err != nil {
		t.Fatal(err)
	}
	audio, err := DecodeWAV(file)
	if err != nil || len(audio.Samples) != 3 || audio.Samples[1] < 0.49 {
		t.Errorf("%v %v", audio, err)
	}
	if _, err := DecodeWAV([]byte("no")); err == nil {
		t.Error("nonsense was read")
	}
}

func TestClosed(t *testing.T) {
	open(t, Options{})
	g, _ := Open(Options{})
	g.Close()
	g.Close()
	if _, err := g.Voices(); err != ErrClosed {
		t.Error(err)
	}
}

// Needs the models: GOFTAR_MODELS=… go test
func TestSayAndHear(t *testing.T) {
	if os.Getenv("GOFTAR_MODELS") == "" {
		t.Skip("GOFTAR_MODELS is not set")
	}
	g := open(t, Options{})
	speech, err := g.Say("سلام! حالت چطوره؟", Wishes{Takes: 1})
	if err != nil {
		t.Fatal(err)
	}
	if !speech.Report.Sound || len(speech.Words) != 3 {
		t.Errorf("%+v", speech.Report)
	}
	sentences, live := 0, 0
	for part, err := range g.Stream("یه روز سرد بود. برف هم می‌اومد. همه خونه بودن.", Wishes{Takes: 1}) {
		if err != nil || len(part.Words) == 0 {
			t.Fatalf("%v %v", part, err)
		}
		sentences++
	}
	for part, err := range g.Stream("یه روز سرد بود. برف هم می‌اومد. همه خونه بودن.", Wishes{Check: Of(false)}) {
		if err != nil || len(part.Samples) == 0 {
			t.Fatal(err)
		}
		if live++; live == 4 {
			break
		}
	}
	if sentences != 3 || live != 4 {
		t.Errorf("%d sentences, %d pieces", sentences, live)
	}
	if err := g.AddVoice("copy", speech.Audio(), Neutral); err != nil {
		t.Fatal(err)
	}
	copied, err := g.Say("فردا می‌بینمت.", Wishes{Voice: "copy", Takes: 1})
	if err != nil {
		t.Fatal(err)
	}
	heard, err := g.Transcribe(copied.Audio(), Persian)
	if err != nil || !strings.Contains(heard.Text, "فردا") {
		t.Errorf("%+v %v", heard, err)
	}
	slow, err := g.Follow("سلام! حالت چطوره؟", speech.Audio(), Wishes{Speed: 0.8})
	if err != nil || slow.Duration() <= speech.Duration() {
		t.Errorf("%v", err)
	}
	var last, whole uint64
	if err := g.Download(func(done, total uint64) bool { last, whole = done, total; return true }, Persian); err != nil || last == 0 || last != whole {
		t.Errorf("%v: %d of %d", err, last, whole)
	}
	if err := g.Download(func(uint64, uint64) bool { return false }, Persian); err == nil || !strings.Contains(err.Error(), "stopped") {
		t.Error(err)
	}
}
