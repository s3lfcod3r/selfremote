#pragma once
#include <stddef.h>
#include <stdint.h>

typedef struct SrEncoder SrEncoder;
typedef struct {
  const uint8_t *data;
  size_t size;
  int is_key;
} SrPacket;

// Pictures come in as BGRx in the size of the source and are scaled to width x height.
SrEncoder *sr_encoder_open(int source_width, int source_height, int width, int height, int fps, int bitrate, int allow_hardware);
// 0 with a picture (its data stays valid until the next call), 1 when there is none yet, -1 when the encoder is broken.
int sr_encoder_encode(SrEncoder *e, const uint8_t *bgrx, int stride, int want_key, SrPacket *out);
// 0 when the running encoder took it over, -1 when it has to be opened again.
int sr_encoder_set_bitrate(SrEncoder *e, int bitrate);
const char *sr_encoder_name(const SrEncoder *e);
void sr_encoder_close(SrEncoder *e);

typedef struct SrAac SrAac;
SrAac *sr_aac_open(int rate, int channels, int bitrate);
// `pcm`: 1024 frames of 16 bit. Writes one ADTS packet and returns its size, 0 when there is none yet, or -1.
int sr_aac_encode(SrAac *a, const int16_t *pcm, uint8_t *out, int capacity);
void sr_aac_close(SrAac *a);
