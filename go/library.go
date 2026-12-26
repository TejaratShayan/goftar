package goftar

import (
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"runtime"
	"sync"
	"unsafe"

	"github.com/ebitengine/purego"
)

// The functions of goftar.h. Results are addresses.
var native struct {
	version     func() string
	open        func(options string, failed *uintptr) uintptr
	close       func(goftar uintptr)
	download    func(goftar uintptr, request string, progress uintptr, context uintptr) uintptr
	say         func(goftar uintptr, request string) uintptr
	stream      func(goftar uintptr, request string, hear uintptr, context uintptr) uintptr
	follow      func(goftar uintptr, request string, sound *float32, count uintptr, rate uint32) uintptr
	transcribe  func(goftar uintptr, request string, sound *float32, count uintptr, rate uint32) uintptr
	addVoice    func(goftar uintptr, request string, clip *float32, count uintptr, rate uint32) uintptr
	removeVoice func(goftar uintptr, request string) uintptr
	voices      func(goftar uintptr) uintptr
	readWav     func(file *byte, size uintptr) uintptr
	writeWav    func(sound *float32, count uintptr) uintptr

	resultError func(result uintptr) string
	resultJSON  func(result uintptr) string
	resultSound func(result uintptr) unsafe.Pointer
	resultCount func(result uintptr) uintptr
	resultBytes func(result uintptr) unsafe.Pointer
	resultSize  func(result uintptr) uintptr
	resultFree  func(result uintptr)
}

// load opens the shared library once.
var load = sync.OnceValue(func() error {
	path, err := findLibrary()
	if err != nil {
		return err
	}
	library, err := openLibrary(path)
	if err != nil {
		return fmt.Errorf("goftar: %w", err)
	}
	for name, function := range map[string]any{
		"version":      &native.version,
		"open":         &native.open,
		"close":        &native.close,
		"download":     &native.download,
		"say":          &native.say,
		"stream":       &native.stream,
		"follow":       &native.follow,
		"transcribe":   &native.transcribe,
		"add_voice":    &native.addVoice,
		"remove_voice": &native.removeVoice,
		"voices":       &native.voices,
		"read_wav":     &native.readWav,
		"write_wav":    &native.writeWav,
		"result_error": &native.resultError,
		"result_json":  &native.resultJSON,
		"result_sound": &native.resultSound,
		"result_count": &native.resultCount,
		"result_bytes": &native.resultBytes,
		"result_size":  &native.resultSize,
		"result_free":  &native.resultFree,
	} {
		purego.RegisterLibFunc(function, library, "goftar_"+name)
	}
	return nil
})

// LibraryName is what the shared library is called on this system.
func LibraryName() string {
	switch runtime.GOOS {
	case "windows":
		return "goftar.dll"
	case "darwin":
		return "libgoftar.dylib"
	default:
		return "libgoftar.so"
	}
}

// LibraryFolder is where cmd/goftar-library puts the shared library, for all programs of the user.
func LibraryFolder() (string, error) {
	home, err := os.UserHomeDir()
	return filepath.Join(home, ".goftar", "lib", Version), err
}

// findLibrary looks in GOFTAR_LIBRARY, beside the program and in LibraryFolder.
func findLibrary() (string, error) {
	if chosen := os.Getenv("GOFTAR_LIBRARY"); chosen != "" {
		return chosen, nil
	}
	var folders []string
	if program, err := os.Executable(); err == nil {
		folders = append(folders, filepath.Dir(program))
	}
	if folder, err := LibraryFolder(); err == nil {
		folders = append(folders, folder)
	}
	for _, folder := range folders {
		path := filepath.Join(folder, LibraryName())
		if _, err := os.Stat(path); err == nil {
			return path, nil
		}
	}
	return "", fmt.Errorf("goftar: %s is not in %q. Get it with `go run github.com/TejaratShayan/goftar/go/cmd/goftar-library@v%s`, or give its path in GOFTAR_LIBRARY", LibraryName(), folders, Version)
}

// take copies what a call gave back, and frees it.
func take(result uintptr, told any) (sound []float32, file []byte, err error) {
	defer native.resultFree(result)
	if message := native.resultError(result); message != "" {
		return nil, nil, errors.New("goftar: " + message)
	}
	if count := native.resultCount(result); count > 0 {
		sound = append(sound, unsafe.Slice((*float32)(native.resultSound(result)), count)...)
	}
	if size := native.resultSize(result); size > 0 {
		file = append(file, unsafe.Slice((*byte)(native.resultBytes(result)), size)...)
	}
	if told != nil {
		err = json.Unmarshal([]byte(native.resultJSON(result)), told)
	}
	return sound, file, err
}

func request(fields any) string {
	text, err := json.Marshal(fields)
	if err != nil { // only for numbers that are no numbers; the library tells about the rest
		return err.Error()
	}
	return string(text)
}
