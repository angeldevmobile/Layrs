# Arquitectura interna

Este documento explica cómo está organizado el código. El código fuente lleva pocos comentarios a propósito: las explicaciones viven aquí.

## Crates

| Crate | Responsabilidad |
|---|---|
| `layrs-style` | Parseo de estilos (`"1 dashed danger"`, `"primary/40"`, `"2rem"`), tema, paleta, valores responsive y estados. No depende de nada. |
| `layrs-text` | Envuelve a parley: construye layouts de texto con las fuentes del sistema y los corta a un ancho. |
| `layrs-core` | Árbol de nodos, puente con taffy, hit testing, hover, pressed y clics. No sabe nada de ventanas ni GPU. |
| `layrs-render` | Recorre el árbol ya medido y lo dibuja en una `vello::Scene`. |
| `layrs-platform` | Ventana (winit), superficie wgpu, bucle de eventos y cola de comandos. |
| `layrs-py` | Módulo `layrs._layrs` (PyO3). Traduce dicts de Python a `Value` y los manda como comandos. |

El paquete de Python (`python/layrs/`) es delgado: construye el árbol con bloques `with`, gestiona el estado reactivo y despacha callbacks.

## Flujo de un estilo

1. Python pasa una lista de dicts: primero los de `style=`, luego los argumentos directos.
2. `layrs-py` convierte cada dict en `Value` y lo parsea con `Decl::parse`. Los errores (propiedad desconocida, color inválido…) se lanzan como `ValueError` en el momento de crear el nodo, no al pintar.
3. `Decl` guarda las propiedades base y una capa por estado (`hover`, `pressed`, `focus`, `disabled`, `active`). Cada propiedad puede ser `Responsive::One` o `Responsive::By` (valores por breakpoint).
4. Cada nodo combina sus defaults por tipo (`defaults.rs`, por ejemplo el botón) con el `Decl` del usuario.
5. `Decl::effective(estado)` aplica las capas de estado activas y `Resolved::new` elige el valor del breakpoint actual, resuelve tokens del tema (modo claro u oscuro) y pasa `rem` a px.

Dentro de un mismo dict, las propiedades más específicas ganan sin importar el orden: `px` gana a `p` y `border_b` gana a `border`.

## Reestilo

Un nodo se vuelve a resolver solo cuando cambia algo que lo afecta:

- cambia su `Decl` (`set_style`) o su estado (hover, pressed, disabled);
- cambia el tema o el modo oscuro del sistema (se reestilan todos);
- la ventana cruza un breakpoint (se reestilan todos; un cambio de tamaño dentro del mismo breakpoint solo recalcula el layout).

Si el estilo resuelto no cambia, no se toca nada. Si solo cambian propiedades visuales, no se recalcula el layout.

## Layout y texto

Cada nodo tiene un nodo espejo en taffy. Los nodos con texto son hojas con contexto: taffy llama al medidor, que corta el texto con parley al ancho disponible (`MinContent` = ancho 0, `MaxContent` = sin límite). Con `truncate=True` el texto no se corta en líneas y su ancho mínimo es 0, para que pueda encogerse en una fila.

Tras calcular el layout, `place` recorre el árbol, guarda rectángulos absolutos (`rect` y `content`) y vuelve a cortar cada texto al ancho final para aplicar la alineación. parley aplica la alineación al cortar las líneas, así que `set_alignment` va antes de `break_all_lines`.

Todo el layout está en píxeles lógicos. El factor de escala del monitor (125 %, 150 %…) se aplica una sola vez como transformación al dibujar, así que el DPI fraccional no afecta al layout.

## Campos de texto (`ly.input`)

El nodo `Input` guarda su valor en `text` y su estado de edición en `edit` (`Edit`): la selección de parley, el desplazamiento horizontal, el placeholder y el modo contraseña. La lógica está en `layrs-core/src/edit.rs`.

