# Referencia del editor 0.2

## Editor espacial

- Paneles acoplables, flotantes y redimensionables; distribución persistente y restauración de paneles.
- Perspectiva y vistas ortográficas frontal/lateral/superior, con versiones opuestas manteniendo Ctrl al pulsar su botón. Orbitar, desplazar, zoom y vuelo; encuadrar selección o toda la escena.
- Selección por centro o guías geométricas visibles. Shift/Ctrl alternan objetos en la selección. Arrastrar el fondo selecciona los centros contenidos en un marco.
- Gizmos de mover/rotar/escalar para una o varias instancias, pivote en el centro de la selección, ejes globales/locales y movimiento libre mediante el cuadrado central del gizmo de posición.
- Ajuste de posición a la rejilla, rotación a 15° y escala a décimas; Shift reduce la sensibilidad y Ctrl suspende el ajuste. Esc cancela un gesto.
- Trayectorias de transformación y posiciones de claves dibujadas en el visor.
- Cursor espacial: Shift+clic derecho lo coloca sobre el plano de suelo. Los emisores nuevos se crean en el cursor. Menú contextual para encuadrar, duplicar, eliminar, alinear al suelo o llevar el cursor a la selección.
- Colecciones por nombre, activación de emisión y bloqueo de edición. Las colecciones no aplican transformaciones heredadas.

La selección usa las guías del emisor, no cada partícula individual. Los manipuladores de rotación siguen usando arrastre de ejes; los anillos de rotación completos y las transformaciones con shear quedan pendientes.

## Timeline y curvas

Cada emisor conserva un clip y su pista. Se pueden seleccionar varios clips y moverlos como grupo, manteniendo sus distancias y límites. Shift/Ctrl permiten seleccionar varias claves de transformación, y un marco sobre el fondo selecciona claves. El arrastre conjunto conserva su separación y no cruza claves vecinas.

- Arrastrar un clip cambia su inicio; su borde derecho cambia la duración hasta la última clave. **Alt+arrastrar el borde** reescala el tiempo de todas sus claves, incluidas las curvas de propiedades.
- La regla permite buscar tiempo. Controles por fotogramas (20/24/25/30/60/120), paso de un fotograma con flechas, Home/End, velocidad 0.1–4×, rango IN/OUT y bucle.
- Ctrl+rueda/pellizco hace zoom anclado al cursor. Shift+rueda, desplazamiento horizontal y botón central desplazan la vista; los nombres de pista permanecen fijos. Hay slider de desplazamiento y botón para ajustar toda la duración.
- Transformaciones con interpolación lineal, suave o escalonada. Editar una transformación ya animada crea/actualiza la clave en el cabezal.
- La pestaña **Curvas (F7)** anima radio, velocidad vertical, gravedad, tamaño y canales RGB. Permite crear claves en el cabezal o con doble clic, arrastrar tiempo/valor, eliminar claves, ajustar la vista y editar interpolación lineal/suave/escalonada/cúbica Hermite y pendientes de entrada/salida. F6 vuelve a la timeline.

El radio y la trayectoria de cada partícula se evalúan en su nacimiento. Color y tamaño se evalúan en el cabezal para las partículas vivas. Tasa y vida del emisor siguen siendo constantes: no se simula una tasa variable mediante aproximaciones. Las partículas terminan su vida tras acabar su clip, hasta el límite final del documento. Una edición pausa la reproducción local.

## Proyectos y workspace

JSON `.lava` **v2**, validado y con guardado mediante archivo temporal y reemplazo atómico. Los archivos v1 se migran en memoria al abrirlos; el original solo se modifica al guardar explícitamente. Las versiones futuras se rechazan. Límite de archivo de 8 MiB, 128 objetos y 1024 claves por pista.

Deshacer/rehacer por gesto, hasta 64 entradas y un presupuesto aproximado de 64 MiB de snapshots. Duplicación con IDs nuevos y desplazamiento de una celda; copiar/pegar usa JSON de objetos, también entre proyectos. El bloqueo evita modificar o eliminar objetos; una copia queda desbloqueada.

El workspace conserva paneles, cámara, cursor, herramienta, snapping, zoom/desplazamiento de timeline, FPS de edición, rango/velocidad/bucle y último proyecto guardado. Recupera ese archivo al iniciar sin argumento. Los cambios sin guardar requieren confirmación al cerrar o sustituir el proyecto; no hay aún recuperación automática de un documento sin guardar. Nunca se guardan tokens en el workspace.

## Efectos y rendimiento

Emisores de punto, anillo, línea, caja, **esfera y cono**. Guías compartidas entre render y selección. Muestreo determinista al buscar tiempo; búsqueda binaria de claves.

El muestreo de partículas se ejecuta en CPU. El dibujo usa **instancias GPU de 32 bytes por partícula**, expandiendo las seis esquinas en WGSL, frente a 216 bytes en el renderer 0.1. Reutiliza buffers y vectores; no recalcula el visor en reposo ni copia el documento en frames de reproducción o simples movimientos de hover. El indicador de cambios se actualiza al editar/guardar, evitando comparar todo el documento con su copia guardada en cada frame. Presupuesto local de 8000 partículas y textura de hasta 4096 px por dimensión.

```powershell
cargo run --release -p lava-studio --bin lava-bench
```

El benchmark mide solo CPU del muestreador; no demuestra FPS de la aplicación ni TPS del servidor. Véase [validación](verification.md).

## Atajos principales

| Acción | Control |
|---|---|
| Orbitar / desplazar / zoom | Botón derecho / botón central / rueda |
| Volar | Mantener botón derecho + WASD, Q/Z; Shift acelera |
| Seleccionar / mover / rotar / escalar | B / W / E / R |
| Encuadrar selección | F |
| Reproducir / pausar localmente | Espacio |
| Un fotograma / inicio / final | Flechas izquierda-derecha / Home / End |
| Timeline / curvas | F6 / F7 |
| Duplicar / copiar / pegar | Ctrl+D / Ctrl+C / Ctrl+V |
| Seleccionar todos los objetos | Ctrl+A |
| Deshacer / rehacer | Ctrl+Z / Ctrl+Y |
| Abrir / guardar | Ctrl+O / Ctrl+S |
| Cancelar arrastre | Esc |

Los atajos de edición del documento no se ejecutan mientras se edita texto.
