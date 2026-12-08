/* First-run scaffolding: creates ~/.config/onyx/term/ and populates it
 * with the default topic files and bundled theme, without ever
 * overwriting a file the user already has. */
#ifndef ONYX_CONFIG_SCAFFOLD_H
#define ONYX_CONFIG_SCAFFOLD_H

#include <stdbool.h>
#include <stddef.h>

/* Ensures the full ~/.config/onyx/term/ tree exists, creating the
 * default onyx-lavender theme and the topic-file scaffold on first
 * run. Returns true on success. */
bool ensure_scaffold(void);

/* The bundled onyx-lavender theme, in `.calm` form, exposed so `onyx-term
 * doctor` and the theme engine's own tests can validate the actual
 * shipped content instead of a second, hand-copied reference that
 * could drift. */
const char *default_lavender_theme(void);

/* One entry per topic file scaffold.c knows how to (re)create: its
 * path getter and its default-content generator. */
typedef struct {
    char *(*path_fn)(void);
    const char *(*content_fn)(void);
    const char *label; /* filename, for human-readable repair/doctor output */
} ScaffoldDefault;

/* Returns the fixed table backing ensure_scaffold(), so `onyx-term repair`
 * can restore one specific corrupt topic file to its known-good
 * default without a second, hand-maintained copy of this list. */
const ScaffoldDefault *scaffold_defaults(size_t *out_count);

#endif /* ONYX_CONFIG_SCAFFOLD_H */
