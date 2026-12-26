// Writes subtitles for a recording: captions talk.wav [en] makes talk.srt.
package main

import (
	"fmt"
	"log"
	"os"
	"path/filepath"
	"strings"

	goftar "github.com/TejaratShayan/goftar/go"
)

const (
	longest = 4.5 // seconds of one subtitle
	letters = 60  // of one subtitle
	rest    = 0.6 // seconds of silence that end one
)

func clock(seconds float64) string {
	ms := int(seconds*1000 + 0.5)
	return fmt.Sprintf("%02d:%02d:%02d,%03d", ms/3_600_000, ms/60_000%60, ms/1000%60, ms%1000)
}

// group puts the words together that are read at once.
func group(words []goftar.Word) [][]goftar.Word {
	var groups [][]goftar.Word
	size := 0
	for i, word := range words {
		last := len(groups) - 1
		if i == 0 || word.Start-words[i-1].End > rest || word.End-groups[last][0].Start > longest || size+len([]rune(word.Text)) > letters ||
			strings.ContainsAny(words[i-1].Text, ".!?؟") {
			groups, last, size = append(groups, nil), last+1, 0
		}
		groups[last] = append(groups[last], word)
		size += len([]rune(word.Text)) + 1
	}
	return groups
}

func run(path string, language goftar.Language) error {
	recording, err := goftar.ReadWAV(path)
	if err != nil {
		return err
	}
	g, err := goftar.Open(goftar.Options{})
	if err != nil {
		return err
	}
	defer g.Close()
	heard, err := g.Transcribe(recording, language)
	if err != nil {
		return err
	}
	var file strings.Builder
	for i, words := range group(heard.Words) {
		var line []string
		for _, word := range words {
			line = append(line, word.Text)
		}
		fmt.Fprintf(&file, "%d\n%s --> %s\n%s\n\n", i+1, clock(words[0].Start), clock(words[len(words)-1].End), strings.Join(line, " "))
	}
	return os.WriteFile(strings.TrimSuffix(path, filepath.Ext(path))+".srt", []byte(file.String()), 0o644)
}

func main() {
	if len(os.Args) < 2 {
		log.Fatal("captions recording.wav [fa|en]")
	}
	language := goftar.Persian
	if len(os.Args) > 2 {
		language = goftar.Language(os.Args[2])
	}
	if err := run(os.Args[1], language); err != nil {
		log.Fatal(err)
	}
}
