// Starts the core like the program does and waits until it has a number that can be reached.
//   core-check <address> <root>
#include "selfremote_core.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

enum { TRIES = 300, PAUSE_US = 100000, NETWORK_REACHABLE = 1 };

static void ignore(void *context, const char *text) {
    (void)context;
    (void)text;
}

static int stop(const char *problem) {
    fprintf(stderr, "core-check: %s\n", problem);
    return 1;
}

int main(int count, char **words) {
    char pin[32] = {0};
    if (count != 3) return stop("needs address and root");
    if (selfremote_set_app_dirs("/dev/null", "/dev/null") != 0) return stop("the folders were not taken");
    if (selfremote_help_runtime_create() != NULL) return stop("a runtime without a server");
    if (selfremote_help_set_server("https://user@help.example.net", words[2]) != 0) return stop("a bad address was taken");
    selfremote_help_set_device_name("core-check");
    if (selfremote_help_set_server(words[1], words[2]) != 1) return stop("the server was not taken");

    SelfRemoteRuntime *runtime = selfremote_help_runtime_create();
    if (runtime == NULL) return stop("no runtime");
    if (selfremote_set_remote_tool_policy(runtime, false, false, "") != 0) return stop("files and command line are not closed");
    if (selfremote_start_host(runtime, 1, pin, sizeof pin, ignore, NULL, ignore, NULL) == 0) return stop("the host did not start");

    uint64_t status = 0;
    for (int i = 0; i < TRIES; i++) {
        status = selfremote_help_status(runtime);
        if (((status >> 8) & 3) == NETWORK_REACHABLE) break;
        usleep(PAUSE_US);
    }
    if (((status >> 8) & 3) != NETWORK_REACHABLE) return stop("the server was not reached");
    if ((status & 31) != 0) return stop("something is open without a question");

    char *identity = selfremote_get_identity_json(runtime);
    int has_number = identity != NULL && strstr(identity, "\"device_code\"") != NULL;
    selfremote_free_string(identity);
    if (!has_number) return stop("there is no number");
    puts("core-check: reachable, nothing open");
    fflush(stdout);
    // Time for the test to look at the server.
    sleep(2);
    selfremote_stop_host(runtime);
    selfremote_runtime_destroy(runtime);
    return 0;
}
