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

## Valores configurables

Casi todo lo visual sale del estilo de cada widget, con su valor por defecto en el tema:

| Estilo del widget | Valor por defecto (tema) | Uso |
|---|---|---|
| `placeholder_color` | `ly.theme(placeholder_color=...)`, `muted` | texto de ayuda del input |
| `selection_color` | `ly.theme(selection_color=...)`, `primary/30` | fondo de la selección |
| `caret_color` | el `color` del widget | cursor de texto |
| `scrollbar` | `ly.theme(scrollbar={"show": ...})`, `hover` | `hover`, `always` o `never` |
| `scrollbar_color` | `ly.theme(scrollbar={"color": ...})`, `muted` | color del pulgar |
| `scrollbar_size` | `ly.theme(scrollbar={"size": ...})`, 6 | grosor en px; la zona de clic es 10 px mayor |

Además, en el tema: `scrollbar={"min_thumb": 24}`, `scroll_step=48` (px por paso de rueda), `input_width=200` (ancho natural de un input sin `w` ni `grow`), `caret_blink` y `double_click` en ms. Estos dos últimos, si no se configuran, se leen del sistema operativo: en Windows con `GetCaretBlinkTime` y `GetDoubleClickTime`, y en otras plataformas por ahora 530 y 500 ms. `caret_blink=0` deja el cursor fijo.

`ly.input(password=True)` usa `•` y `password="*"` usa otro carácter. `ly.app(reply_wait=32)` es el máximo de ms que la ventana espera a Python antes de pintar un scroll de lista.

Siguen fijos, a propósito: el margen de 2 px entre la barra y el borde, el avance de página del 90 % y la tolerancia de 4 px del doble clic. Para descartar nodos fuera de la vista ya no se usa un margen fijo: se calcula lo que ocupa cada nodo (su caja, su texto y su sombra). Además, solo se descartan hojas y contenedores que recortan, porque los hijos de otros nodos pueden salirse de su caja.

## Campos de texto (`ly.input`)

El nodo `Input` guarda su valor en `text` y su estado de edición en `edit` (`Edit`): la selección de parley, el desplazamiento horizontal, el placeholder y el modo contraseña. La lógica está en `layrs-core/src/edit.rs`.

- **Una sola línea.** El layout del input se construye sin cortes de línea. Su tamaño no depende del texto: mide 200 px de ancho natural (0 como mínimo) y una línea de alto.
- **Selección.** Se usa `parley::Selection` sobre el layout ya construido para mover el cursor, seleccionar palabras y convertir clics en posiciones. Cada edición reemplaza un rango del `String`, reconstruye el layout y coloca el cursor por índice de byte.
- **Contraseña.** Se dibuja la máscara (`•` por defecto) por cada carácter. Las posiciones del layout (bytes de la máscara) se convierten a posiciones del valor real con `to_value` y `to_display`. En modo contraseña no se puede copiar ni cortar.
- **Desplazamiento.** `reveal_caret` mueve `scroll` para que el cursor siempre quede dentro del área de contenido. Se llama tras cada edición y tras cada layout.
- **Foco.** `Ui` guarda el nodo con foco. El clic, Tab/Shift+Tab (en orden del árbol), Escape y `Node.focus()` lo cambian. El estado `focus` activa la capa de estilo `focus=`.
- **Teclado.** `layrs-core` no depende de winit: define su propio `Key` y `Mods`. `Mods.command` es Ctrl en Windows y Linux, y Cmd en macOS. Ctrl+Alt (AltGr) no cuenta como comando, para que `@` y otros caracteres se puedan escribir en teclados europeos. El texto escrito llega por `insert_text` con lo que winit entrega en `KeyEvent.text`, así que las teclas muertas (`´` + `a` = `á`) funcionan.
- **Portapapeles.** El core recibe un `&mut dyn Clipboard`; la plataforma lo implementa con `arboard` y los tests con uno falso.
- **Parpadeo.** El cursor parpadea con el periodo del tema o del sistema contados desde la última edición o movimiento. La plataforma pide despertar con `ControlFlow::WaitUntil(next_blink)` y repinta. Sin foco, el bucle duerme con `Wait`.

## Scroll (`ly.scroll`)

`ly.scroll` crea dos nodos: uno exterior de tipo `Scroll`, que es la ventana visible, y uno interior de tipo `Box` con el contenido y `shrink=0`. El interior evita el problema clásico de flex: dentro de un contenedor de alto fijo, los hijos con alto propio se encogerían hasta caber. Python reparte las propiedades: las de contenido (`direction`, `gap`, `p*`, `align`, `justify`, `wrap`, `center`, `display`, `cols`, `rows`) van al interior y el resto (tamaño, fondo, borde, `grow`…) al exterior. El relleno, por lo tanto, se desplaza junto con el contenido. `Node.__enter__` mete a los hijos en el nodo interior.

