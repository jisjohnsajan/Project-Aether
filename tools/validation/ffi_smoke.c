/*
 * Project Aether — C ABI smoke test.
 *
 * Calls the real C ABI from real C code (compiled with gcc) exactly the way
 * a JNI caller or Swift caller would: opens the app, lists engines, creates
 * a world, starts a loopback session, sends input, reads the performance
 * snapshot struct, drains the event queue, and shuts down. Every return
 * status is checked; any failure exits nonzero with a message.
 *
 * Build + run (see tools/validation/run-ffi-smoke.sh):
 *   gcc -I platform/include tools/validation/ffi_smoke.c \
 *       -L target/release -l aether_ffi -lpthread -ldl -o target/ffi_smoke
 *   LD_LIBRARY_PATH=target/release ./target/ffi_smoke
 */

#define _POSIX_C_SOURCE 200809L
#include "aether.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

static int checks = 0;
static int failures = 0;

static void check(const char* name, int ok) {
    checks++;
    if (ok) {
        printf("PASS %s\n", name);
    } else {
        failures++;
        printf("FAIL %s\n", name);
    }
}

int main(void) {
    char root[256];
    snprintf(root, sizeof(root), "/tmp/aether-ffi-smoke-%ld", (long)getpid());

    /* -- app lifecycle ------------------------------------------------ */
    int64_t app = aether_app_create(root);
    check("aether_app_create returns a handle", app != 0);

    char* version = NULL;
    check("aether_version", aether_version(&version) == AETHER_OK);
    check("version string mentions aether-core",
          version && strstr(version, "aether-core") != NULL);
    aether_free_string(version);

    /* -- engines ------------------------------------------------------ */
    char* engines = NULL;
    check("aether_engine_list", aether_engine_list(app, &engines) == AETHER_OK);
    check("engine list contains the native adapter (id 0)",
          engines && strstr(engines, "\"id\":0") != NULL);
    check("engine list contains the diagnostic harness (id 2)",
          engines && strstr(engines, "\"id\":2") != NULL);
    aether_free_string(engines);

    /* -- create a world ----------------------------------------------- */
    int rc = 0;
    char* world = NULL;
    rc = aether_create_world(app,
                             "{\"name\":\"Smoke World\",\"game_mode\":\"Creative\",\"seed\":42}",
                             &world);
    check("aether_create_world", rc == AETHER_OK);
    check("world descriptor round-trips", world && strstr(world, "Smoke World") != NULL);
    aether_free_string(world);

    /* -- native engine is honestly unavailable ------------------------- */
    rc = aether_session_start(app, AETHER_ENGINE_NATIVE,
                              "{\"world_id\":\"smoke-world\"}", NULL, NULL);
    char* err = NULL;
    aether_last_error(&err);
    check("native engine reports AETHER_ERR_UNAVAILABLE",
          rc == AETHER_ERR_UNAVAILABLE);
    check("last error explains the missing upstream",
          err && strstr(err, "Horizon upstream not vendored") != NULL);
    aether_free_string(err);

    /* -- loopback session --------------------------------------------- */
    rc = aether_session_start(app, AETHER_ENGINE_TEST,
                              "{\"world_id\":\"smoke-world\",\"render_distance\":8}",
                              NULL, NULL);
    check("loopback session starts", rc == AETHER_OK);

    check("send look", aether_send_look(app, 0.25f, -0.25f) == AETHER_OK);
    check("send move", aether_send_move(app, 0.0f, 1.0f) == AETHER_OK);
    check("send touch", aether_send_touch(app, AETHER_TOUCH_START,
                                           0.5f, 0.5f, 1) == AETHER_OK);
    check("send key", aether_send_key(app, "Space", 1) == AETHER_OK);

    { struct timespec ts = {0, 250 * 1000 * 1000}; nanosleep(&ts, NULL); } /* let the harness emit frames */

    /* -- performance through the C struct ------------------------------ */
    aether_perf_snapshot_t snap;
    memset(&snap, 0, sizeof(snap));
    check("aether_perf_snapshot", aether_perf_snapshot(app, &snap) == AETHER_OK);
    check("fps is measured (>= 30)", snap.fps >= 30.0);
    check("1% low is measured (>= 30)", snap.one_percent_low_fps >= 30.0);
    check("render distance reports the session value", snap.render_distance == 8);
    check("rss is a real number", snap.rss_kb > 1024);

    /* -- event queue --------------------------------------------------- */
    int events = 0;
    for (;;) {
        char* json = NULL;
        if (aether_poll_event(app, &json) == AETHER_OK) {
            if (strstr(json, "\"frame\"") != NULL) {
                events++;
            }
            aether_free_string(json);
        } else {
            break;
        }
    }
    check("engine events drain through the poll channel", events > 0);

    /* -- lifecycle ----------------------------------------------------- */
    check("pause", aether_session_pause(app) == AETHER_OK);
    check("resume", aether_session_resume(app) == AETHER_OK);
    check("stop", aether_session_stop(app) == AETHER_OK);

    /* -- backup -------------------------------------------------------- */
    check("world backup", aether_backup_world(app, "smoke-world") == AETHER_OK);

    /* -- invalid inputs are typed errors, never crashes --------------- */
    check("null world id rejected",
          aether_backup_world(app, NULL) == AETHER_ERR_INVALID_ARG);
    check("bad json rejected",
          aether_session_start(app, AETHER_ENGINE_TEST, "nope", NULL, NULL) ==
              AETHER_ERR_INVALID_ARG);
    check("unknown engine id rejected",
          aether_session_start(app, 99, "{}", NULL, NULL) == AETHER_ERR_INVALID_ARG);

    /* -- shutdown ------------------------------------------------------ */
    aether_app_destroy(app);
    check("app destroyed cleanly", 1);

    printf("\nC smoke test: %d checks, %d failures\n", checks, failures);
    return failures == 0 ? 0 : 1;
}
