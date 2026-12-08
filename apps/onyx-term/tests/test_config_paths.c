#include "config/paths.h"

#include <stdlib.h>
#include <unistd.h>

#include "test_framework.h"
#include "util/fsutil.h"
#include "util/xalloc.h"

static void test_new_config_root_and_legacy_fallback(int *run, int *failed) {
    char template[] = "/tmp/onyx_term_paths_XXXXXX";
    char *scratch = mkdtemp(template);
    CHECK(run, failed, scratch != NULL);
    if (!scratch) return;

    const char *old_env = getenv("XDG_CONFIG_HOME");
    char *saved_env = old_env ? xstrdup(old_env) : NULL;
    setenv("XDG_CONFIG_HOME", scratch, 1);

    char *expected = join_path(scratch, "onyx/term");
    char *actual = config_dir();
    CHECK_STR_EQ(run, failed, actual, expected);
    free(actual);

    char *legacy = join_path(scratch, "onyx-shell");
    CHECK(run, failed, mkdir_recursive(legacy));
    actual = config_dir();
    CHECK_STR_EQ(run, failed, actual, legacy);
    free(actual);

    CHECK(run, failed, mkdir_recursive(expected));
    actual = config_dir();
    CHECK_STR_EQ(run, failed, actual, expected);
    free(actual);

    free(expected);
    free(legacy);
    if (saved_env) {
        setenv("XDG_CONFIG_HOME", saved_env, 1);
        free(saved_env);
    } else {
        unsetenv("XDG_CONFIG_HOME");
    }
}

void run_config_paths_tests(int *run, int *failed) {
    test_new_config_root_and_legacy_fallback(run, failed);
}
