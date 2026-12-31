#ifndef _GNU_SOURCE
#define _GNU_SOURCE
#endif
#include "lazy.h"
#include <dlfcn.h>
#include <pthread.h>
#include <stddef.h>

// Written by build.rs: names of the functions, places for their addresses, and jumps to them.
#include "lazy_table.h"

static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static int state[LAZY_COUNT]; // 0 not tried, 1 there, -1 missing

static int load(int library) {
  void *handles[2] = {NULL, NULL};
  for (int i = 0; i < 2 && lazy_files[library][i]; i++) {
    handles[i] = dlopen(lazy_files[library][i], RTLD_NOW | RTLD_GLOBAL);
    if (!handles[i]) return -1;
  }
  for (int i = lazy_first[library]; i < lazy_first[library + 1]; i++) {
    void *found = NULL;
    for (int h = 0; h < 2 && !found; h++)
      if (handles[h]) found = dlsym(handles[h], lazy_names[i]);
    if (!found) return -1;
    lazy_slots[i] = found;
  }
  return 1;
}

int sr_lazy_load(int library) {
  pthread_mutex_lock(&lock);
  if (!state[library]) state[library] = load(library);
  int found = state[library] == 1;
  pthread_mutex_unlock(&lock);
  return found;
}
