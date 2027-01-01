#pragma once
#include <stdint.h>

typedef struct SrDecoder SrDecoder;
SrDecoder *sr_decoder_open(void);
// One packet with start marks. 1 when a new picture is there, 0 when not, -1 when the packet is broken.
int sr_decoder_feed(SrDecoder *d, const uint8_t *data, int size);
// Size of the newest picture, 0 when there is none yet.
void sr_decoder_size(const SrDecoder *d, int *width, int *height);
// The newest picture as RGBA in width x height. `out` holds width * height * 4 bytes. 0 when it worked.
int sr_decoder_draw(SrDecoder *d, uint8_t *out, int width, int height);
// Forgets everything: the next packet has to stand on its own.
void sr_decoder_reset(SrDecoder *d);
void sr_decoder_close(SrDecoder *d);

typedef struct SrAacDecoder SrAacDecoder;
SrAacDecoder *sr_aac_decoder_open(void);
// One ADTS packet to 16 bit samples, the channels one after the other. Returns frames per channel, 0 for none yet, or -1.
int sr_aac_decoder_feed(SrAacDecoder *a, const uint8_t *data, int size, int channels, int rate, int16_t *out, int capacity_frames);
void sr_aac_decoder_close(SrAacDecoder *a);
