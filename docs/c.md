# C, and every language that can call it

Get `goftar-<system>-<processor>` from the release and [goftar.h](../crates/goftar/include/goftar.h). Requests and answers are JSON with the [names of the reference](reference.md#wishes).

```c
#include "goftar.h"
#include <stdio.h>

int main(void) {
    Goftar *goftar = goftar_open(NULL, NULL);
    GoftarResult *said = goftar_say(goftar, "{\"text\": \"سلام! حالت چطوره؟\", \"takes\": 3}");
    if (goftar_result_error(said)) {
        fprintf(stderr, "%s\n", goftar_result_error(said));
    } else {
        puts(goftar_result_json(said)); /* {"rate": 24000, "words": [...], "report": {...}} */
        GoftarResult *wav = goftar_write_wav(goftar_result_sound(said), goftar_result_count(said));
        FILE *file = fopen("hello.wav", "wb");
        fwrite(goftar_result_bytes(wav), 1, goftar_result_size(wav), file);
        fclose(file);
        goftar_result_free(wav);
    }
    goftar_result_free(said);
    goftar_close(goftar);
}
```

While it is still being made ([what differs](reference.md#streams)):

```c
static int hear(GoftarResult *part, void *speaker) {
    play(speaker, goftar_result_sound(part), goftar_result_count(part)); /* yours */
    goftar_result_free(part);
    return 1; /* 0 stops */
}
goftar_result_free(goftar_stream(goftar, "{\"text\": \"…\", \"check\": false}", hear, speaker));
```

- Every `GoftarResult` is freed once, after its texts and sounds were copied or used.
- `pronunciations` is a list here: `[{"word": "کدوی", "use": "/kæduje/"}]`.
- A call takes seconds. Make it in a thread of its own; the same `Goftar` may be used by several.
- The function given to `goftar_stream` may not call the same `Goftar`; it waits for the stream.
- Nothing may run any more when `goftar_close` is called.
