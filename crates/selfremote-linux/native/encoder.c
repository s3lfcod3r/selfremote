// H.264 with the video unit of the graphics card (VA-API or NVENC), otherwise with OpenH264.
#include "encoder.h"
#include "lazy.h"
#include "software.h"
#include <libavcodec/avcodec.h>
#include <libavutil/hwcontext.h>
#include <libavutil/opt.h>
#include <libswscale/swscale.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#define FIRST_RENDER_NODE 128
#define LAST_RENDER_NODE 135
#define CONVERT_THREADS "4"
#define KEY_NEVER 1000000

struct SrEncoder {
  int source_width, source_height, width, height, fps;
  enum { VAAPI, NVENC, SOFTWARE } kind;
  struct SwsContext *convert;
  AVFrame *source, *picture;
  AVCodecContext *codec;
  AVBufferRef *device;
  AVPacket *packet;
  SrSoftware *software;
  uint8_t *joined;
  int64_t count;
};

static void close_codec(SrEncoder *e) {
  avcodec_free_context(&e->codec);
  av_buffer_unref(&e->device);
}

static AVCodecContext *new_codec(SrEncoder *e, const char *name, int bitrate, enum AVPixelFormat format) {
  const AVCodec *codec = avcodec_find_encoder_by_name(name);
  AVCodecContext *c = codec ? avcodec_alloc_context3(codec) : NULL;
  if (!c) return NULL;
  c->width = e->width;
  c->height = e->height;
  c->time_base = (AVRational){1, e->fps};
  c->framerate = (AVRational){e->fps, 1};
  c->pix_fmt = format;
  c->bit_rate = c->rc_max_rate = bitrate;
  c->rc_buffer_size = bitrate / 4;
  c->gop_size = KEY_NEVER;
  c->max_b_frames = 0;
  c->flags |= AV_CODEC_FLAG_LOW_DELAY;
  c->color_range = AVCOL_RANGE_MPEG;
  c->colorspace = AVCOL_SPC_BT709;
  c->color_primaries = AVCOL_PRI_BT709;
  c->color_trc = AVCOL_TRC_BT709;
  return c;
}

static int open_nvenc(SrEncoder *e, int bitrate) {
  e->codec = new_codec(e, "h264_nvenc", bitrate, AV_PIX_FMT_NV12);
  if (!e->codec) return -1;
  AVDictionary *options = NULL;
  av_dict_set(&options, "preset", "p3", 0);
  av_dict_set(&options, "tune", "ull", 0);
  av_dict_set(&options, "rc", "cbr", 0);
  av_dict_set(&options, "zerolatency", "1", 0);
  av_dict_set(&options, "delay", "0", 0);
  av_dict_set(&options, "forced-idr", "1", 0);
  int result = avcodec_open2(e->codec, NULL, &options);
  av_dict_free(&options);
  if (result < 0) close_codec(e);
  return result;
}

static int open_vaapi_on(SrEncoder *e, int bitrate, const char *node) {
  if (av_hwdevice_ctx_create(&e->device, AV_HWDEVICE_TYPE_VAAPI, node, NULL, 0) < 0) return -1;
  e->codec = new_codec(e, "h264_vaapi", bitrate, AV_PIX_FMT_VAAPI);
  AVBufferRef *frames = av_hwframe_ctx_alloc(e->device);
  if (!e->codec || !frames) goto failed;
  AVHWFramesContext *f = (AVHWFramesContext *)frames->data;
  f->format = AV_PIX_FMT_VAAPI;
  f->sw_format = AV_PIX_FMT_NV12;
  f->width = e->width;
  f->height = e->height;
  f->initial_pool_size = 8;
  if (av_hwframe_ctx_init(frames) < 0) goto failed;
  e->codec->hw_frames_ctx = av_buffer_ref(frames);
  AVDictionary *options = NULL;
  av_dict_set(&options, "async_depth", "1", 0);
  int result = avcodec_open2(e->codec, NULL, &options);
  av_dict_free(&options);
  if (result < 0) goto failed;
  av_buffer_unref(&frames);
  return 0;
failed:
  av_buffer_unref(&frames);
  close_codec(e);
  return -1;
}

