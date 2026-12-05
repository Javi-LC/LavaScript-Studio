# Third-party components

| Component | Origin and distribution |
| --- | --- |
| Gradle wrapper | The tracked scripts carry Apache-2.0 headers. The tracked JAR includes the Apache-2.0 license and matches the [official Gradle 8.12 wrapper checksum](https://gradle.org/release-checksums/). The wrapper properties separately pin the 9.7.1 distribution and its SHA-256. |
| Java-WebSocket 1.6.0 | The remapped Fabric mod embeds this dependency as a nested JAR. Its upstream MIT notice is included in the containing mod. [Upstream notice](https://github.com/TooTallNate/Java-WebSocket/blob/v1.6.0/LICENSE). |
| Fabric | Loader and API are installed on the server separately. Fabric API is Apache-2.0. Loom and Yarn are build inputs. [Fabric API source and license](https://github.com/FabricMC/fabric-api). |
| Rust dependencies | Cargo resolves crates from the lockfile. The desktop executable uses egui's default embedded fonts, including dependencies under SIL OFL and Ubuntu Font License terms. Exact resolved components and license expressions are available from `cargo metadata --locked --format-version 1`. A complete Windows binary notice bundle remains a release task. |
| Minecraft Java | The game and its textures appear in the in-game capture. The repository contains original particle documents, original diagrams and captured output. The game, resource packs and test world are external. [Minecraft Usage Guidelines](https://www.minecraft.net/en-us/usage-guidelines). |

LavaScript Studio is independently developed. The Rust workspace and Fabric manifest both currently declare MIT. The author's project-wide license and root license file are pending confirmation before publication.
