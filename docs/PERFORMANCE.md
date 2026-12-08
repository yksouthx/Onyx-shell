# Performance engineering

An initial local ping baseline is recorded below. It is a measurement, not a claim that ONYX is faster than another implementation.

The initial scheduler uses bounded concurrency rather than one task/thread per component. Core events are in-process broadcasts. IPC uses length-limited JSON over Unix sockets to prioritize inspectability and reliability while the protocol stabilizes.

`onyxctl bench COUNT` performs 20 warm-up pings, then reports sequential request/reply latency percentiles and requests per second. It measures the complete client/server ping path (framing, JSON, scheduling, and response) on a persistent connection. It does not isolate serialization cost or measure CPU/memory, and its values should not be read as a one-way transport latency.

## Initial local baseline

Measured 2026-12-06 on the development host: Intel Core i3-8130U (2 cores / 4 threads), 8 GiB RAM, Arch Linux x86_64, Linux 7.3.6-zen, Rust 1.100.1. Release build; each run used 20 warm-up requests followed by 10,000 sequential `ping` request/reply samples over one local Unix socket:

| Run | Min | Median | p95 | p99 | Max | Throughput |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 28 µs | 36 µs | 78 µs | 169 µs | 595 µs | 22,851.6 request/replies/s |
| 2 | 27 µs | 35 µs | 77 µs | 157 µs | 990 µs | 23,278.9 request/replies/s |
| 3 | 29 µs | 46 µs | 105 µs | 251 µs | 1,848 µs | 16,929.1 request/replies/s |

These are baseline readings of the full ping path, not transport-only latency measurements or performance improvement claims. The spread across three runs shows host-load sensitivity; load was not controlled, and CPU/memory consumption were not recorded. Separate serialization, event delivery, CPU, and memory measurements are still needed.

Before claiming a performance improvement, record hardware, Linux kernel, Rust compiler/profile, test inputs, warm-up, sample count, percentiles, CPU time, memory, and idle behavior. Measure socket setup separately from serialization, transport, event routing, and application processing. Include slow component readiness and subscriber backpressure cases.