static int open_vaapi(SrEncoder *e, int bitrate) {
  if (!sr_lazy_load(LAZY_VA)) return -1;
  for (int i = FIRST_RENDER_NODE; i <= LAST_RENDER_NODE; i++) {
    char node[32];
    snprintf(node, sizeof node, "/dev/dri/renderD%d", i);
    if (access(node, R_OK | W_OK) == 0 && open_vaapi_on(e, bitrate, node) == 0) return 0;
  }
  return -1;
}

static int open_convert(SrEncoder *e) {
  enum AVPixelFormat target = e->kind == SOFTWARE ? AV_PIX_FMT_YUV420P : AV_PIX_FMT_NV12;
  int is_same = e->source_width == e->width && e->source_height == e->height;
  e->convert = sws_alloc_context();
  if (!e->convert) return -1;
  av_opt_set_int(e->convert, "srcw", e->source_width, 0);
  av_opt_set_int(e->convert, "srch", e->source_height, 0);
  av_opt_set_int(e->convert, "src_format", AV_PIX_FMT_BGR0, 0);
  av_opt_set_int(e->convert, "dstw", e->width, 0);
  av_opt_set_int(e->convert, "dsth", e->height, 0);
  av_opt_set_int(e->convert, "dst_format", target, 0);
  av_opt_set_int(e->convert, "sws_flags", is_same ? SWS_FAST_BILINEAR : SWS_BICUBIC, 0);
  av_opt_set(e->convert, "threads", CONVERT_THREADS, 0);
  const int *table = sws_getCoefficients(SWS_CS_ITU709);
  if (sws_init_context(e->convert, NULL, NULL) < 0) return -1;
  sws_setColorspaceDetails(e->convert, table, 1, table, 0, 0, 1 << 16, 1 << 16);
  e->source = av_frame_alloc();
  e->picture = av_frame_alloc();
  if (!e->source || !e->picture) return -1;
  e->picture->format = target;
  e->picture->width = e->width;
  e->picture->height = e->height;
  return av_frame_get_buffer(e->picture, 0);
}

SrEncoder *sr_encoder_open(int source_width, int source_height, int width, int height, int fps, int bitrate, int allow_hardware) {
  av_log_set_level(AV_LOG_QUIET);
  SrEncoder *e = calloc(1, sizeof *e);
  if (!e) return NULL;
  e->source_width = source_width;
  e->source_height = source_height;
  e->width = width;
  e->height = height;
  e->fps = fps;
  if (allow_hardware && open_nvenc(e, bitrate) == 0) e->kind = NVENC;
  else if (allow_hardware && open_vaapi(e, bitrate) == 0) e->kind = VAAPI;
  else {
    e->kind = SOFTWARE;
    e->software = sr_software_open(width, height, fps, bitrate);
  }
  e->packet = av_packet_alloc();
  if ((e->kind == SOFTWARE && !e->software) || !e->packet || open_convert(e) < 0) {
    sr_encoder_close(e);
    return NULL;
  }
  return e;
}

static void keep(void *opaque, uint8_t *data) {
  (void)opaque;
  (void)data;
}

// The picture belongs to the caller; it is only looked at during this call.
static int convert(SrEncoder *e, const uint8_t *bgrx, int stride) {
  AVFrame *s = e->source;
  s->format = AV_PIX_FMT_BGR0;
  s->width = e->source_width;
  s->height = e->source_height;
  s->data[0] = (uint8_t *)bgrx;
  s->linesize[0] = stride;
  s->buf[0] = av_buffer_create(s->data[0], (size_t)stride * e->source_height, keep, NULL, AV_BUFFER_FLAG_READONLY);
  if (!s->buf[0] || av_frame_make_writable(e->picture) < 0) return -1;
  int result = sws_scale_frame(e->convert, e->picture, s);
  av_frame_unref(s);
  return result < 0 ? -1 : 0;
}

