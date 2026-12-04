# Protocolo WebSocket v1

JSON UTF-8, un envelope por mensaje. Campos comunes: `version: 1`, `request_id: u64`, `type: string`. Las respuestas correlacionan `request_id`; telemetría espontánea usa `0`. La versión de wire y `format_version` del proyecto son independientes.

| Dirección / type | Datos | Resultado |
|---|---|---|
| Studio → `hello` | `token` | `welcome`: revisión, Minecraft y capacidades |
| Studio → `load` | `project` completo | Valida antes de reemplazar; detiene reproducción; `ack` con nueva revisión |
| Studio → `patch` | `base_revision`, `patch` | Valida una copia y reemplaza de forma atómica; `ack` con nueva revisión |
| Studio → `transport` | `action`: play/pause/stop; `time`, `origin: [x,y,z]`, `dimension` | `transport_state` |
| Fabric → `error` | `code`, `message` | No se aplica el cambio rechazado |
| Fabric → `transport_state` | `playing`, `time`, `sampled_particles`, `delivered_packets` | Cada 10 ticks y al cambiar transporte |

`sampled_particles` cuenta llamadas reales a `ServerWorld.spawnParticles` desde el último play; `delivered_packets` suma jugadores destinatarios devueltos por esa API. Sin jugadores conectados, las entregas son cero aunque el runtime esté ejecutando el efecto. Estos contadores no son FPS ni partículas vivas en un cliente.

Un patch contiene `name`, `duration`, `upsert` (objetos completos nuevos/modificados) y `remove` (IDs). No existe JSON Patch genérico. La unidad incremental es el objeto: evita sincronizar el documento completo y mantiene atómica una edición de sus claves. Los IDs son enteros positivos representables exactamente en JSON/JavaScript (máximo 2^53−1).

Studio conserva una copia **confirmada** del documento y solo permite una transacción de escena pendiente. Los cambios nuevos esperan a su ACK y a una pausa de edición de 160 ms. Si se rechaza una revisión o expira la confirmación, se desconecta y exige una nueva conexión/carga inicial; no aplica reintentos ciegos. Las órdenes de play solo están habilitadas cuando la copia confirmada coincide con la local. Pausar/parar son órdenes explícitas incluso mientras se sincroniza.

El token aleatorio del servidor tiene 256 bits; comparación en tiempo constante. Un solo controlador autenticado. Listener loopback, token fuera del proyecto, TLS mediante túnel para acceso remoto. El runtime se detiene al detectar desconexión; no reanuda tras reconectar. Rechaza mensajes binarios, versiones desconocidas, revisiones obsoletas y parámetros fuera de límites.

Se anuncian `scene.patch.v1`, `transport.v1`, `particles.dust.v1`, `scene.format.v2` y `animation.scalar.v1`. Studio exige `scene.format.v2`; un runtime antiguo produce un error explícito. El documento v2 agrega pistas de propiedades, colección y bloqueo; estos dos últimos campos solo afectan a la edición. No se anuncia streaming de chunks. La autenticación controla la ejecución completa de efectos: el token debe tratarse como credencial de operador.

El planificador compartido comprueba tamaño y validez antes de enviar. Un ACK solo confirma la snapshot pendiente si coinciden request_id y revisión base + 1. Los tests cubren modificaciones durante un ACK retrasado y un peer WebSocket TCP de fixture; no equivalen a una prueba de Minecraft.
