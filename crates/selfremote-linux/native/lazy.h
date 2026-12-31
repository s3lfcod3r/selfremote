// Libraries that belong to the computer (graphics, sound, screen sharing) are opened when they are
// needed, never at the start. A computer without them still runs the program.
#pragma once
enum { LAZY_VA, LAZY_PIPEWIRE, LAZY_PULSE, LAZY_COUNT };
// 1 when every function was found. Nothing of that library may be called otherwise.
int sr_lazy_load(int library);