static int has_parameters(const uint8_t *data, size_t size) {
  for (size_t i = 0; i + 3 < size && i < 256; i++)
    if (data[i] == 0 && data[i + 1] == 0 && data[i + 2] == 1 && (data[i + 3] & 31) == 7) return 1;
  return 0;
}

// Some drivers leave out what a decoder needs to start.
static int finish(SrEncoder *e, SrPacket *out) {
  AVPacket *p = e->packet;
  *out = (SrPacket){p->data, (size_t)p->size, !!(p->flags & AV_PKT_FLAG_KEY)};
  int extra = e->codec->extradata_size;
  if (!out->is_key || extra <= 0 || has_parameters(p->data, p->size)) return 0;
  free(e->joined);
  e->joined = malloc((size_t)extra + p->size);
  if (!e->joined) return -1;
  memcpy(e->joined, e->codec->extradata, extra);
  memcpy(e->joined + extra, p->data, p->size);
  out->data = e->joined;
  out->size = (size_t)extra + p->size;
  return 0;
}

static int encode_hardware(SrEncoder *e, int want_key, SrPacket *out) {
  AVFrame *frame = e->picture, *uploaded = NULL;
  if (e->kind == VAAPI) {
    uploaded = av_frame_alloc();
    if (!uploaded || av_hwframe_get_buffer(e->codec->hw_frames_ctx, uploaded, 0) < 0 ||
        av_hwframe_transfer_data(uploaded, frame, 0) < 0) {
      av_frame_free(&uploaded);
      return -1;
    }
    frame = uploaded;
  }
  frame->pts = e->count;
  frame->pict_type = want_key || e->count == 0 ? AV_PICTURE_TYPE_I : AV_PICTURE_TYPE_NONE;
  frame->color_range = AVCOL_RANGE_MPEG;
  frame->colorspace = AVCOL_SPC_BT709;
  int result = avcodec_send_frame(e->codec, frame);
  av_frame_free(&uploaded);
  if (result < 0) return -1;
  av_packet_unref(e->packet);
  result = avcodec_receive_packet(e->codec, e->packet);
  if (result == AVERROR(EAGAIN)) return 1;
  return result < 0 ? -1 : finish(e, out);
}

int sr_encoder_encode(SrEncoder *e, const uint8_t *bgrx, int stride, int want_key, SrPacket *out) {
  if (convert(e, bgrx, stride) < 0) return -1;
  int result = e->kind == SOFTWARE
    ? sr_software_encode(e->software, (const uint8_t *const *)e->picture->data, e->picture->linesize, e->count * 1000 / e->fps,
        want_key || e->count == 0, out)
    : encode_hardware(e, want_key, out);
  e->count++;
  return result;
}

int sr_encoder_set_bitrate(SrEncoder *e, int bitrate) {
  if (e->kind == SOFTWARE) return sr_software_set_bitrate(e->software, bitrate);
  if (e->kind == VAAPI) return -1;
  // NVENC compares these with every picture.
  e->codec->bit_rate = e->codec->rc_max_rate = bitrate;
  e->codec->rc_buffer_size = bitrate / 4;
  return 0;
}

const char *sr_encoder_name(const SrEncoder *e) {
  return e->kind == SOFTWARE ? "openh264" : e->kind == VAAPI ? "vaapi" : "nvenc";
}

void sr_encoder_close(SrEncoder *e) {
  if (!e) return;
  close_codec(e);
  sr_software_close(e->software);
  sws_freeContext(e->convert);
  av_frame_free(&e->source);
  av_frame_free(&e->picture);
  av_packet_free(&e->packet);
  free(e->joined);
  free(e);
}
