# Plugins

An onyx-term plugin is a directory containing a `plugin.calm` manifest and an
entry script:

```
my-plugin/
├── plugin.calm
└── init.sh
```

```calm
# plugin.calm
name = "my-plugin"
version = "0.1.0"
entry = "init.sh"
```

Installing a plugin only copies its files; it does not run its code. Review a
plugin before explicitly enabling it with `onyx-term plugin enable <name>`.
Only enabled plugins are loaded. Their `entry` is restricted to a regular file
in the plugin's root directory (for example `init.sh`); subdirectories,
symlinks, and path traversal are rejected. The entry script is sourced when a
shell command needs the full `/bin/sh` execution path, so enabling a plugin
grants that script the same user permissions as `onyx-term`.

## Installing

```sh
onyx-term plugin install ./local-plugin-directory
onyx-term plugin install https://github.com/someone/some-calm-plugin.git
```

A URL (`http(s)://`, `git@...`, or anything ending in `.git`) is fetched with
`git clone --depth 1`; anything else is treated as a local directory and
copied with `cp -r`. Either way, installation stages into a temporary
directory first and only replaces the final `~/.config/onyx/term/plugins/<name>/`
once a `plugin.calm` with a valid `entry` has actually been found -- a failed
clone or a directory that turns out not to be a plugin never leaves a
half-installed mess behind.

The installed directory's name comes from the manifest's own `name` field
when present, falling back to the source's last path component. Names are
limited to 64 letters, digits, underscores, or hyphens; names that could escape
the plugin directory are rejected.

## Listing

```sh
onyx-term plugin list
```

## Writing one

There's no special plugin API beyond "this shell script gets sourced into
every session" -- a plugin is just shell code. A minimal but complete
example:

```sh
# init.sh
greet() {
    echo "hello from my-plugin, $1"
}
```

```calm
# plugin.calm
name = "greeter"
version = "1.0.0"
entry = "init.sh"
```

After `onyx-term plugin install ./greeter`, `greet world` works in any new shell
session like any other function or builtin.
