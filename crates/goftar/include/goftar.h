/* Goftar: Persian and English text to speech and speech to text.
 *
 * Texts are UTF-8. Requests and answers are JSON; docs/reference.md lists the fields. Sounds are mono floats in [-1, 1]; those that
 * Goftar gives back have 24000 samples a second.
 *
 * Every GoftarResult must be freed with goftar_result_free. What the goftar_result_ functions return belongs to the result.
 * One Goftar may be used by several threads; their calls wait for each other.
 */
#ifndef GOFTAR_H
#define GOFTAR_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct Goftar Goftar;
typedef struct GoftarResult GoftarResult;

const char *goftar_version(void);

/* {"models": folder, "offline": false}, or NULL. Loads nothing yet. Returns NULL on failure, with a result in *error when error is not NULL. */
Goftar *goftar_open(const char *options, GoftarResult **error);
void goftar_close(Goftar *goftar);

/* {"languages": ["fa", "en"]}, or NULL for both. Gets the model files (about 560 MB) that are not there yet. progress may be NULL; it
 * returns 0 to stop. Without this call every file is downloaded when it is first needed. */
GoftarResult *goftar_download(const Goftar *goftar, const char *request, int (*progress)(uint64_t done, uint64_t total, void *context), void *context);

/* {"text": "…", "voice": "…", …} gives a sound and {"rate", "words", "report"}. */
GoftarResult *goftar_say(const Goftar *goftar, const char *request);
/* The same part by part, so that it can be played while the rest is being made. hear gets one part after another and frees it with
 * goftar_result_free; it returns 0 to stop, and may not call this Goftar. With "check": true (default) a part is a sentence, with false it is
 * what the model has just made. The answer has no sound. */
GoftarResult *goftar_stream(const Goftar *goftar, const char *request, int (*hear)(GoftarResult *part, void *context), void *context);
/* The same for a sound that exists already. */
GoftarResult *goftar_follow(const Goftar *goftar, const char *request, const float *sound, size_t count, uint32_t rate);
/* {"language": "fa"} gives {"text", "words"}. */
GoftarResult *goftar_transcribe(const Goftar *goftar, const char *request, const float *sound, size_t count, uint32_t rate);

/* {"name": "…", "mood": "neutral"} */
GoftarResult *goftar_add_voice(const Goftar *goftar, const char *request, const float *clip, size_t count, uint32_t rate);
/* {"name": "…"} */
GoftarResult *goftar_remove_voice(const Goftar *goftar, const char *request);
/* [{"name", "moods", "added"}] */
GoftarResult *goftar_voices(const Goftar *goftar);

/* A WAV file as a sound. */
GoftarResult *goftar_read_wav(const uint8_t *bytes, size_t count);
/* A sound that Goftar gave back as a WAV file of 16 bits; see goftar_result_bytes. */
GoftarResult *goftar_write_wav(const float *sound, size_t count);

const char *goftar_result_error(const GoftarResult *result); /* NULL when all went well */
const char *goftar_result_json(const GoftarResult *result);
const float *goftar_result_sound(const GoftarResult *result);
size_t goftar_result_count(const GoftarResult *result); /* floats in the sound */
const uint8_t *goftar_result_bytes(const GoftarResult *result);
size_t goftar_result_size(const GoftarResult *result); /* bytes */
void goftar_result_free(GoftarResult *result);

#ifdef __cplusplus
}
#endif
#endif
