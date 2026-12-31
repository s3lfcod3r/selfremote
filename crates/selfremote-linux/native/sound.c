// Sound of the computer, microphone and loudspeaker through PulseAudio, which PipeWire offers as well.
#include "encoder.h"
#include "lazy.h"
#include <libavcodec/avcodec.h>
#include <pulse/pulseaudio.h>
#include <stdlib.h>
#include <string.h>

#define ADTS 7
#define CONNECT_SLICE_US 20000
#define CONNECT_TRIES 150

typedef struct {
  pa_mainloop *loop;
  pa_context *context;
  pa_stream *stream;
} SrSound;

static void turn(SrSound *s, int timeout_us) {
  if (pa_mainloop_prepare(s->loop, timeout_us) < 0) return;
  pa_mainloop_poll(s->loop);
  pa_mainloop_dispatch(s->loop);
}

void sr_sound_close(SrSound *s) {
  if (!s) return;
  if (s->stream) {
    pa_stream_disconnect(s->stream);
    pa_stream_unref(s->stream);
  }
  if (s->context) {
    pa_context_disconnect(s->context);
    pa_context_unref(s->context);
  }
  if (s->loop) pa_mainloop_free(s->loop);
  free(s);
}

static int connect_stream(SrSound *s, const char *device, int is_playing, int block) {
  const uint32_t any = (uint32_t)-1;
  pa_buffer_attr buffer = {any, any, any, any, any};
  if (is_playing) {
    buffer.tlength = block * 4;
    buffer.prebuf = block * 2;
    return pa_stream_connect_playback(s->stream, NULL, &buffer, PA_STREAM_ADJUST_LATENCY, NULL, NULL);
  }
  buffer.fragsize = block;
  return pa_stream_connect_record(s->stream, device, &buffer, PA_STREAM_ADJUST_LATENCY);
}

// `device` NULL is the usual microphone or loudspeaker, "@DEFAULT_MONITOR@" what the computer plays.
SrSound *sr_sound_open(const char *name, const char *device, int is_playing, int rate, int channels, int block) {
  if (!sr_lazy_load(LAZY_PULSE)) return NULL;
  SrSound *s = calloc(1, sizeof *s);
  if (!s) return NULL;
  s->loop = pa_mainloop_new();
  s->context = s->loop ? pa_context_new(pa_mainloop_get_api(s->loop), name) : NULL;
  if (!s->context || pa_context_connect(s->context, NULL, PA_CONTEXT_NOAUTOSPAWN, NULL) < 0) goto failed;
  for (int i = 0; pa_context_get_state(s->context) != PA_CONTEXT_READY; i++) {
    if (i == CONNECT_TRIES || !PA_CONTEXT_IS_GOOD(pa_context_get_state(s->context))) goto failed;
    turn(s, CONNECT_SLICE_US);
  }
  pa_sample_spec spec = {PA_SAMPLE_S16LE, rate, channels};
  s->stream = pa_stream_new(s->context, name, &spec, NULL);
  if (!s->stream || connect_stream(s, device, is_playing, block) < 0) goto failed;
  for (int i = 0; pa_stream_get_state(s->stream) != PA_STREAM_READY; i++) {
    if (i == CONNECT_TRIES || !PA_STREAM_IS_GOOD(pa_stream_get_state(s->stream))) goto failed;
    turn(s, CONNECT_SLICE_US);
  }
  return s;
failed:
  sr_sound_close(s);
  return NULL;
}

// Bytes read, 0 when nothing came in time, -1 when the device is gone.
int sr_sound_read(SrSound *s, uint8_t *out, int capacity, int timeout_us) {
  if (pa_stream_get_state(s->stream) != PA_STREAM_READY) return -1;
  if (pa_stream_readable_size(s->stream) == 0) turn(s, timeout_us);
  const void *data;
  size_t size;
  if (pa_stream_peek(s->stream, &data, &size) < 0) return -1;
  if (size == 0) return 0;
  size_t taken = size < (size_t)capacity ? size : (size_t)capacity;
  if (data) memcpy(out, data, taken);
  else memset(out, 0, taken); // a hole in the recording
  pa_stream_drop(s->stream);
  return (int)taken;
}

int sr_sound_write(SrSound *s, const uint8_t *data, int size) {
  turn(s, 0);
  if (pa_stream_get_state(s->stream) != PA_STREAM_READY) return -1;
  int result = pa_stream_write(s->stream, data, size, NULL, 0, PA_SEEK_RELATIVE);
  turn(s, 0);
  return result < 0 ? -1 : 0;
}

struct SrAac {
  AVCodecContext *codec;
  AVFrame *frame;
  AVPacket *packet;
  int channels, rate_index;
};

SrAac *sr_aac_open(int rate, int channels, int bitrate) {
  static const int rates[] = {96000, 88200, 64000, 48000, 44100, 32000};
  SrAac *a = calloc(1, sizeof *a);
  const AVCodec *codec = avcodec_find_encoder(AV_CODEC_ID_AAC);
  if (!a || !codec) goto failed;
  a->channels = channels;
  while (a->rate_index < 5 && rates[a->rate_index] != rate) a->rate_index++;
  a->codec = avcodec_alloc_context3(codec);
  a->frame = av_frame_alloc();
  a->packet = av_packet_alloc();
  if (!a->codec || !a->frame || !a->packet) goto failed;
  a->codec->sample_rate = a->frame->sample_rate = rate;
  a->codec->sample_fmt = AV_SAMPLE_FMT_FLTP;
  a->codec->bit_rate = bitrate;
  av_channel_layout_default(&a->codec->ch_layout, channels);
  if (avcodec_open2(a->codec, codec, NULL) < 0) goto failed;
  a->frame->format = AV_SAMPLE_FMT_FLTP;
  a->frame->nb_samples = a->codec->frame_size;
  av_channel_layout_default(&a->frame->ch_layout, channels);
  if (av_frame_get_buffer(a->frame, 0) < 0) goto failed;
  return a;
failed:
  sr_aac_close(a);
  return NULL;
}

int sr_aac_encode(SrAac *a, const int16_t *pcm, uint8_t *out, int capacity) {
  if (av_frame_make_writable(a->frame) < 0) return -1;
  for (int c = 0; c < a->channels; c++) {
    float *plane = (float *)a->frame->extended_data[c];
    for (int i = 0; i < a->frame->nb_samples; i++) plane[i] = pcm[i * a->channels + c] / 32768.0f;
  }
  if (avcodec_send_frame(a->codec, a->frame) < 0) return -1;
  int result = avcodec_receive_packet(a->codec, a->packet);
  if (result == AVERROR(EAGAIN)) return 0;
  int size = a->packet->size + ADTS;
  if (result < 0 || size > capacity) return -1;
  // AAC-LC without checksum
  const uint8_t header[ADTS] = {0xFF, 0xF1, (uint8_t)(1 << 6 | a->rate_index << 2 | a->channels >> 2),
    (uint8_t)((a->channels & 3) << 6 | size >> 11), (uint8_t)(size >> 3), (uint8_t)((size & 7) << 5 | 0x1F), 0xFC};
  memcpy(out, header, ADTS);
  memcpy(out + ADTS, a->packet->data, a->packet->size);
  av_packet_unref(a->packet);
  return size;
}

void sr_aac_close(SrAac *a) {
  if (!a) return;
  avcodec_free_context(&a->codec);
  av_frame_free(&a->frame);
  av_packet_free(&a->packet);
  free(a);
}
