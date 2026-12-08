/* The interactive read-eval-print loop: ties config, theme, the line
 * editor, aliases, builtins, and command execution together. */
#ifndef ONYX_SHELL_REPL_H
#define ONYX_SHELL_REPL_H

/* Runs the shell until the user exits (Ctrl+D, `exit`, or `quit`).
 * Returns the process exit code. */
int repl_run(void);

#endif /* ONYX_SHELL_REPL_H */
