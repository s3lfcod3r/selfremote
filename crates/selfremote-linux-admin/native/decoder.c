// Pictures and sound of the other computer. Everything here comes from outside, so every size is checked.
#include "decoder.h"
#include <libavcodec/avcodec.h>
#include <libavutil/opt.h>
#include <libswscale/swscale.h>
#include <math.h>
#include <stdlib.h>
#include <string.h>

#define MOST_SIDE 8192
#define MOST_THREADS 4

struct SrDecoder {
  AVCodecContext *codec;
  AVPacket *packet;
  AVFrame *next, *picture;
  struct SwsContext *scale;
};

// The decoder may read a few bytes past the end, so the data is copied to where they exist.
static int fill(AVPacket *packet, const uint8_t *data, int size) {
  if (!data || size <= 0 || av_new_packet(packet, size) < 0) return -1;
  memcpy(packet->data, data, size);
  return 0;
}

void sr_decoder_close(SrDecoder *d) {
  if (!d) return;
  avcodec_free_context(&d->codec);
  av_packet_free(&d->packet);
  av_frame_free(&d->next);
  av_frame_free(&d->picture);
  sws_freeContext(d->scale);
  free(d);
}

SrDecoder *sr_decoder_open(void) {
  SrDecoder *d = calloc(1, sizeof *d);
  const AVCodec *codec = avcodec_find_decoder(AV_CODEC_ID_H264);
  if (!d || !codec) goto failed;
  d->codec = avcodec_alloc_context3(codec);
  d->packet = av_packet_alloc();
  d->next = av_frame_alloc();
  d->picture = av_frame_alloc();
  if (!d->codec || !d->packet || !d->next || !d->picture) goto failed;
  // Threads per slice: threads per picture would hold every picture back.
  d->codec->flags |= AV_CODEC_FLAG_LOW_DELAY;
  d->codec->thread_type = FF_THREAD_SLICE;
  d->codec->thread_count = MOST_THREADS;
  d->codec->max_pixels = (int64_t)MOST_SIDE * MOST_SIDE / 2;
  if (avcodec_open2(d->codec, codec, NULL) < 0) goto failed;
  return d;
failed:
  sr_decoder_close(d);
  return NULL;
}

int sr_decoder_feed(SrDecoder *d, const uint8_t *data, int size) {
  if (fill(d->packet, data, size) < 0) return -1;
  int result = avcodec_send_packet(d->codec, d->packet);
  av_packet_unref(d->packet);
  int is_new = 0;
  while (avcodec_receive_frame(d->codec, d->next) == 0) {
    av_frame_unref(d->picture);
    av_frame_move_ref(d->picture, d->next);
    is_new = 1;
  }
  return is_new ? 1 : result < 0 ? -1 : 0;
}

void sr_decoder_size(const SrDecoder *d, int *width, int *height) {
  int is_there = d->picture->data[0] && d->picture->width > 0 && d->picture->height > 0;
  *width = is_there ? d->picture->width : 0;
  *height = is_there ? d->picture->height : 0;
}

int sr_decoder_draw(SrDecoder *d, uint8_t *out, int width, int height) {
  const AVFrame *p = d->picture;
  if (!p->data[0] || !out || width < 1 || height < 1 || width > MOST_SIDE || height > MOST_SIDE) return -1;
  int quality = p->width == width && p->height == height ? SWS_POINT : SWS_BILINEAR;
  d->scale = sws_getCachedContext(d->scale, p->width, p->height, p->format, width, height, AV_PIX_FMT_RGBA, quality | SWS_ACCURATE_RND, NULL, NULL, NULL);
  if (!d->scale) return -1;
  // Some encoders do not say how the colours are meant. All help programs send BT.709.
  int kind = p->colorspace == AVCOL_SPC_UNSPECIFIED ? SWS_CS_ITU709 : (int)p->colorspace;
  const int *table = sws_getCoefficients(kind);
  sws_setColorspaceDetails(d->scale, table, p->color_range == AVCOL_RANGE_JPEG, table, 1, 0, 1 << 16, 1 << 16);
  uint8_t *planes[4] = {out, NULL, NULL, NULL};
  int strides[4] = {width * 4, 0, 0, 0};
  return sws_scale(d->scale, (const uint8_t *const *)p->data, p->linesize, 0, p->height, planes, strides) == height ? 0 : -1;
}

void sr_decoder_reset(SrDecoder *d) { avcodec_flush_buffers(d->codec); }

struct SrAacDecoder {
  AVCodecContext *codec;
  AVPacket *packet;
  AVFrame *frame;
};

void sr_aac_decoder_close(SrAacDecoder *a) {
  if (!a) return;
  avcodec_free_context(&a->codec);
  av_packet_free(&a->packet);
  av_frame_free(&a->frame);
  free(a);
}

SrAacDecoder *sr_aac_decoder_open(void) {
  SrAacDecoder *a = calloc(1, sizeof *a);
  const AVCodec *codec = avcodec_find_decoder(AV_CODEC_ID_AAC);
  if (!a || !codec) goto failed;
  a->codec = avcodec_alloc_context3(codec);
  a->packet = av_packet_alloc();
  a->frame = av_frame_alloc();
  if (!a->codec || !a->packet || !a->frame || avcodec_open2(a->codec, codec, NULL) < 0) goto failed;
  return a;
failed:
  sr_aac_decoder_close(a);
  return NULL;
}

int sr_aac_decoder_feed(SrAacDecoder *a, const uint8_t *data, int size, int channels, int rate, int16_t *out, int capacity_frames) {
  if (fill(a->packet, data, size) < 0) return -1;
  int result = avcodec_send_packet(a->codec, a->packet);
  av_packet_unref(a->packet);
  if (result < 0) return -1;
  result = avcodec_receive_frame(a->codec, a->frame);
  if (result == AVERROR(EAGAIN)) return 0;
  const AVFrame *f = a->frame;
  // The packet may say something else than the line announced. Then it is not played.
  if (result < 0 || f->format != AV_SAMPLE_FMT_FLTP || f->sample_rate != rate || f->ch_layout.nb_channels < channels || f->nb_samples > capacity_frames) return -1;
  for (int c = 0; c < channels; c++) {
    const float *plane = (const float *)f->extended_data[c];
    for (int i = 0; i < f->nb_samples; i++) {
      float value = plane[i] * 32767.0f;
      out[i * channels + c] = (int16_t)(value > 32767.0f ? 32767.0f : value < -32768.0f ? -32768.0f : value == value ? value : 0.0f);
    }
  }
  return f->nb_samples;
}