- **Layout.** Taffy recibe `Overflow::Scroll` con `scrollbar_width = 0`, así el contenedor puede encogerse (su tamaño mínimo automático es 0) y no reserva espacio para la barra. Tras el layout, `measure_scroll` calcula el tamaño del contenido a partir de los hijos, limita el desplazamiento y `place` coloca a los hijos restando ese desplazamiento.
- **Desplazar no recalcula el layout.** Solo se vuelve a ejecutar `place` y se actualiza el hover, porque el contenido se movió bajo el ratón.
- **Rueda.** Se mueve el `Scroll` más interno bajo el puntero que todavía pueda avanzar en esa dirección. Si ya llegó al tope, la rueda pasa al de fuera. Una línea de rueda equivale a 48 px. Shift+rueda desplaza en horizontal.
- **Barra.** Va superpuesta, sin ocupar espacio, y solo se ve con el ratón encima o mientras se arrastra. La zona sensible mide 14 px. Arrastrar el pulgar mueve el contenido en proporción; un clic en el carril avanza o retrocede el 90 % de la vista.
- **`scroll_to(y="end")`** fija el desplazamiento al final (`pinned`): si el contenido crece o la ventana cambia de tamaño, sigue abajo. Se suelta en cuanto el desplazamiento cambia por otra vía (rueda, barra, foco).
- **Foco.** Al enfocar un input se desplazan sus ancestros `Scroll` hasta dejarlo visible.
- **Pintado.** El `Scroll` siempre recorta a su forma. No se pintan los nodos que quedan a más de 32 px fuera del área visible, que es la intersección de los recortes de sus ancestros.

## Lista virtual (`ly.list`)

`ly.list(items, row, row_height=40)` es un `ly.scroll` vertical cuyo contenido es `[espaciador arriba, filas, espaciador abajo]`. Todas las filas miden exactamente `row_height`, así el rango visible sale de una división y el contenido mide `len(items) * row_height` sin medir nada. Por eso `gap` no se admite: el espacio va dentro de cada fila.

- **Quién decide.** Rust solo informa: cada `Scroll` emite `Event::Scroll(id, [x, y, ancho, alto])` cuando cambia su desplazamiento o su tamaño visible (una vez por cambio). Python (`lists.py`) calcula el rango `[inicio, fin)` con `overscan` filas de margen a cada lado, elimina las filas que salieron, ajusta los dos espaciadores y crea las nuevas en su posición (`create` con `index`). Cada fila va dentro de una caja de alto fijo.
- **Primer frame.** Antes de conocer el tamaño real se supone una vista de 1200 px, para que el primer frame ya tenga filas.
- **Sin huecos al desplazarse.** Un `Scroll` marcado con `watch_scroll` hace que la plataforma no pinte un frame desplazado hasta que Python responda (cualquier `flush` despierta el bucle, aunque vaya vacío), con un máximo de 32 ms. Construir una página de filas tarda unos 3 ms en Python. El primer frame nunca se pospone: en Windows una ventana oculta no recibe `RedrawRequested`.
- **Eventos agrupados.** El despachador de Python saca todos los eventos pendientes de una vez y de cada `Scroll` se queda solo con el último, así no se queda atrás si se arrastra la barra rápido. Después hace un único `flush`.
- **Filas sin suscripciones cruzadas.** `row` se ejecuta con `untracked`, así leer una señal mientras se construye una fila no hace que la lista entera dependa de ella. Las señales dentro de la fila se usan con `lambda` como en cualquier otro widget.
- **Precisión.** Las posiciones son `f32`. Con más de 16,7 millones de px de contenido, los valores dejan de ser enteros exactos. Si `row_height` es múltiplo de 4 (44, 48…), las filas siguen alineadas hasta 67 millones de px; por ejemplo, 1 000 000 de filas de 44 px se ven bien.

## Dueños de los nodos

Cada `Node` es dueño de los nodos que se crean dentro de su bloque `with` (también los que se agregan después, en un callback, con `with nodo:`). `remove()` libera los efectos y handlers del nodo y de todos sus descendientes, y se quita de la lista de su dueño. Sin esto, cada fila destruida de una lista dejaría efectos vivos.

## Eventos

`Ui` acumula los eventos (`Click`, `Change`, `Submit`, `Focus`, `Blur`, `Scroll`) y la plataforma los saca con `take_events()` después de cada entrada y de cada lote de comandos. En Python, `next_event` devuelve `(tipo, id, dato)` y `_dispatch` busca el handler en `handlers[id][tipo]`.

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
