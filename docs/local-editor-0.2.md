# Desarrollo local 0.2

Se inspeccionó la base 0.1 y sus nueve pruebas antes de ampliar el editor. Se mantuvieron los cuatro crates y la separación de UI, documento, render y protocolo. No se arrancó Minecraft durante esta sesión.

## Cambios terminados

1. Cámara ortográfica y presets, encuadre de grupos/escena, selección por geometría de las guías, selección aditiva y por marco. Gizmos conjuntos, ejes locales, movimiento libre en el plano de cámara, precisión, cancelación y cursor de suelo. Trayectorias visibles.
2. Colecciones simples y bloqueo, duplicación con ID nuevo, portapapeles de objetos entre proyectos y menús contextuales. Undo/redo por gesto y presupuesto de snapshots.
3. Timeline con claves y clips seleccionables en conjunto, desplazamiento rígido limitado por vecinos/documento, ajuste por FPS, búsqueda por fotograma, rango IN/OUT, velocidad y bucle. Zoom anclado, pan, nombres fijos y retiming del clip con Alt.
4. Curvas escalares para radio, velocidad Y, gravedad, tamaño y RGB. Edición temporal y de valor, interpolaciones y pendientes Hermite. Evaluación determinista reflejada en el visor.
5. Formato v2 con migración v1 solo en memoria, validación de curvas y protección de archivos originales. Persistencia del último archivo guardado y del workspace; los modos de prueba no alteran las preferencias normales.
6. Esfera y cono. Partículas vivas después del final de su clip. Render instanciado de 32 bytes/partícula, buffers/vectores reutilizados y búsqueda binaria de claves. Se evitan snapshots por simple hover o reproducción.
7. Negociación explícita del documento v2, validación del tamaño de cambios y ACK, tests de worker WebSocket con peer fixture y comparación Rust/Java de muestreo. El mod actualizado compila.

## Decisiones de alcance

Las colecciones son organización, no jerarquías de transformaciones. Cada emisor conserva un clip. Se animan parámetros cuyo muestreo puede ser determinista sin integrar una tasa variable; tasa y vida permanecen constantes. El muestreo sigue en CPU y el billboard se expande en GPU. No se presenta un peer de fixture como Minecraft.

El audio no se añade todavía: edición de clips múltiples, selección y navegación de curvas más completa, recuperación de documentos y profiling sostenido siguen siendo prioridades antes de incorporar reproducción multimedia y su reloj.

## Continuación

- Carriles expandibles de propiedades y varios clips por objeto; cortar/dividir y pegado de claves.
- Anillos de rotación y handles de tangentes arrastrables; selección de claves múltiples dentro de Curvas.
- Recuperación automática y versiones de documento; pruebas de workspace entre sesiones reales.
- Profiling de UI/GPU con muchas guías y cargas prolongadas, además del sampler CPU.
- Validación real de Fabric 0.2 con jugador y túnel TLS. El contrato de chunks sigue diseñado, sin implementación anunciada.
