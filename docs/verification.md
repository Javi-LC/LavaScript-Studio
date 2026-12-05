# Verificación 0.2 · ampliación local

La [verificación de diciembre de 2026](portfolio-verification.md) añade las pruebas con servidor Fabric 0.2 independiente y un cliente Minecraft Java conectado.

Sesión del 30 de octubre de 2026. **No se arrancó Minecraft en esta ampliación.** Las pruebas reales de servidor de 0.1 se conservan más abajo como evidencia histórica, no como validación del nuevo runtime.

| Componente | Verificación actual |
|---|---|
| Rust | 29 pruebas: migración v1/v2, guardado/reemplazo, futuros formatos, curvas y tangentes, duplicación y límites de grupos, claves conjuntas, retiming, vida tras clip, color/tamaño al buscar tiempo, rangos/velocidad, cámara y rayos, persistencia eframe del workspace, protocolo y worker TCP |
| Análisis | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` |
| UI nativa | `--local-test`: mantiene todas las pruebas de interacción 0.1 y añade duplicar, selección múltiple, pegado JSON, undo de pegado, transformación conjunta, vista ortográfica, selección por guía, doble clic/arrastre en curva, undo/redo de curva, guardado/carga, claves múltiples, movimiento de clips como grupo y zoom anclado. Emite `LOCAL_WORKFLOW_OK` y `TIMELINE_WORKFLOW_OK` |
| wgpu/WGSL | Smoke nativo sobre el ejemplo animado, billboards instanciados con profundidad/transparencia y captura de pantalla de la pestaña Curvas. La visualización pasiva mantiene intacto el documento |
| Java/Fabric | Build del JAR 0.2 y siete pruebas JUnit sin arrancar servidor. Se valida el fixture legado y se comparan posiciones, colores, tamaños y recuentos de diez tiempos con `examples/sampling-v2.json`, generado por Rust. Incluye curvas cúbicas, transformaciones, esfera, cono y colas de partículas |
| Sincronización | Worker real contra un peer TCP/WebSocket **de fixture**; saludo, carga y patch. Tests de revisión incorrecta, versión incompatible, ACK retrasado con nuevas ediciones, payload excesivo, duplicados y patch atómico. No representan ejecución en Minecraft |
| Entrega | Release Windows x64, scripts PowerShell, ZIP 0.2 con ejemplos v1/v2, benchmark y documentación. Conserva el paquete 0.1; no contiene credenciales, configuración del servidor ni mundos |

## Muestreo CPU

Medición local del binario release `lava-bench`, 120 muestras tras 20 frames de calentamiento, presupuesto de 8000 partículas:

| Escena | Objetos en el documento | Mediana | P95 |
|---|---:|---:|---:|
| Estática | 8 | 0.123 ms | 0.206 ms |
| Curvas | 16 | 0.369 ms | 0.437 ms |
| Claves densas | 128, 1024 claves/objeto | 1.095 ms | 1.220 ms |

Estos tiempos miden solo `effects::sample_into`. No incluyen UI, geometría de guías, ordenación, subida GPU ni presentación. El presupuesto prioriza los primeros emisores: no es un recorrido completo de todos los objetos a plena emisión. No demuestra 60–120 FPS. Los resultados varían entre ejecuciones y equipos.

La subida de partículas para ese presupuesto es 256000 bytes/frame (8000 × 32), frente a 1728000 bytes del renderer anterior (8000 × 6 × 36): una reducción del 85.2% en esos datos, sin contar guías/uniformes.

## Pendiente de verificar

Instalar y ejecutar el JAR 0.2 en Minecraft 1.21.1, observar las nuevas curvas/formas/colas con un jugador, comprobar el túnel TLS y medir carga prolongada de servidor y cliente. También queda profiling GPU sostenido en varias escenas/adaptadores. No se ha probado audio, pues aún no se implementa.

---

# Histórico: verificación 0.1 (anterior a la ampliación local)

Comprobaciones ejecutadas el 30 de octubre de 2026, en Windows 11 desde WSL usando binarios **nativos Windows**. No se ha usado una compilación Linux como sustituto del ejecutable Windows.

| Componente | Resultado y evidencia |
|---|---|
| Workspace Rust | `cargo test --workspace`: nueve pruebas pasan. Validación y rechazo de versiones, guardado/reemplazo/lectura, no destrucción de archivos futuros, interpolación y límites temporales, reproducción/bucle, determinismo, undo/redo y patches |
| Estilo / análisis | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` |
| Visor real | `lava-studio --smoke-test`: ventana nativa, compilación WGSL y render wgpu, 91 partículas, lectura de captura GPU y salida normal. Verifica que dibujar controles no modifica el documento |
| Interacción real de egui | `lava-studio --interaction-test`: inyección de eventos en la ventana nativa; aserciones sobre movimiento/rotación/escala con gizmos, undo/redo por gesto, scrub, clave explícita y automática, movimiento de una clave, recorte/movimiento de clip, cámara, reproducción y pausa. Captura final `captures/interaction.png` |
| Mod Fabric | `build`: compila Java 21, genera JAR remapeado y JAR de fuentes. Incluye Java-WebSocket en `META-INF/jars/`. Cuatro pruebas Java pasan: fixture de Rust y trayectoria, patch atómico, validación y presupuesto de partículas |
| Servidor real | Minecraft 1.21.1, Fabric Loader 0.16.14 y API 0.116.7+1.21.1. Arrancó en `127.0.0.1:25580`; bridge en `127.0.0.1:9321`. EULA aceptada explícitamente por el usuario. Se detuvo con `stop`, con guardado de mundos confirmado |
| Studio ↔ Fabric | `lava-studio --fabric-test`: la UI usa su worker real para autenticar, cargar, confirmar revisión, modificar un objeto, confirmar el patch y ejecutar/parar el efecto. `FABRIC_GUI_SAMPLES 331 deliveries=0`; `FABRIC_GUI_E2E_OK`. Captura `captures/fabric.png` |
| Contrato / errores reales | `lava-probe fabric/run/config/lavascript.json`: `FABRIC_E2E_OK`. Rechazo de token, carga, rechazo de revisión obsoleta sin modificar la escena, patch válido, avance de reproducción con muestras reales y parada |
| Entrega portable | Build `--release`, ejecutable empaquetado sometido a smoke e interacción, ZIP con comprobación de integridad. Incluye ejecutables, JAR, ejemplo y documentación; excluye credenciales, mundos y configuración del servidor. Los scripts PowerShell de build y pruebas también se ejecutaron |

