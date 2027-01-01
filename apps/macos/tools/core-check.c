// Starts the core like the program does and waits until it has a number that can be reached.
//   core-check <address> <root>
//   core-check <address> <root> <folder>    only for the session test: says yes to everybody and lets files that are
//                                           meant for a window into the folder. Shows that the test would notice one.
//   core-check <address> <root> <folder> <events>    stands in for a computer that is helped: writes down what the
//                                           admin program sends and offers the folder and a command line. The test
//                                           answers its questions with letters: f yes to files, F no, t and T for
//                                           the command line, i/I facts, r/R restart, e/E administrator rights.
//                                           x calls a restart off, c writes into the chat, q ends.
#include "selfremote_core.h"
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

enum { TRIES = 300, PAUSE_US = 100000, NETWORK_REACHABLE = 1, ASKING = 1, OVER = 3, VIEW_AND_CONTROL = 2 };

static void ignore(void *context, const char *text) {
    (void)context;
    (void)text;
}

static FILE *events;
static volatile int has_copied;
static volatile int is_asked_for_host;

static const char *const HOST = "{\"kind\":\"host\",\"can_chat\":true,\"can_draw\":true,\"can_info\":true,\"can_restart\":true,"
    "\"can_elevate\":true,\"is_elevated\":false,\"screen\":1,\"wake_macs\":[],\"screens\":["
    "{\"id\":1,\"name\":\"First\",\"width\":1920,\"height\":1080,\"is_main\":true},"
    "{\"id\":2,\"name\":\"Second\",\"width\":1280,\"height\":1024,\"is_main\":false}]}";
static const char *const FACTS = "{\"kind\":\"answer\",\"what\":\"info\",\"outcome\":\"done\",\"facts\":{\"system\":\"Testsystem 1\","
    "\"computer\":\"Testgeraet\",\"processor\":\"Testprozessor\",\"memory_bytes\":8589934592,\"memory_free_bytes\":4294967296,"
    "\"disks\":[{\"name\":\"C:\",\"total_bytes\":1000000000,\"free_bytes\":500000000}],\"running_s\":7200}}";

// One line for every event, as the core hands it over.
static void write_down(void *context, const char *text) {
    (void)context;
    fprintf(events, "%s\n", text);
    fflush(events);
    // Something is copied over there, so there is something new for the other side.
    if (strstr(text, "\"type\":\"key\"") && strstr(text, "\"key_code\":8,") && strstr(text, "\"is_down\":true")) {
        has_copied = 1;
    }
    if (strstr(text, "\"type\":\"assist\"") && strstr(text, "\"what\":\"host\"")) is_asked_for_host = 1;
}

static int stop(const char *problem) {
    fprintf(stderr, "core-check: %s\n", problem);
    return 1;
}

// Ends with the session, at the latest after a minute.
static void say_yes(SelfRemoteRuntime *runtime) {
    for (int i = 0; i < 2 * TRIES; i++) {
        uint64_t status = selfremote_help_status(runtime);
        if ((status & 3) == ASKING) selfremote_help_answer(runtime, (uint32_t)(status >> 32), VIEW_AND_CONTROL);
        // Does nothing as long as nobody asks for files.
        if (selfremote_help_set_tool(runtime, 1, true) == 0) fputs("core-check: files allowed\n", stderr);
        if ((status & 3) == OVER) return;
        usleep(PAUSE_US);
    }
}

// A small letter says yes and does it, a big one says no.
static void answer(SelfRemoteRuntime *runtime, char letter) {
    static const struct { char letter; unsigned char tool; const char *what; } ALL[] = {{'i', 3, "info"}, {'r', 4, "restart"}, {'e', 5, "elevate"}};
    for (size_t i = 0; i < sizeof ALL / sizeof ALL[0]; i++) {
        int is_yes = letter == ALL[i].letter;
        if (!is_yes && letter != ALL[i].letter - 'a' + 'A') continue;
        // Without a question there is nothing to answer.
        if (selfremote_help_set_tool(runtime, ALL[i].tool, is_yes) != 0) return;
        char text[160];
        // Nobody has this number, so the admin program keeps calling it.
        snprintf(text, sizeof text, "{\"kind\":\"answer\",\"what\":\"%s\",\"outcome\":\"%s\"%s}", ALL[i].what, is_yes ? "done" : "denied",
                 is_yes && letter == 'r' ? ",\"number\":\"100000002\"" : "");
        selfremote_send_assist_json(runtime, is_yes && letter == 'i' ? FACTS : text);
    }
}

static void obey(SelfRemoteRuntime *runtime) {
    fcntl(STDIN_FILENO, F_SETFL, O_NONBLOCK);
    for (;;) {
        uint64_t status = selfremote_help_status(runtime);
        if ((status & 3) == ASKING) selfremote_help_answer(runtime, (uint32_t)(status >> 32), VIEW_AND_CONTROL);
        if (has_copied) {
            has_copied = 0;
            selfremote_send_clipboard_text(runtime, "from-core-check", "von dort \xc3\xa4\xc3\xb6\xc3\xbc");
        }
        if (is_asked_for_host) {
            is_asked_for_host = 0;
            selfremote_send_assist_json(runtime, HOST);
        }
        char letter = 0;
        ssize_t got = read(STDIN_FILENO, &letter, 1);
        if (got == 0 || letter == 'q') return;
        if (letter == 'f' || letter == 'F') selfremote_help_set_tool(runtime, 1, letter == 'f');
        if (letter == 't' || letter == 'T') selfremote_help_set_tool(runtime, 2, letter == 't');
        answer(runtime, letter);
        if (letter == 'c') selfremote_send_assist_json(runtime, "{\"kind\":\"text\",\"text\":\"chat from there\"}");
        if (letter == 'x') selfremote_send_assist_json(runtime, "{\"kind\":\"answer\",\"what\":\"restart\",\"outcome\":\"failed\"}");
        usleep(PAUSE_US);
    }
}

int main(int count, char **words) {
    char pin[32] = {0};
    if (count < 3 || count > 5) return stop("needs address and root");
    const char *folder = count > 3 ? words[3] : "/dev/null";
    if (selfremote_set_app_dirs(folder, folder) != 0) return stop("the folders were not taken");
    if (selfremote_help_runtime_create() != NULL) return stop("a runtime without a server");
    if (selfremote_help_set_server("https://user@help.example.net", words[2]) != 0) return stop("a bad address was taken");
    selfremote_help_set_device_name("core-check");
    if (selfremote_help_set_server(words[1], words[2]) != 1) return stop("the server was not taken");

    SelfRemoteRuntime *runtime = selfremote_help_runtime_create();
    if (runtime == NULL) return stop("no runtime");
    // Even an offered tool stays shut until somebody says yes.
    int offers = count == 5;
    if (selfremote_set_remote_tool_policy(runtime, offers, offers, offers ? folder : "") != 0) return stop("the tools were not set");
    if (offers && (events = fopen(words[4], "w")) == NULL) return stop("the events cannot be written");
    if (selfremote_start_host(runtime, 1, pin, sizeof pin, offers ? write_down : ignore, NULL, ignore, NULL) == 0) return stop("the host did not start");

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
    if (offers) obey(runtime); else if (count == 4) say_yes(runtime); else sleep(2);
    selfremote_stop_host(runtime);
    selfremote_runtime_destroy(runtime);
    return 0;
}
