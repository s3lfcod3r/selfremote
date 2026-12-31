// OpenH264: works on every computer, and changes its bitrate while it runs.
#include "software.h"
#include <cstring>
#include <vector>
#include <wels/codec_api.h>

static const int kThreads = 4;
static const int kMaxQp = 42;

struct SrSoftware {
  ISVCEncoder *encoder;
  int width, height;
  std::vector<uint8_t> data;
};

static void describe(SEncParamExt &p, int width, int height, int fps, int bitrate) {
  p.iUsageType = SCREEN_CONTENT_REAL_TIME;
  p.iPicWidth = width;
  p.iPicHeight = height;
  p.fMaxFrameRate = (float)fps;
  p.iTargetBitrate = bitrate;
  p.iMaxBitrate = UNSPECIFIED_BIT_RATE;
  p.iRCMode = RC_BITRATE_MODE;
  p.bEnableFrameSkip = false;
  p.iMaxQp = kMaxQp;
  p.iComplexityMode = LOW_COMPLEXITY;
  p.uiIntraPeriod = 0;
  p.iMultipleThreadIdc = kThreads;
  p.bEnableSceneChangeDetect = false;
  p.bEnableBackgroundDetection = true;
  p.bEnableAdaptiveQuant = false;
  p.eSpsPpsIdStrategy = CONSTANT_ID;
  SSpatialLayerConfig &l = p.sSpatialLayers[0];
  l.iVideoWidth = width;
  l.iVideoHeight = height;
  l.fFrameRate = (float)fps;
  l.iSpatialBitrate = bitrate;
  l.iMaxSpatialBitrate = UNSPECIFIED_BIT_RATE;
  l.uiProfileIdc = PRO_BASELINE;
  l.sSliceArgument.uiSliceMode = SM_FIXEDSLCNUM_SLICE;
  l.sSliceArgument.uiSliceNum = kThreads;
  l.bVideoSignalTypePresent = true;
  l.uiVideoFormat = VF_UNDEF;
  l.bFullRange = false;
  l.bColorDescriptionPresent = true;
  l.uiColorPrimaries = CP_BT709;
  l.uiTransferCharacteristics = TRC_BT709;
  l.uiColorMatrix = CM_BT709;
}

SrSoftware *sr_software_open(int width, int height, int fps, int bitrate) {
  ISVCEncoder *encoder = nullptr;
  if (WelsCreateSVCEncoder(&encoder) != 0 || !encoder) return nullptr;
  int quiet = WELS_LOG_QUIET;
  encoder->SetOption(ENCODER_OPTION_TRACE_LEVEL, &quiet);
  SEncParamExt p;
  encoder->GetDefaultParams(&p);
  describe(p, width, height, fps, bitrate);
  if (encoder->InitializeExt(&p) != 0) {
    WelsDestroySVCEncoder(encoder);
    return nullptr;
  }
  int format = videoFormatI420;
  encoder->SetOption(ENCODER_OPTION_DATAFORMAT, &format);
  return new SrSoftware{encoder, width, height, {}};
}

int sr_software_encode(SrSoftware *s, const uint8_t *const *planes, const int *strides, int64_t ms, int want_key, SrPacket *out) {
  SSourcePicture picture{};
  picture.iColorFormat = videoFormatI420;
  picture.iPicWidth = s->width;
  picture.iPicHeight = s->height;
  picture.uiTimeStamp = ms;
  for (int i = 0; i < 3; i++) {
    picture.pData[i] = const_cast<uint8_t *>(planes[i]);
    picture.iStride[i] = strides[i];
  }
  if (want_key) s->encoder->ForceIntraFrame(true);
  SFrameBSInfo info{};
  if (s->encoder->EncodeFrame(&picture, &info) != cmResultSuccess) return -1;
  if (info.eFrameType == videoFrameTypeSkip || info.eFrameType == videoFrameTypeInvalid) return 1;
  s->data.clear();
  for (int i = 0; i < info.iLayerNum; i++) {
    const SLayerBSInfo &layer = info.sLayerInfo[i];
    int size = 0;
    for (int n = 0; n < layer.iNalCount; n++) size += layer.pNalLengthInByte[n];
    s->data.insert(s->data.end(), layer.pBsBuf, layer.pBsBuf + size);
  }
  out->data = s->data.data();
  out->size = s->data.size();
  out->is_key = info.eFrameType == videoFrameTypeIDR;
  return s->data.empty() ? 1 : 0;
}

int sr_software_set_bitrate(SrSoftware *s, int bitrate) {
  SBitrateInfo info;
  info.iLayer = SPATIAL_LAYER_ALL;
  info.iBitrate = bitrate;
  return s->encoder->SetOption(ENCODER_OPTION_BITRATE, &info) == 0 ? 0 : -1;
}

void sr_software_close(SrSoftware *s) {
  if (!s) return;
  s->encoder->Uninitialize();
  WelsDestroySVCEncoder(s->encoder);
  delete s;
}
