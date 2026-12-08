# ONYX Fast Execute

Workspace manifests are strict TOML files with workspace identity, a map of component IDs to enabled flags, and bounded execution settings. Unknown component IDs and invalid dependency graphs are rejected before execution. Enabled components pull in registered dependencies automatically.

Components are visited in topological waves; independent components run concurrently up to the manifest limit, with higher-priority components first within a wave. Existing active components are not restarted. Obsolete active components are suspended. A failure marks only that component failed; dependent components are skipped and unrelated branches continue.

`ComponentController::start` must return only after readiness. The process adapter launches an explicit path without a shell, supplies only configured environment variables, and waits for `ONYX_READY <id>` on stdout. It tracks the child, checks health, sends SIGTERM on stop, and uses SIGKILL after the configured stop timeout.

`RestartPolicy` controls automatic retries, delay, and the maximum retry count. Retry and delay values are bounded during component registration. Consecutive failures open a per-component restart circuit; Fast Execute stops retrying on later workspace transitions until an individual manual retry succeeds. Manual retry operates on one failed component, requires its dependencies to be active, and is capped by the registered policy.

Failure history records timestamps, error codes, and diagnostics in memory, retaining the most recent 64 records per component. It is not persisted across daemon restarts.

Initial error codes: 0001 component not found; 0002 execution failure; 0003 initialization timeout; 0004 communication failure; 0005 permission failure; 0006 missing dependency; 0007 invalid configuration; 0008 component crashed; 0009 resource allocation failure; 0010 unsupported component version.

Transition reports include ready and failed components, elapsed evaluation time, each controller's readiness duration, and a bounded estimate from the slowest successful readiness plus a safety margin. Actual graphical transitions are outside this phase.
