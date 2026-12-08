/* `onyx-term theme list|set` -- lists installed themes (bundled + anything
 * dropped into ~/.config/onyx/term/themes/) and switches the active
 * one by writing its name to the active-theme marker file. */
#ifndef ONYX_CLI_THEME_CMD_H
#define ONYX_CLI_THEME_CMD_H

int theme_cmd_run(int argc, char **argv);

#endif /* ONYX_CLI_THEME_CMD_H */
