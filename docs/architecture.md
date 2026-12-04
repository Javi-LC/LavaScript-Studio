# Arquitectura

## Separación de responsabilidades

```text
lava-studio (eframe + egui_dock)
    ├── lava-core        proyecto, validación, animación, muestras, historial
    ├── lava-render      cámara + geometría de preview + wgpu/WGSL
    └── lava-protocol    envelopes, comandos, eventos y parches
              │ WebSocket JSON v1
              ▼
    lavascript-fabric   autenticación → cola limitada → tick Minecraft
              ├── Scene       modelo/validación/muestreo Java, sin Minecraft
              └── LavaScriptMod   ciclo de vida, mundo, partículas, bridge
```

`lava-core` no conoce egui, GPU, red ni Minecraft. Los efectos serializan parámetros; no serializan buffers de render ni paquetes de Minecraft. El renderer convierte muestras en billboards, y el adaptador Fabric convierte muestras en partículas vanilla. El proyecto contiene coordenadas locales; el origen y la dimensión pertenecen a la sesión de ejecución.

Se usa un enum cerrado para seis geometrías, sin un sistema de plugins prematuro. Añadir efectos requerirá ampliar el modelo y negociar una capacidad antes de ejecutarlos en Fabric. La interfaz de muestreo y la separación de adaptadores permiten esa evolución sin introducir hoy una jerarquía de objetos abstractos.

## Animación

El tiempo del documento se expresa en segundos `f32` y las claves en tiempo relativo al clip. Intervalos de clips `[inicio, fin)`. Las búsquedas de claves son binarias. Radio, velocidad y gravedad se evalúan al nacimiento; color y tamaño se evalúan en el cabezal. Las pistas escalares admiten Hermite con pendientes en unidades/segundo y limitan la salida al dominio válido. Las partículas vivas continúan después de su clip hasta agotar vida o documento. La previsualización muestrea el nacimiento y la edad de cada partícula, con secuencia determinista: se puede buscar hacia delante o atrás sin simular todos los frames intermedios. La transformación del nacimiento se conserva durante su trayectoria; velocidad y gravedad actúan en Y del mundo local. Las rotaciones se interpolan con cuaterniones; posición y escala con interpolación lineal o smoothstep. La interpolación de un tramo pertenece a su clave izquierda.

La reproducción local usa el delta de frame, limitado a 250 ms para evitar saltos tras bloquear/suspender la ventana. El runtime avanza 50 ms por tick: el espectáculo se ralentiza si baja el TPS. La reproducción local admite velocidad 0.1–4x, rango IN/OUT y bucle. No existe aún sincronización de audio/relojes ni garantía de tiempo de pared.

## Concurrencia y rendimiento

- UI, historial y escena editable en el hilo de egui.
- Worker WebSocket con colas limitadas, timeout de conexión/lectura/escritura, errores visibles y desconexión explícita. No se reintenta una ejecución automáticamente.
- Diálogos, validación/carga y guardado en workers. Guardado a archivo temporal en el mismo directorio, sincronización y reemplazo atómico; el archivo previo permanece si falla el guardado.
- wgpu comparte device/queue con eframe, usa textura offscreen y profundidad, buffers persistentes que crecen por potencias de dos, y geometría limitada. Cada partícula usa una instancia de 32 bytes; WGSL expande el billboard. Los vectores se reutilizan entre frames. La textura solo se recrea al cambiar tamaño; límite de 4096 px por dimensión.
- El visor se invalida por cambios de tiempo, escena, cámara o tamaño. No recalcula partículas en reposo. Ordena billboards de atrás hacia delante. Los snapshots se capturan solo con entradas que pueden editar; el estado de cambios sin guardar se recalcula al editar/guardar, no por frame.
- El bridge Java solo encola desde WebSocket. Drena como máximo 32 mensajes por tick (cola de 128); máximo 8 conexiones, autenticación en 5 s y mensajes/frame de 2 MiB. No toca el mundo desde el worker.
- 128 objetos y 1024 claves/objeto como máximo; parámetros finitos y acotados. 8.000 partículas de preview, 512 muestras/tick en runtime. Los límites son explícitos, no una garantía de 120 FPS.

## Historial y persistencia

Snapshots del documento por gesto, con 64 entradas de undo y un presupuesto aproximado de 64 MiB. El snapshot inicial de un arrastre se guarda al soltar el puntero, por lo que no genera una entrada por frame. La selección, cámara, reproducción y conexión son estado de sesión y no forman parte del documento. El layout y un workspace validado (cámara, cursor, herramienta, timeline y último archivo guardado) se guardan mediante la persistencia de eframe. Los tests nativos no escriben ese estado. El token solo vive en memoria.

Formato JSON v2 con validación previa a lectura/escritura/sincronización. La deserialización migra v1 en memoria incorporando colecciones, bloqueo y pistas de propiedades vacías. No se escribe el archivo original hasta guardar. Versiones futuras se rechazan. Los fixtures compartidos `examples/protocol-load.json` (v1) y `examples/sampling-v2.json` se consumen en ambos lenguajes; este último contiene resultados del sampler Rust para verificar Java sin Minecraft.

## Recepción incremental de chunks: contrato futuro

No se anuncia ni implementa esta capacidad. La futura extensión negociará `world.sections.v1` y sus límites en el saludo:

1. Studio solicita una región alrededor de la cámara, dimensión, distancia y presupuesto de bytes/s, con cancelación al moverla. Nunca solicita el mundo completo ni fuerza generar chunks.
2. El servidor copia solo secciones **ya cargadas** en su hilo y entrega una instantánea inmutable a un worker para codificar paletas/estados de bloque. La captura tiene presupuesto de tiempo por tick.
3. Cada sección se identifica por `(world_session, dimension, chunk_x, section_y, chunk_z)` y una revisión. Una instantánea completa se envía una vez; después se envían deltas de bloques con `base_revision` y nueva revisión. Una revisión desconocida solicita de nuevo esa sección.
4. Mensajes separados para snapshot/delta/unload; frames binarios comprimidos con tamaño descomprimido declarado y acotado, negociados en una futura versión. La cola prioriza secciones cercanas y descarta trabajo de regiones canceladas.
5. Studio valida/descomprime y construye mallas en workers; sube buffers a GPU por presupuesto de frame. Caché LRU de secciones/mallas; una descarga libera ambas. Los chunks son caché de sesión, nunca historial del proyecto.

El visor de mundo será una capa independiente de los efectos. No habrá dependencia de librerías de Minecraft en Rust ni intención de reproducir su iluminación/materiales completos.

## Fuentes técnicas

Se fijan eframe/egui 0.33.3, egui_dock 0.18.0 y wgpu 27 para mantener una sola versión de cada API gráfica. Se han consultado el [ejemplo wgpu oficial de egui](https://github.com/emilk/egui/blob/0.33.3/crates/egui_demo_app/src/apps/custom3d_wgpu.rs), la [API de egui_dock](https://docs.rs/egui_dock/0.18.0/egui_dock/) y la [API Yarn de ServerWorld 1.21.1](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.3/net/minecraft/server/world/ServerWorld.html).
