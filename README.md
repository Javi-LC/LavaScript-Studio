# LavaScript Studio

![LavaScript Studio — spatial animation and particle effects](docs/media/header.svg)

LavaScript Studio is a native Windows editor for **real-time 3D particle animation**. Block out a show with spatial emitters, shape its timing with keyframes and curves, then run it in Minecraft Java through a server-side Fabric mod.

**Windows x64 · Rust / egui · wgpu / WGSL · Java 21 / Fabric · Studio 0.2**

[See it in motion](#showcase) · [How it works](#architecture) · [Performance](#performance) · [Build and run](#build-and-run)

## Showcase

[![Magnetar in the native editor with the 3D viewport, transform gizmo, inspector, and timeline](docs/media/magnetar-editor.png)](docs/media/magnetar-editor.png)

**Magnetar** layers three tilted rings, a breathing sphere and four moving point emitters. The gizmo and inspector edit the selected emitter while the timeline keeps clip timing and keys in view. [Open the scene](examples/magnetar.lava).

| Magnetar | Tidal Bloom |
| --- | --- |
| ![Native viewport animation of intersecting rings and orbiting particle trails](docs/media/magnetar.webp) | ![Native viewport animation of an expanding ring, a cone and five curling trails](docs/media/tidal-bloom.webp) |
| The shell changes radius as the belts tilt and the arcs sweep through space. | A rising crown and five curved trails follow a ring that expands, folds inward and opens again. [Open the scene](examples/tidal-bloom.lava). |

[![Tidal Bloom in the native editor with its radius curve visible beneath the 3D viewport](docs/media/tidal-bloom-curves.png)](docs/media/tidal-bloom-curves.png)

Tidal Bloom’s radius curve controls the ring each particle is born into. These images come from the Windows app. The WebP clips show ordered samples from its viewport.

### In Minecraft Java

[![Tidal Bloom running on a deepslate stage at dusk in a real Minecraft Java client](docs/media/tidal-bloom-minecraft.png)](docs/media/tidal-bloom-minecraft.webp)

The remapped **0.2.0** mod ran on a standalone local Fabric server. A Minecraft Java **1.21.1** development client joined and rendered the effect as Minecraft dust particles. The [Fabric scene variant](examples/tidal-bloom-fabric.lava) uses lower rates and larger particles to keep all eight emitters within the 512-sample tick budget. [Watch the client capture](docs/media/tidal-bloom-minecraft.webp) · [Read the verification](docs/portfolio-verification.md#fabric-02-with-a-connected-client).

*Independent project for Minecraft Java. Unaffiliated with Mojang or Microsoft.*

## Spatial and temporal editing

- **Viewport** · Orbit, pan, fly or switch to orthographic presets. Pick emitter guides, marquee-select objects, and move, rotate or scale a selection around a shared pivot. Gizmos support local/world axes, snapping and gesture cancellation. The spatial cursor places new emitters on the ground plane.
- **Timeline** · Scrub or step through frames, set an IN/OUT range, and loop at variable speed. Move clips and transform keys as groups. Trim a clip or Alt-drag its edge to retime transform keys and scalar curves together.
- **Curves** · Transform tracks use linear, smooth or step interpolation, with quaternion interpolation for rotation. Radius, vertical speed, gravity, size and RGB also support cubic Hermite segments with editable in/out slopes. Press **F6** for Timeline and **F7** for Curves.
- **Documents** · The validated JSON `.lava` format migrates v1 in memory and rejects future versions. Saving uses a same-directory temporary file and atomic replacement. Undo/redo stores bounded per-gesture snapshots. Docking, camera state and timeline settings persist separately from the project.

See the [full editor and shortcut reference](docs/editor-reference.md).

### Deterministic preview

The CPU sampler reconstructs live particles directly from the requested time. A particle’s birth index determines its emission point. Birth time fixes its transform, radius, vertical speed and gravity. The playhead determines the current color and size. This makes backward scrubbing and repeated seeks deterministic and lets live particles finish their lifetimes after emission ends. Point, ring, line, box, sphere and cone share the same sampling model.

## Architecture

![Architecture diagram showing the four Rust crates, the WebSocket bridge, the Fabric sampler and Minecraft particle delivery](docs/media/architecture.svg)

| Module | Responsibility |
| --- | --- |
| [`lava-studio`](crates/lava-studio) | Native egui workspace, tool gestures, timeline, curve editor and connection worker. |
| [`lava-core`](crates/lava-core) | Project model, validation, migration, editing, bounded history and deterministic CPU sampling. |
| [`lava-render`](crates/lava-render) | Camera, guides, depth sorting, persistent wgpu buffers and WGSL billboard rendering. The 3D scene is rendered to an offscreen texture displayed by egui. |
| [`lava-protocol`](crates/lava-protocol) | Versioned JSON messages, object-level patches and ACK tracking. |
| [`fabric`](fabric) | Java sampler and WebSocket bridge. The server tick thread applies commands and emits dust particles in the target dimension. |

The editor authenticates with a locally generated operator token and negotiates document and animation capabilities over WebSocket wire v1. After an initial scene load, it sends object upserts and removals against the last acknowledged revision. One edit transaction can be in flight. A matching request ID and revision confirm it, while edits made during the wait remain queued for the next delta. The server validates a candidate scene before swapping it in and rejects stale revisions. Playback uses explicit commands with a world origin and dimension.

The bridge listens on loopback. Studio requires `wss://` for nonlocal endpoints. A lost controller stops emission. See the [architecture notes](docs/architecture.md) and [wire contract](docs/protocol.md).

## Performance

![Particle vertex data comparison, 216 bytes per particle in 0.1 and 32 in 0.2](docs/media/instance-layout.svg)

Studio 0.1 expanded each billboard into six 36-byte vertices. Studio 0.2 uploads one **32-byte instance** containing position, RGBA and size. WGSL expands it into six camera-facing corners. At 8,000 particles that is **1,728,000 → 256,000 bytes** of particle data, an **85.2% reduction**. This calculation excludes guides, uniforms and other GPU work.

![Measured 0.2 CPU sampler latency for static, curved and dense-key scenes](docs/media/sampler-benchmark.svg)

December 2026 run on an Intel Core i7-12650H, Windows 11, Rust 1.99.1 release. Each of five runs measured 120 samples per scene after 20 warm-ups. The chart reports the median of the five per-run medians and the median of the five per-run p95 values.

```powershell
cargo run --release --locked -p lava-studio --bin lava-bench
```

The benchmark times `effects::sample_into` on CPU only. It excludes viewport drawing, sorting, GPU upload, presentation and Minecraft ticks. The document may contain more emitters than fit in the 8,000-particle preview budget. Earlier emitters get priority. See [all five runs and conditions](docs/portfolio-verification.md#cpu-sampler-benchmark).

## Build and run

The Windows build uses the pinned [Rust toolchain](rust-toolchain.toml), Visual Studio C++ Build Tools and a wgpu-compatible driver. Use PowerShell from the repository root.

```powershell
cargo build --release --locked -p lava-studio --bins
.\target\release\lava-studio.exe examples/magnetar.lava
.\scripts\studio.ps1 -Release -ProjectPath examples/tidal-bloom.lava -Curves
```

Press **Space** for local playback. The repository also includes the [legacy v1 ring](examples/anillo.lava) and the [v2 animation fixture](examples/animated-v2.lava).

For server execution, build with **JDK 21** and install the remapped JAR from `fabric/build/libs/lavascript-fabric-0.2.0.jar` under `mods/` on a Minecraft Java **1.21.1** server running Fabric Loader **0.16.14+** and [Fabric API 0.116.7+1.21.1](https://modrinth.com/mod/fabric-api/version/0.116.7%2B1.21.1).

```powershell
.\scripts\build-fabric.ps1
```

After starting the server and accepting the [Minecraft EULA](https://aka.ms/MinecraftEULA) as required, use the loopback address and generated token from `config/lavascript.json` in Studio’s **Servidor Fabric** panel. Choose the world origin and dimension, connect, then start remote playback. The server-side mod creates ordinary dust particles for nearby players.

## Validation and scope

| Version | Evidence |
| --- | --- |
| **0.2 · December 2026** | Rust workspace tests, Clippy, native WGSL and interaction checks, Java fixture parity, standalone Fabric server with the remapped JAR, live probe, and a connected Minecraft Java development client. [Current results](docs/portfolio-verification.md). |
| **0.2 · October 2026** | Earlier native editor checks, Java fixtures and a TCP WebSocket fixture peer. [Original 0.2 verification](docs/verification.md). |
| **0.1 · Historical** | A real Fabric server emitted particles with zero players connected. [Historical record](docs/verification.md#histórico-verificación-01-anterior-a-la-ampliación-local). |

The current editor supports one clip per emitter and flat collections. Multi-clip tracks, scene hierarchies, audio, chunk streaming and automatic reconnect remain future work. The server samples at a nominal 20 ticks/s with a 512-sample limit per tick. The visual check used one local player. Sustained GPU profiling, server load testing and a remote TLS tunnel remain unverified.

[0.2 development notes](docs/local-editor-0.2.md) · [Third-party components](docs/third-party.md)
