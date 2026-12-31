// Pictures and pointer of a shared screen from PipeWire.
#include "lazy.h"
#include <pipewire/pipewire.h>
#include <spa/param/video/format-utils.h>
#include <spa/param/video/raw.h>
#include <spa/utils/result.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#define MAX_POINTER 384

typedef struct {
  void *context;
  void (*picture)(void *context, const uint8_t *bgrx, int stride, int width, int height);
  // `bitmap` is NULL while the shape stays the same, `id` 0 when there is no pointer.
  void (*pointer)(void *context, int hot_x, int hot_y, int width, int height, int stride, int is_bgra, const uint8_t *bitmap);
  void (*ended)(void *context);
} SrCastEvents;

typedef struct {
  SrCastEvents events;
  struct pw_thread_loop *loop;
  struct pw_context *context;
  struct pw_core *core;
  struct pw_stream *stream;
  struct spa_hook listener;
  struct spa_video_info_raw format;
  uint8_t *swapped;
} SrCast;

static void on_state(void *data, enum pw_stream_state old, enum pw_stream_state state, const char *error) {
  SrCast *c = data;
  (void)old;
  (void)error;
  if (state == PW_STREAM_STATE_ERROR || state == PW_STREAM_STATE_UNCONNECTED) c->events.ended(c->events.context);
}

static void on_format(void *data, uint32_t id, const struct spa_pod *param) {
  SrCast *c = data;
  if (!param || id != SPA_PARAM_Format || spa_format_video_raw_parse(param, &c->format) < 0) return;
  free(c->swapped);
  c->swapped = NULL;
  uint8_t space[1024];
  struct spa_pod_builder b = SPA_POD_BUILDER_INIT(space, sizeof space);
  const struct spa_pod *params[2];
  // Only memory that can be read directly.
  params[0] = spa_pod_builder_add_object(&b, SPA_TYPE_OBJECT_ParamBuffers, SPA_PARAM_Buffers,
    SPA_PARAM_BUFFERS_buffers, SPA_POD_CHOICE_RANGE_Int(4, 2, 8),
    SPA_PARAM_BUFFERS_dataType, SPA_POD_CHOICE_FLAGS_Int(1 << SPA_DATA_MemPtr | 1 << SPA_DATA_MemFd));
#define POINTER_SIZE(n) (int)(sizeof(struct spa_meta_cursor) + sizeof(struct spa_meta_bitmap) + (n) * (n) * 4)
  params[1] = spa_pod_builder_add_object(&b, SPA_TYPE_OBJECT_ParamMeta, SPA_PARAM_Meta,
    SPA_PARAM_META_type, SPA_POD_Id(SPA_META_Cursor),
    SPA_PARAM_META_size, SPA_POD_CHOICE_RANGE_Int(POINTER_SIZE(64), POINTER_SIZE(1), POINTER_SIZE(MAX_POINTER)));
  pw_stream_update_params(c->stream, params, 2);
}

static void take_pointer(SrCast *c, struct spa_buffer *buffer) {
  struct spa_meta_cursor *m = spa_buffer_find_meta_data(buffer, SPA_META_Cursor, sizeof *m);
  if (!m || !spa_meta_cursor_is_valid(m) || !m->bitmap_offset) return;
  struct spa_meta_bitmap *bitmap = SPA_MEMBER(m, m->bitmap_offset, struct spa_meta_bitmap);
  uint32_t w = bitmap->size.width, h = bitmap->size.height;
  if (!w || !h || w > MAX_POINTER || h > MAX_POINTER || bitmap->stride < (int)w * 4 || !bitmap->offset) return;
  c->events.pointer(c->events.context, m->hotspot.x, m->hotspot.y, w, h, bitmap->stride,
    bitmap->format == SPA_VIDEO_FORMAT_BGRA, SPA_MEMBER(bitmap, bitmap->offset, uint8_t));
}

static void take_picture(SrCast *c, struct spa_buffer *buffer) {
  struct spa_data *d = &buffer->datas[0];
  int width = c->format.size.width, height = c->format.size.height;
  if (!d->data || !d->chunk->size || (d->chunk->flags & SPA_CHUNK_FLAG_CORRUPTED) || !width || !height) return;
  int stride = d->chunk->stride ? d->chunk->stride : width * 4;
  uint64_t end = (uint64_t)d->chunk->offset + (uint64_t)stride * (height - 1) + (uint64_t)width * 4;
  if (stride < width * 4 || end > d->maxsize) return;
  const uint8_t *from = SPA_MEMBER(d->data, d->chunk->offset, uint8_t);
  if (c->format.format == SPA_VIDEO_FORMAT_RGBx || c->format.format == SPA_VIDEO_FORMAT_RGBA) {
    if (!c->swapped && !(c->swapped = malloc((size_t)width * height * 4))) return;
    for (int y = 0; y < height; y++) {
      const uint32_t *in = (const uint32_t *)(from + (size_t)y * stride);
      uint32_t *out = (uint32_t *)c->swapped + (size_t)y * width;
      for (int x = 0; x < width; x++) out[x] = (in[x] & 0xFF00FF00) | (in[x] & 0xFF) << 16 | (in[x] >> 16 & 0xFF);
    }
    from = c->swapped;
    stride = width * 4;
  }
  c->events.picture(c->events.context, from, stride, width, height);
}

