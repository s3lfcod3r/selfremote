#pragma once
#include "encoder.h"
#ifdef __cplusplus
extern "C" {
#endif
typedef struct SrSoftware SrSoftware;
SrSoftware *sr_software_open(int width, int height, int fps, int bitrate);
int sr_software_encode(SrSoftware *s, const uint8_t *const *planes, const int *strides, int64_t ms, int want_key, SrPacket *out);
int sr_software_set_bitrate(SrSoftware *s, int bitrate);
void sr_software_close(SrSoftware *s);
#ifdef __cplusplus
}
#endif