El modo `--fabric-test` exige que el servidor esté ya iniciado; lee su configuración local mediante `LAVA_TEST_CONFIG` o `fabric/run/config/lavascript.json`. Solo estos modos explícitos de verificación inyectan entradas o ejecutan acciones automáticas. El arranque normal espera al usuario.

En las pruebas no había jugadores conectados: las 331 muestras son llamadas a la API de partículas de un **MinecraftServer real**, con cero destinatarios. No se ha comprobado visualmente la apariencia final dentro de un cliente de Minecraft ni una instalación independiente fuera del entorno Loom. El JAR final sí está remapeado y contiene sus dependencias incluidas.

Durante la comprobación se corrigieron dos fallos de integración: la edición involuntaria por conversión de color al dibujar el inspector y el inicio de arrastre de un gizmo fuera de su punto inicial. La primera conexión real detectó y permitió corregir también la negociación RFC 6455 del bridge. Los modos nativos de verificación ejercitan estos recorridos.

El build de Fabric utiliza Loom 1.10.5/Gradle 8.12; el aviso de APIs de Gradle obsoletas para una futura migración a Gradle 9 no impide el build. El wrapper está fijado y verifica su SHA-256.

No hay benchmark de carga suficiente para garantizar 60–120 FPS. No se ha probado un servidor remoto con túnel TLS, varias GPU, reconexiones prolongadas, streaming de chunks ni un cliente vanilla conectado. CI queda configurada para compilación/pruebas en Windows; no se ha ejecutado en GitHub desde este repositorio sin commits.
