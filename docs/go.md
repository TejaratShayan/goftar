# Go

```bash
go get github.com/TejaratShayan/goftar/go
go run github.com/TejaratShayan/goftar/go/cmd/goftar-library@latest    # the shared library, into ~/.goftar/lib
```

No cgo and no compiler for C are needed. To give your program to others, put the library beside it: `go run …/goftar-library@latest ./dist`.

```go
package main

import (
	"fmt"
	"log"

	goftar "github.com/TejaratShayan/goftar/go"
)

func main() {
	g, err := goftar.Open(goftar.Options{})
	if err != nil {
		log.Fatal(err)
	}
	defer g.Close()

	speech, err := g.Say("سلام! حالت چطوره؟", goftar.Wishes{Mood: goftar.Happy, Takes: 3})
	if err != nil {
		log.Fatal(err)
	}
	if err := speech.Save("hello.wav"); err != nil {
		log.Fatal(err)
	}
	for _, word := range speech.Words {
		fmt.Printf("%.2f %s\n", word.Start, word.Text)
	}
}
```

A voice of your own, speech to text, and rests on a recording:

```go
clip, err := goftar.ReadWAV("sara.wav")
err = g.AddVoice("sara", clip, goftar.Neutral)
speech, err := g.Say("بس کن!", goftar.Wishes{Voice: "sara", Speed: 1.1})

transcript, err := g.Transcribe(goftar.Audio{Samples: samples, Rate: 16000}, goftar.English)
better, err := g.Follow(`صبر کن<break time="1s"/> من هم میام.`, clip, goftar.Wishes{})
```

While it is still being made, sentence by sentence, or with `Check: goftar.Of(false)` within a third of a second ([what differs](reference.md#streams)):

```go
for part, err := range g.Stream(text, goftar.Wishes{Takes: 1}) {
	if err != nil {
		return err
	}
	play(part.Samples) // leaving the loop stops the rest
}
```

[An example that writes subtitles](../examples/go/captions/main.go).

In `Wishes` a zero means "the default". Where zero itself is a wish the field is a pointer: `goftar.Wishes{Rests: goftar.Of(0.0), Check: goftar.Of(false)}`. `KeepLoudness: true` leaves the level alone.

One `Goftar` serves all goroutines. `g.Download(func(done, total uint64) bool { … }, goftar.Persian)` gets the models before the first request; return `false` to stop. [All wishes, tags and the report](reference.md)
