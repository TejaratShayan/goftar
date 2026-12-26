// Command goftar-library puts the shared library of Goftar where the Go package finds it. With a folder as its argument it puts it there,
// for a program that is given to others together with it.
package main

import (
	"crypto/sha256"
	"encoding/hex"
	"fmt"
	"io"
	"net/http"
	"os"
	"path/filepath"
	"runtime"
	"strings"
	"time"

	goftar "github.com/TejaratShayan/goftar/go"
)

const releases = "https://github.com/TejaratShayan/goftar/releases/download/v" + goftar.Version + "/"

func main() {
	path, err := install()
	if err != nil {
		fmt.Fprintln(os.Stderr, "goftar-library:", err)
		os.Exit(1)
	}
	fmt.Println(path)
}

// asset is the file of the release for this system, such as goftar-linux-x64.so.
func asset() string {
	system := map[string]string{"darwin": "macos"}[runtime.GOOS]
	if system == "" {
		system = runtime.GOOS
	}
	processor := map[string]string{"amd64": "x64"}[runtime.GOARCH]
	if processor == "" {
		processor = runtime.GOARCH
	}
	return "goftar-" + system + "-" + processor + filepath.Ext(goftar.LibraryName())
}

func install() (string, error) {
	folder, err := goftar.LibraryFolder()
	if len(os.Args) > 1 {
		folder, err = os.Args[1], nil
	}
	if err != nil {
		return "", err
	}
	sums, err := get("SHA256SUMS.txt")
	if err != nil {
		return "", err
	}
	wanted := ""
	for _, line := range strings.Split(string(sums), "\n") {
		if sum, name, _ := strings.Cut(strings.TrimSpace(line), " "); strings.TrimLeft(name, " *") == asset() {
			wanted = sum
		}
	}
	if wanted == "" {
		return "", fmt.Errorf("version %s has no %s; build it with `cargo build --release` and set GOFTAR_LIBRARY", goftar.Version, asset())
	}
	library, err := get(asset())
	if err != nil {
		return "", err
	}
	if sum := sha256.Sum256(library); hex.EncodeToString(sum[:]) != wanted {
		return "", fmt.Errorf("%s did not arrive whole; try again", asset())
	}
	if err := os.MkdirAll(folder, 0o755); err != nil {
		return "", err
	}
	path := filepath.Join(folder, goftar.LibraryName())
	return path, os.WriteFile(path, library, 0o755)
}

func get(name string) ([]byte, error) {
	client := http.Client{Timeout: 5 * time.Minute}
	response, err := client.Get(releases + name)
	if err != nil {
		return nil, err
	}
	defer response.Body.Close()
	if response.StatusCode != http.StatusOK {
		return nil, fmt.Errorf("%s%s: %s", releases, name, response.Status)
	}
	return io.ReadAll(response.Body)
}
