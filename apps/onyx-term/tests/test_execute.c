#include "shell/execute.h"

#include <stdlib.h>
#include <unistd.h>

#include "config/paths.h"
#include "config/plugin_loader.h"
#include "test_framework.h"
#include "util/fsutil.h"
#include "util/strlist.h"
#include "util/xalloc.h"

static void test_needs_full_shell(int *run, int *failed) {
    CHECK(run, failed, !execute_needs_full_shell("cd /tmp"));
    CHECK(run, failed, !execute_needs_full_shell("ls -la"));
    CHECK(run, failed, execute_needs_full_shell("cd /tmp && ls"));
    CHECK(run, failed, execute_needs_full_shell("ls | grep foo"));
    CHECK(run, failed, execute_needs_full_shell("echo hi; echo bye"));
    CHECK(run, failed, execute_needs_full_shell("echo $HOME"));
    CHECK(run, failed, execute_needs_full_shell("cat file.txt > out.txt"));

    /* Shell metacharacters inside quotes are literal arguments, not
     * operators -- a quoted `cd "foo;bar"` is still a single-target
     * cd and should stay on the builtin fast path. */
    CHECK(run, failed, !execute_needs_full_shell("cd \"foo;bar\""));
    CHECK(run, failed, !execute_needs_full_shell("echo 'a && b'"));
}

static void test_only_explicitly_enabled_plugins_are_sourced(int *run, int *failed) {
    char template[] = "/tmp/onyx_term_plugin_exec_XXXXXX";
    char *scratch = mkdtemp(template);
    CHECK(run, failed, scratch != NULL);
    if (!scratch) return;

    const char *old_env = getenv("XDG_CONFIG_HOME");
    char *saved_env = old_env ? xstrdup(old_env) : NULL;
    setenv("XDG_CONFIG_HOME", scratch, 1);

    char *root = config_dir();
    char *plugins = plugins_dir();
    char *plugin = join_path(plugins, "trustedfixture");
    char *manifest = join_path(plugin, "plugin.calm");
    char *entry = join_path(plugin, "init.sh");
    CHECK(run, failed, mkdir_recursive(root));
    CHECK(run, failed, mkdir_recursive(plugin));
    CHECK(run, failed, overwrite_file(manifest, "name = \"trustedfixture\"\nentry = \"init.sh\"\n"));
    CHECK(run, failed, overwrite_file(entry, "echo fixture\n"));

    StrList enabled;
    strlist_init(&enabled);
    CHECK(run, failed, plugin_loader_set_enabled(&enabled));
    char *prelude = execute_build_prelude(&(CalmDocument){0});
    CHECK(run, failed, prelude != NULL && strstr(prelude, entry) == NULL);
    free(prelude);

    strlist_add(&enabled, "trustedfixture");
    CHECK(run, failed, plugin_loader_set_enabled(&enabled));
    prelude = execute_build_prelude(&(CalmDocument){0});
    CHECK(run, failed, prelude != NULL && strstr(prelude, entry) != NULL);
    free(prelude);

    CHECK(run, failed, overwrite_file(manifest, "name = \"trustedfixture\"\nentry = \"../init.sh\"\n"));
    prelude = execute_build_prelude(&(CalmDocument){0});
    CHECK(run, failed, prelude != NULL && strstr(prelude, "../init.sh") == NULL);
    free(prelude);
    strlist_free(&enabled);

    CHECK(run, failed, !plugin_name_is_safe("../../outside"));
    CHECK(run, failed, !plugin_name_is_safe(".staging"));
    CHECK(run, failed, plugin_name_is_safe("valid-name_2"));

    unlink(entry);
    unlink(manifest);
    char *state = plugins_state_file();
    if (state) {
        unlink(state);
        free(state);
    }
    rmdir(plugin);
    rmdir(plugins);
    rmdir(root);
    char *onyx = join_path(scratch, "onyx");
    rmdir(onyx);
    rmdir(scratch);
    free(onyx);
    free(entry);
    free(manifest);
    free(plugin);
    free(plugins);
    free(root);

    if (saved_env) {
        setenv("XDG_CONFIG_HOME", saved_env, 1);
        free(saved_env);
    } else {
        unsetenv("XDG_CONFIG_HOME");
    }
}

void run_execute_tests(int *run, int *failed) {
    test_needs_full_shell(run, failed);
    test_only_explicitly_enabled_plugins_are_sourced(run, failed);
}
