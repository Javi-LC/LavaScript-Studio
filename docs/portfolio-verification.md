# Studio 0.2 verification

Portfolio verification on 5 December 2026, starting from `134a7d2`. The [October verification](verification.md) preserves the original 0.2 and historical 0.1 results.

| Area | Observed result |
| --- | --- |
| Rust | `cargo fmt --all --check`, `cargo test --workspace --locked` (29 tests), `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo build --release -p lava-studio --bins --locked` passed. |
| Native UI and WGSL | The v2 example opened in Curves, rendered 62 particles at the smoke-test playhead and produced a framebuffer capture. The interaction run emitted `LOCAL_WORKFLOW_OK`, `TIMELINE_WORKFLOW_OK`, `UI_INTERACTION_OK` and `GPU_SMOKE_OK`. It exercises gizmos, selection, clip trimming, scrubbing, keys, curves, undo/redo and save/reopen. |
| Shared examples | Regenerating fixtures with `cargo run --locked -p lava-core --example export_fixtures` produced no tracked diff. The portfolio scenes were loaded and sampled in the desktop app. The Fabric variant also ran against the standalone server. |
| Java / Fabric | The build produced a remapped 0.2.0 JAR. All seven JUnit tests were rerun, including the comparison of Java samples with the Rust-generated v2 fixture across ten times. Gradle 9.7.1 reported deprecations for Gradle 10. |
| Wire contract | The Rust worker tests use a TCP fixture peer. Separately, `lava-probe` against the real standalone Fabric server returned `FABRIC_E2E_OK` after invalid-token rejection, successful authentication, load, stale-revision rejection, acknowledged incremental patch, playback and stop. |

## Fabric 0.2 with a connected client

The server used Java 21.0.13, Minecraft Java 1.21.1, Fabric Loader 0.16.14, Fabric API 0.116.7+1.21.1 and the remapped `lavascript-fabric-0.2.0.jar`. It ran outside Loom with a new loopback-only flat world and the existing local EULA acceptance. A separate Minecraft Java 1.21.1 client launched via Loom and connected as a local test player. LavaScript’s server entrypoint was active on the dedicated server. The game used its regular dust rendering and textures.

The [Fabric variant of Tidal Bloom](../examples/tidal-bloom-fabric.lava) was loaded, acknowledged and played from time zero using the WebSocket contract. Its eight emitters have a combined conservative upper bound of 459 live samples per tick. The runtime reported **62,207 samples and 62,207 recipient deliveries** by the end of the nine-second scene. A delivery is a player recipient reported by Minecraft’s spawn call. It does not measure rendered particle count, FPS or server TPS.

The [still](media/tidal-bloom-minecraft.png) and [clip](media/tidal-bloom-minecraft.webp) show captured pixels from the connected game client. The stage was constructed from vanilla blocks in the fresh test world. Both client and server were closed after capture and the server confirmed world saves. The test world, configurations, logs and credentials are local artifacts.

The desktop and Fabric paths have different sample ceilings and rasterization. In the first Magnetar game run the 512-sample budget was consumed by the first emitters, motivating the dedicated Tidal Bloom variant. The run did not exercise a remote tunnel, sustained multi-player load or an independently installed vanilla client.

## Capture method

The [Magnetar timeline](media/magnetar-editor.png) and [Tidal Bloom curves](media/tidal-bloom-curves.png) are native app captures. The animated viewport crops use the existing screenshot path, with a temporary local harness stepping the actual model playhead at 12 samples per second. The output is encoded as animated WebP. The harness changes only camera setup, capture timing and file output and is separate from the editor source. The screenshots are evidence of the UI and renderer. Frame cadence in the WebP is a presentation choice.

## CPU sampler benchmark

Windows 11 Pro build 26300, Intel Core i7-12650H (10 cores / 16 threads), 16 GB RAM. AC power, Windows Balanced plan. Minecraft and Studio windows were closed. Rust 1.99.1, `x86_64-pc-windows-msvc`, release profile. Runs were consecutive and use a single machine with ordinary background services and no affinity pinning.

Run `cargo run --release --locked -p lava-studio --bin lava-bench`. The [benchmark source](../crates/lava-studio/src/bin/lava-bench.rs) builds three sphere-emitter scenes and reuses an output vector. It samples 140 times per scene at times `5 + frame / 60` seconds, discards the first 20 timings, then sorts the remaining 120. It reports the element at index `n/2` and `floor(0.95 × n)` from the sorted timings. The table shows each run as **median / p95 in milliseconds**.

| Run | Static · 8 objects | Curves · 16 objects | Dense · 128 objects |
| --- | ---: | ---: | ---: |
| 1 | 0.120 / 0.132 | 0.369 / 0.471 | 1.062 / 1.221 |
| 2 | 0.122 / 0.153 | 0.384 / 0.439 | 1.076 / 1.211 |
| 3 | 0.122 / 0.136 | 0.384 / 0.433 | 1.060 / 1.179 |
| 4 | 0.120 / 0.128 | 0.376 / 0.427 | 1.090 / 1.235 |
| 5 | 0.131 / 0.150 | 0.395 / 0.455 | 1.061 / 1.160 |
| **Median across runs** | **0.122 / 0.136** | **0.384 / 0.439** | **1.062 / 1.211** |

The curves scene uses 32 transform keys per object and the dense scene uses 1,024. Both use a two-key radius curve. All benchmark runs filled the 8,000-particle cap. Earlier emitters use the budget first, so the dense case does not sample every object at full emission. Timed work is CPU sampling only. The test excludes guides, sorting, buffer writes, GPU work, UI, presentation and all Minecraft work. It provides no editor FPS or server TPS measurement.