static void on_process(void *data) {
  SrCast *c = data;
  struct pw_buffer *newest = NULL, *b;
  while ((b = pw_stream_dequeue_buffer(c->stream))) {
    if (newest) {
      take_pointer(c, newest->buffer);
      pw_stream_queue_buffer(c->stream, newest);
    }
    newest = b;
  }
  if (!newest) return;
  take_pointer(c, newest->buffer);
  take_picture(c, newest->buffer);
  pw_stream_queue_buffer(c->stream, newest);
}

static const struct pw_stream_events stream_events = {
  PW_VERSION_STREAM_EVENTS, .state_changed = on_state, .param_changed = on_format, .process = on_process};

void sr_cast_close(SrCast *c) {
  if (!c) return;
  if (c->loop) pw_thread_loop_stop(c->loop);
  if (c->stream) pw_stream_destroy(c->stream);
  if (c->core) pw_core_disconnect(c->core);
  if (c->context) pw_context_destroy(c->context);
  if (c->loop) pw_thread_loop_destroy(c->loop);
  free(c->swapped);
  free(c);
}

static int connect_stream(SrCast *c, uint32_t node) {
  uint8_t space[1024];
  struct spa_pod_builder b = SPA_POD_BUILDER_INIT(space, sizeof space);
  const struct spa_pod *params[1];
  params[0] = spa_pod_builder_add_object(&b, SPA_TYPE_OBJECT_Format, SPA_PARAM_EnumFormat,
    SPA_FORMAT_mediaType, SPA_POD_Id(SPA_MEDIA_TYPE_video),
    SPA_FORMAT_mediaSubtype, SPA_POD_Id(SPA_MEDIA_SUBTYPE_raw),
    SPA_FORMAT_VIDEO_format, SPA_POD_CHOICE_ENUM_Id(5, SPA_VIDEO_FORMAT_BGRx, SPA_VIDEO_FORMAT_BGRx,
      SPA_VIDEO_FORMAT_BGRA, SPA_VIDEO_FORMAT_RGBx, SPA_VIDEO_FORMAT_RGBA),
    SPA_FORMAT_VIDEO_size, SPA_POD_CHOICE_RANGE_Rectangle(&SPA_RECTANGLE(1920, 1080), &SPA_RECTANGLE(1, 1), &SPA_RECTANGLE(16384, 16384)),
    SPA_FORMAT_VIDEO_framerate, SPA_POD_CHOICE_RANGE_Fraction(&SPA_FRACTION(60, 1), &SPA_FRACTION(0, 1), &SPA_FRACTION(240, 1)));
  return pw_stream_connect(c->stream, PW_DIRECTION_INPUT, node,
    PW_STREAM_FLAG_AUTOCONNECT | PW_STREAM_FLAG_MAP_BUFFERS, params, 1);
}

// Takes over `fd` in any case.
SrCast *sr_cast_open(int fd, uint32_t node, const SrCastEvents *events) {
  SrCast *c = sr_lazy_load(LAZY_PIPEWIRE) ? calloc(1, sizeof *c) : NULL;
  if (!c) {
    close(fd);
    return NULL;
  }
  c->events = *events;
  pw_init(NULL, NULL);
  c->loop = pw_thread_loop_new("selfremote-screen", NULL);
  c->context = c->loop ? pw_context_new(pw_thread_loop_get_loop(c->loop), NULL, 0) : NULL;
  if (!c->context) {
    close(fd);
    goto failed;
  }
  c->core = pw_context_connect_fd(c->context, fd, NULL, 0);
  if (!c->core) goto failed;
  c->stream = pw_stream_new(c->core, "SelfRemote", pw_properties_new(
    PW_KEY_MEDIA_TYPE, "Video", PW_KEY_MEDIA_CATEGORY, "Capture", PW_KEY_MEDIA_ROLE, "Screen", NULL));
  if (!c->stream) goto failed;
  pw_stream_add_listener(c->stream, &c->listener, &stream_events, c);
  if (connect_stream(c, node) < 0 || pw_thread_loop_start(c->loop) < 0) goto failed;
  return c;
failed:
  sr_cast_close(c);
  return NULL;
}