- **Una sola línea.** El layout del input se construye sin cortes de línea. Su tamaño no depende del texto: mide 200 px de ancho natural (0 como mínimo) y una línea de alto.
- **Selección.** Se usa `parley::Selection` sobre el layout ya construido para mover el cursor, seleccionar palabras y convertir clics en posiciones. Cada edición reemplaza un rango del `String`, reconstruye el layout y coloca el cursor por índice de byte.
- **Contraseña.** Se dibuja un `•` por cada carácter. Las posiciones del layout (3 bytes por `•`) se convierten a posiciones del valor real con `to_value` y `to_display`. En modo contraseña no se puede copiar ni cortar.
- **Desplazamiento.** `reveal_caret` mueve `scroll` para que el cursor siempre quede dentro del área de contenido. Se llama tras cada edición y tras cada layout.
- **Foco.** `Ui` guarda el nodo con foco. El clic, Tab/Shift+Tab (en orden del árbol), Escape y `Node.focus()` lo cambian. El estado `focus` activa la capa de estilo `focus=`.
- **Teclado.** `layrs-core` no depende de winit: define su propio `Key` y `Mods`. `Mods.command` es Ctrl en Windows y Linux, y Cmd en macOS. Ctrl+Alt (AltGr) no cuenta como comando, para que `@` y otros caracteres se puedan escribir en teclados europeos. El texto escrito llega por `insert_text` con lo que winit entrega en `KeyEvent.text`, así que las teclas muertas (`´` + `a` = `á`) funcionan.
- **Portapapeles.** El core recibe un `&mut dyn Clipboard`; la plataforma lo implementa con `arboard` y los tests con uno falso.
- **Parpadeo.** El cursor parpadea cada 530 ms contados desde la última edición o movimiento. La plataforma pide despertar con `ControlFlow::WaitUntil(next_blink)` y repinta. Sin foco, el bucle duerme con `Wait`.

## Eventos

`Ui` acumula los eventos (`Click`, `Change`, `Submit`, `Focus`, `Blur`) y la plataforma los saca con `take_events()` después de cada entrada y de cada lote de comandos. En Python, `next_event` devuelve `(tipo, id, dato)` y `_dispatch` busca el handler en `handlers[id][tipo]`.

Con `bind=`, el input y la señal se sincronizan en los dos sentidos sin bucles: el último valor que llegó de la UI se guarda en `synced`, y el efecto que manda `set_text` solo actúa si el valor de la señal es distinto. `SetText` sobre un input no emite `Change`.

## Hilos

```
hilo principal (sin GIL)                hilo layrs-dispatch (Python)
────────────────────────                ────────────────────────────
winit + layout + render  ── clic ──▶    callback del usuario
         ▲                                     │ efectos → comandos
         └──────── flush (lote) ◀──────────────┘
```

- `ly.run()` libera el GIL y entra en el bucle de winit en el hilo principal (macOS lo exige).
- Los eventos (clics) viajan por un canal a un hilo de Python que ejecuta los callbacks.
- Los cambios que produce un callback se acumulan en `PENDING` y se envían juntos con `flush()` al terminar. El hilo de UI los aplica todos antes del siguiente frame, así que nunca se pinta un estado a medias.
- Durante `ly.run()` se restaura el manejo por defecto de Ctrl+C, porque el hilo principal no ejecuta código Python y no podría atender la señal.

## Estado reactivo

`ly.state` crea un `Signal`. Leerlo dentro de un `Effect` registra la dependencia; al cambiarlo se vuelven a ejecutar sus efectos. Los argumentos que son funciones o señales (`ly.text(lambda: ...)`, `color=lambda: ...`, `visible=state.loading`) se envuelven en un efecto que manda `set_text` o `set_style` solo cuando su valor cambia. Las dependencias se recalculan en cada ejecución, así que una rama que deja de leerse deja de suscribirse.

## Ventana y primer frame

La ventana se crea oculta y se muestra justo antes de presentar el primer frame, para evitar un destello blanco. En Windows una ventana oculta no recibe `RedrawRequested` y su superficie devuelve `Occluded`, por eso el primer frame se pinta directamente tras inicializar y la ventana se hace visible antes de pedir la textura.

El tamaño de la superficie se limita a `max_texture_dimension_2d` del dispositivo.
