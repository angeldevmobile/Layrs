# Arquitectura interna

Este documento explica cómo está organizado el código. El código fuente lleva pocos comentarios a propósito: las explicaciones viven aquí.

## Crates

| Crate | Responsabilidad |
|---|---|
| `layrs-style` | Parseo de estilos (`"1 dashed danger"`, `"primary/40"`, `"2rem"`), tema, paleta, valores responsive y estados. No depende de nada. |
| `layrs-text` | Envuelve a parley: construye layouts de texto con las fuentes del sistema y los corta a un ancho. |
| `layrs-core` | Árbol de nodos, puente con taffy, hit testing, hover, pressed y clics. No sabe nada de ventanas ni GPU. |
| `layrs-icons` | Iconos de Lucide incluidos en el binario (`data/lucide.txt`, generado con `tools/gen_icons.py`). Cada icono se convierte a `kurbo::BezPath` la primera vez que se pide. |
| `layrs-render` | Recorre el árbol ya medido y lo dibuja sobre un `Canvas`: `vello::Scene` (GPU) o `CpuCanvas` (vello_cpu). |
| `layrs-platform` | Ventana (winit), superficie (softbuffer en CPU, wgpu en GPU), bucle de eventos y cola de comandos. |
| `layrs-py` | Módulo `layrs._layrs` (PyO3). Traduce dicts de Python a `Value` y los manda como comandos. |

El paquete de Python (`python/layrs/`) es delgado: construye el árbol con bloques `with`, gestiona el estado reactivo y despacha callbacks.

## Flujo de un estilo

1. Python pasa una lista de dicts: primero los de `style=`, luego los argumentos directos.
2. `layrs-py` convierte cada dict en `Value` y lo parsea con `Decl::parse`. Los errores (propiedad desconocida, color inválido…) se lanzan como `ValueError` en el momento de crear el nodo, no al pintar. Los nombres de colores del tema (`bg="brand"`) se revisan contra una copia del tema que `layrs-py` guarda en `KNOWN_THEME` y que acumula cada `ly.theme(...)`; un nombre desconocido da `color desconocido 'brnad' (¿quisiste decir 'brand'?)` con la lista de colores y cómo agregar uno. Por eso `ly.theme(colors=...)` debe llamarse antes de crear los nodos que usan esos colores.
3. `Decl` guarda las propiedades base y una capa por estado (`hover`, `pressed`, `focus`, `disabled`, `active`). Cada capa es un `Option<Box<Props>>` que solo se reserva si se usa, y los nodos viven en `Vec<Option<Box<Node>>>`: así un nodo ocupa unos 4 KB en vez de 17 KB. Al insertar un hijo se usa `insert_child_at_index` de taffy en lugar de reescribir la lista de hijos, para que añadir miles de hijos a un mismo padre no sea cuadrático. Cada propiedad puede ser `Responsive::One` o `Responsive::By` (valores por breakpoint).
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

Cada nodo tiene un nodo espejo en taffy. Los nodos con texto son hojas con contexto: taffy llama al medidor, que corta el texto con parley al ancho disponible (`MinContent` = ancho 0, `MaxContent` = sin límite). Con `truncate=True` el texto no se corta en líneas y su ancho mínimo es 0, para que pueda encogerse en una fila. Las palabras de 20 caracteres o más (URLs, rutas, hashes) se parten si no caben en la línea y no fijan el ancho mínimo; las más cortas nunca se parten, para que una etiqueta en un botón estrecho no se rompa letra a letra. En los campos de texto se parte cualquier palabra que no quepa.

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

Siguen fijos, a propósito: el margen de 2 px entre la barra y el borde, el avance de página del 90 % y la tolerancia de 4 px del doble clic. Para descartar nodos fuera de la vista ya no se usa un margen fijo: se calcula lo que ocupa cada nodo (su caja, su texto y su sombra). Cada nodo guarda además en `bounds` la unión de su caja con los `bounds` de sus hijos (salvo si recorta, scroll o lista, porque entonces nada sale de su caja). El render se salta un subárbol entero cuando su `bounds`, ampliado 64 px para sombras y anillos, queda fuera de la vista; solo no se descarta si está escalado o en transición.

## Transiciones

`transition=` (ms: `120`, `"120ms"`, `"0.2s"` o `"theme"`) y `easing=` (`linear`, `ease`, `ease-in`, `ease-out`, `ease-in-out`, curvas de CSS) animan el cambio entre dos estilos. Valen para cualquier cambio: estados (`hover`, `pressed`, `focus`, `active`, `disabled`), un estilo reactivo que cambia o el cambio de tema claro/oscuro. El tema define `transition=120` y `easing="ease"`; botones, inputs y `ly.nav` usan `transition="theme"` por defecto. El resto de nodos no anima salvo que se pida.

- **Qué se anima.** `Visual` (en `layrs-core/src/anim.rs`) reúne lo que se interpola: `bg`, `color`, bordes (ancho y color), `radius`, `opacity`, `scale`, la sombra (desplazamiento, desenfoque y opacidad) y el `stroke` de los iconos. Los colores se mezclan premultiplicados por su alfa, así un borde que aparece desde transparente no pasa por negro. El tamaño se anima aparte (ver «Tamaño»). `translate_x` y `translate_y` desplazan el dibujo sin tocar el layout (como `translate` en CSS); los clics usan la posición sin desplazar.
- **Cómo.** `restyle` guarda el `Visual` que se veía en ese instante como origen de una `Transition` y pone el estilo nuevo como destino. Si llega otro cambio a mitad de camino, la nueva transición sale desde donde estaba la anterior, sin saltos. El render pinta `node.visual(ahora)`.
- **Frames.** `Ui::animating(ahora)` dice si queda alguna transición (y devuelve `true` una vez más al terminar, para pintar el valor final). La plataforma pide un repintado en `about_to_wait` mientras sea así; pedirlo dentro del propio `RedrawRequested` no sirve en Windows, porque se pierde al validar la ventana. Sin transiciones la ventana vuelve a dormir.

### Aparecer y desaparecer

Las capas `enter=` y `exit=` describen cómo se ve un nodo justo antes de aparecer y justo después de irse (como `@starting-style` en CSS). Se aplican encima del estilo de ese momento, así que solo hace falta lo que cambia: `enter={"opacity": 0, "translate_y": -16}`. En Python hay atajos que se combinan con `|` o en `style=[...]`: `ly.fade`, `ly.pop` (opacidad y escala 0,95) y `ly.slide("up" | "down" | "left" | "right", distance=16)`.

- **Duración.** La del nodo (`transition=`) o, si no tiene, la del tema. Tener `enter`/`exit` basta para animar.
- **Aparecer.** Al crear un nodo con `enter`, y cada vez que pasa de oculto a visible (`visible=`, `hidden`, `hide_below`…). Sin `enter` no hay animación de entrada, así no se anima toda la ventana al abrir ni las filas de las listas.
- **Ocultar.** Si el nodo tiene `exit`, queda como «fantasma» (`node.leaving = Some(Leaving::Hide)`): el layout ya lo trata como oculto y el resto se acomoda al instante, pero se sigue pintando en su último sitio hasta terminar. `place` no lo toca, así conserva su rectángulo y el de sus hijos. No recibe clics ni foco. Si vuelve a mostrarse a mitad de camino, la entrada sale desde donde iba.
- **Eliminar.** `Command::Remove` sobre un nodo con `exit` lo marca `Leaving::Remove`, le pone `hidden` en taffy y lo borra de verdad (`remove_now`) cuando acaba la animación; `restyle` ya no lo toca. Las filas de `ly.list` se borran sin animar. En Python, `Node.remove()` libera los efectos al momento como siempre.
- **Cerrar el hueco.** Si `exit` (o `enter`) lleva `w` u `h` en px, el nodo se queda en el layout mientras se encoge hasta ese tamaño (o crece desde él), y lo de alrededor se mueve con él. Atajos: `ly.collapse` (`h=0`) y `ly.collapse_x` (`w=0`), que se combinan: `ly.pop | ly.collapse`. Sin `w`/`h` en `exit`, el nodo sale del layout al instante y el fantasma puede quedar encima de lo que ocupa su lugar.

### Tamaño

Con `transition=`, un cambio de estilo que cambia el layout del nodo (`w`, `h`, `padding`, `margin`, `gap`, `grow`, un punto de corte…) anima su tamaño real, aunque los valores sean `auto` o porcentajes (en `resize.rs`):

1. `restyle` guarda el tamaño que tenía (`node.rect`, que a mitad de otra animación es el intermedio) y deja el estilo nuevo sin tocar.
2. En `layout()`, la primera pasada mide el tamaño final con el estilo nuevo (`measure_resizes`). Si cambió, la animación empieza ahí y una segunda pasada fija el tamaño de partida, así nunca se ve un frame con el tamaño final.
3. Cada frame, `step_resizes` pone en taffy el tamaño interpolado (`size` fijo, `min_size` 0 y, si es el eje principal del padre, sin `grow`/`shrink`) y `Ui::animating` marca el layout como sucio. Padding, margin y gap se interpolan si antes y después son números.
4. Al terminar se vuelve al estilo real.

Mientras cambia de tamaño el nodo recorta su contenido. Al encogerse por debajo de su padding más su borde, estos se escalan para poder llegar a 0, y si se encoge hasta 0 en el eje principal del padre se come también el `gap` con un margen negativo, así no queda un salto final. El tamaño final se mide una sola vez: si el contenido cambia durante la animación, el ajuste llega al terminar. El texto dentro de un nodo que cambia de ancho se vuelve a cortar en cada frame.

## Campos de texto (`ly.input`)

El nodo `Input` guarda su valor en `text` y su estado de edición en `edit` (`Edit`): la selección de parley, el desplazamiento horizontal, el placeholder y el modo contraseña. La lógica está en `layrs-core/src/edit.rs`.

- **Una sola línea.** El layout del input se construye sin cortes de línea. Su tamaño no depende del texto: mide 200 px de ancho natural (0 como mínimo) y una línea de alto.
- **Varias líneas (`ly.textarea`).** Es el mismo nodo `Input` con `SetRows { min, max }`, que activa `Edit.rows` y le pone un `Scroller` vertical; rueda, barra, selección, portapapeles, IME y estilos se comparten. El texto se corta al ancho del contenido y la altura sigue al texto entre `min` y `max` filas (`max_rows=None` la deja fija en `rows`). Enter inserta un salto, Ctrl+Enter emite `Submit`, las flechas y RePág/AvPág se mueven por líneas y el triple clic selecciona el párrafo. Al enfocar no se selecciona todo. `\r\n` se guarda como `\n`. El cursor solo se trae a la vista tras editar o moverlo (`Edit.reveal`), para que la rueda pueda alejarse de él. El texto se guarda por párrafos (`layrs-text/src/field.rs`), cada uno con su layout de parley: `Field::update` compara el texto nuevo con el anterior y rehace solo los párrafos que cambian, y al pintar se saltan los que no se ven. Una tecla cuesta 0,1 ms con 100 KB y 2 ms con 1 MB (editar, layout y escena; `bench.rs`). Un párrafo de más de 4 KB se parte, al editarlo, en trozos de ~1 KB cortados en inicios de línea (`Paragraph::soft`); se rehacen los trozos tocados y los siguientes solo hasta que los cortes vuelven a coincidir: 1,1 ms con 100 KB sin saltos de línea. La primera tecla paga el corte (~20 ms) y también la primera tras cambiar el ancho, porque entonces los trozos se vuelven a unir. Se quedan enteros los párrafos centrados o a la derecha y los que tienen texto de derecha a izquierda. Peor caso: un texto que repite la misma frase puede no volver a coincidir y rehacerse entero (~45 ms). Los lectores de pantalla reciben un `MultilineTextInput` con un tramo por línea.
- **Selección.** `layrs_text::Selection` guarda posiciones del texto entero; `Field` las lleva al párrafo que toca y usa ahí `parley` para mover el cursor, seleccionar palabras y convertir clics en posiciones. Un test compara todo con un único layout de parley sobre textos al azar. Cada edición reemplaza un rango del `String`, rehace los párrafos afectados y coloca el cursor por índice de byte.
- **Deshacer y rehacer (`history.rs`).** Cada campo guarda pasos con lo que se quitó y lo que se puso, no copias del texto (máximo 1000 pasos u 8 MB). Escribir se agrupa por palabras y borrar letra a letra cuenta como un paso; pegar, cortar, cambiar una selección, confirmar el IME o un salto de línea son pasos propios. Deshacer devuelve también la selección y emite `Change`, así que `bind=` y `on_change` se enteran. Un `SetText` de la app borra el historial, para que Ctrl+Z no meta el texto de un documento en otro; la excepción es la respuesta a un `Change` (por ejemplo, un `on_change` que pasa a mayúsculas): si llega en menos de 500 ms, sin otra tecla ni clic en medio y no vacía el campo, se une al último paso. Si dos documentos tienen el mismo texto, el cambio no se nota y el historial sigue: conviene crear un campo por documento con `ly.dynamic`. Las contraseñas no guardan historial.
- **Contraseña.** Se dibuja la máscara (`•` por defecto) por cada carácter. Las posiciones del layout (bytes de la máscara) se convierten a posiciones del valor real con `to_value` y `to_display`. En modo contraseña no se puede copiar ni cortar.
- **Desplazamiento.** `reveal_caret` mueve `scroll` para que el cursor siempre quede dentro del área de contenido. Se llama tras cada edición y tras cada layout.
- **Foco.** `Ui` guarda el nodo con foco. Reciben foco los inputs y todo lo clicable (`ly.button`, que es clicable siempre, tenga `on_click` o no, como un `<button>` de HTML; cualquier nodo con `on_click`; los elementos de `ly.nav`), si no están deshabilitados ni ocultos. El clic, Tab/Shift+Tab (en orden del árbol), Escape y `Node.focus()` lo cambian. En un nodo clicable con foco, Enter o Espacio lo marcan `pressed` mientras la tecla está abajo y emiten `Click` al soltarla (`Ui::key_up`); en un input, Espacio escribe un espacio.
- **Grupos con flechas.** Un nodo marcado con `SetArrows` es un grupo: dentro, las flechas mueven el foco entre sus nodos enfocables (arriba/abajo si el grupo es columna, izquierda/derecha si es fila, según su `direction` resuelta, también la responsive), con vuelta al llegar al final; Inicio y Fin van al primero y al último. Tab entra al grupo una sola vez, por el elemento con foco, el `active` o el primero, y la siguiente Tab sale (como el «roving tabindex» de ARIA). Las flechas solo mueven el foco; Enter o Espacio activan. Dentro de un input las flechas siguen moviendo el cursor.
- **`focusable=False`.** Cualquier nodo acepta `focusable=` (también una señal), que llega con `SetFocusable`. Con `False` sigue recibiendo clics, pero nunca toma el foco: Tab y las flechas lo saltan, `Node.focus()` no hace nada y un clic sobre él no le quita el foco a lo que lo tenía (útil para botones de barra de herramientas junto a un input). Si se le quita la posibilidad mientras tiene el foco, lo pierde. En general, `focus()` ignora los nodos que no pueden tener foco en lugar de desenfocar el actual.
- **Selección.** Cualquier nodo acepta `selected=` (valor, señal o función), que activa el estado `active` con `SetActive`, el mismo que usa `ly.nav`. Si el nodo no define una capa `active=`, se usa `{"bg": "primary/15"}`. Como `active` gana a `hover`, una fila seleccionada se sigue viendo seleccionada con el ratón encima.
- **Eventos de foco.** Cualquier nodo acepta `on_focus` y `on_blur` (antes, solo `ly.input`). En una lista sirven para que la selección siga al foco.
- **Foco visible.** `Focus.keyboard` recuerda si lo último fue teclado o ratón (como `:focus-visible` en CSS). El estado `focus` activa la capa `focus=` siempre; `focus_visible` activa la capa `focus_visible=` solo si el foco llegó con el teclado, salvo en los inputs, donde siempre está. Un clic enfoca un botón sin mostrar el anillo; mover el ratón no lo quita.
- **Anillo.** `ring="2 primary/60"` y `ring_offset=2` dibujan un contorno por fuera de la caja que no ocupa lugar en el layout y se anima con `transition=`. El anillo se recorta hacia dentro para caber en el área visible de sus ancestros (lista, scroll, ventana): una fila pegada al borde lo muestra entero en lugar de cortado. Un nodo clicable con foco visible y sin capa `focus_visible=` ni `ring` propios usa el del tema: `ly.theme(focus_ring="2 primary/60", focus_ring_offset=2)` (`focus_ring=0` lo quita). Los bordes, en cambio, se dibujan por dentro de la caja, igual que los cuenta taffy.
- **Teclado.** `layrs-core` no depende de winit: define su propio `Key` y `Mods`. `Mods.command` es Ctrl en Windows y Linux, y Cmd en macOS. Ctrl+Alt (AltGr) no cuenta como comando, para que `@` y otros caracteres se puedan escribir en teclados europeos. El texto escrito llega por `insert_text` con lo que winit entrega en `KeyEvent.text`, así que las teclas muertas (`´` + `a` = `á`) funcionan.
- **IME.** El texto en composición (`Edit::preedit`) no toca el valor: solo entra en el layout, en el sitio de la selección, y se pinta subrayado (más grueso el tramo elegido). `Ui::commit_text` lo confirma con un único `Change`; si se cancela, vuelve la selección que había. Mientras se compone, el core ignora las teclas, que son del IME. Al hacer clic o perder el foco se confirma lo escrito; un `SetText` desde Python lo descarta. `layrs-platform/src/ime.rs` traduce los eventos de winit, coloca la ventana de candidatos con `Ui::ime_area` y, si la composición terminó por parte de la UI, la cancela en el sistema e ignora lo que llegue de ella, para no insertar dos veces. En contraseñas el IME está desactivado.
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

`ly.list(items, row, key=..., gap=0, estimate=None, overscan=200, axis="y")` crea un nodo `List`. La virtualización vive en Rust (`layrs-core/src/vlist.rs`); Python solo construye y destruye filas cuando Rust se lo pide.

- **Filas fuera del árbol de taffy.** El nodo `List` es una hoja para taffy, con el tamaño que le dé su estilo. Cada fila es un nodo raíz de taffy aparte: Rust lo calcula con el ancho de la lista y alto libre (`MaxContent`), así mide su alto real. Las filas pueden medir cualquier cosa y cambiar de alto (un texto que se corta en más líneas, un estilo nuevo).
- **Altos en un árbol de Fenwick.** `VList` guarda el alto medido de cada elemento (o `NaN` si todavía no se construyó) y un árbol de Fenwick en `f64` con `alto + gap` por elemento. Con eso se calcula en O(log n) dónde empieza cada fila, qué fila hay en un píxel y el alto total. Los elementos sin medir usan `estimate`; si no se da, se toma el promedio de las primeras filas medidas, una sola vez.
- **Posición como ancla.** La posición es `(índice, px dentro de esa fila)`, no un número absoluto. Las filas se colocan en relación con la fila ancla y todas las cuentas grandes se hacen en `f64`; solo llegan a `f32` coordenadas cercanas a la vista. Por eso no hay pérdida de precisión con ningún tamaño (hay un test con 50 millones de filas). Y como el ancla es una fila, si cambia el alto de filas de arriba o se agregan elementos antes, lo que estás viendo no salta.
- **Rangos.** Tras colocar las filas, Rust calcula el rango `[inicio, fin)` que cubre la vista más `overscan` px por arriba y por abajo, y si cambió emite `Event::ListRange`. Python (`lists.py`) quita las filas que salieron y construye las que faltan, cada una dentro de una caja que Rust ubica con `list_slot(lista, nodo, índice)`. Rust espera esa respuesta antes de pintar (ver abajo).
- **Primer frame.** Python construye de entrada las filas que caben en la ventana según el estimado, para que el primer frame no salga vacío; luego Rust corrige el rango.
- **Cambiar `items`.** Python compara las claves (`key=`, por defecto el elemento mismo si se puede usar como clave de dict) de las filas construidas con las de los nuevos elementos. Solo busca a ±1000 posiciones de las filas construidas, así no recorre un millón de elementos en cada cambio. Una fila se conserva si su clave sigue y el elemento es igual (`is` o `==`); si `row` recibe el índice, además el índice tiene que ser el mismo. `list_reset(lista, cantidad, conservadas)` le dice a Rust el nuevo índice de cada fila conservada: Rust mantiene su alto medido y, si era la fila ancla, el ancla la sigue.
- **Scroll.** La rueda, la barra y `scroll_into_view` mueven el ancla con desplazamientos relativos en `f64`; `scroll_to(y=...)` y el arrastre de la barra usan posiciones absolutas. `scroll_to(y="end")` deja la lista pegada al final aunque lleguen elementos; `scroll_to_index(i)` pone la fila `i` arriba.
- **Sin huecos al desplazarse.** Cuando cambia el rango, la plataforma no pinta el frame hasta que Python responde (cualquier `flush` despierta el bucle, aunque vaya vacío), con un máximo de `ly.app(reply_wait=32)` ms. Construir una página de filas tarda unos 3 ms en Python. El primer frame nunca se pospone: en Windows una ventana oculta no recibe `RedrawRequested`.
- **Eventos agrupados.** El despachador de Python saca todos los eventos pendientes de una vez y de cada lista se queda solo con el último `range` y el último `scroll`. Después hace un único `flush`.
- **Teclado.** Si el foco está en una fila (o dentro de ella), arriba/abajo van a la fila anterior o siguiente, RePág/AvPág saltan el alto de la vista e Inicio/Fin van a la primera y la última; no hay vuelta al llegar al final. Se enfoca lo primero enfocable de la fila destino, y las filas sin nada enfocable se saltan. Si la fila destino todavía no existe, `Ui.list_target` la recuerda: Rust mueve la posición lo justo para que entre en la vista, pide el rango y, al final de cada `layout`, `reach_list_target` la enfoca en cuanto Python la construyó. Cualquier otro cambio de foco cancela el destino. Tab entra en la lista una sola vez: por la última fila enfocada (`VList.last_focus`, que sigue a la fila cuando cambian los `items`) o la primera visible. La fila con foco no se destruye aunque salga del rango: `Event::ListRange` lleva un cuarto valor, `keep`, con su índice, y Python la conserva; la siguiente flecha sigue desde ella. Cuando pierde el foco, el siguiente rango ya no la incluye.
- **Scroll horizontal.** Con `axis="both"` la lista activa también el eje x. Las filas se miden con ancho propio (`auto`, mínimo el de la vista, ancho disponible `MaxContent`); `VList.content_w` guarda la fila más ancha vista hasta ahora y todas las filas se vuelven a medir con ese ancho, así los fondos llegan hasta el final y las filas se desplazan juntas. El ancho solo crece mientras no cambien los `items` (`list_reset` lo pone a 0). `scroll_into_view` no toca el eje x de una lista, para que las flechas no muevan el desplazamiento lateral.
- **Filas sin suscripciones cruzadas.** `row` se ejecuta con `untracked`, así leer una señal mientras se construye una fila no hace que la lista entera dependa de ella.

## Diálogos (`ly.dialog`)

`ly.dialog(open, on_close=None, backdrop="black/55", style=None, **estilos)` crea dos nodos: una capa (`Kind::Layer`) con el fondo oscuro y, dentro, el panel donde se construye lo que va en el `with`. Los dos siguen a `open` con `visible=`; la capa entra con `fade` y el panel con `pop`. Si `open` es una señal y no se da `on_close`, cerrar la pone en `False`.

- **Por encima de todo.** En Rust la capa siempre cuelga de la raíz, aunque Python la cree dentro de otra vista, y los demás hijos de la raíz se insertan antes de la primera capa. Para taffy es `position: absolute` con `inset: 0`, así que cubre la ventana sin mover el resto. Se pinta la última y `hit_path` la encuentra primero, por eso lo de abajo no recibe hover, clics ni rueda.
- **Ancla.** La capa guarda en `anchor` el nodo donde se creó; al quitar ese nodo (por ejemplo, al destruir una vista) se quitan también sus capas.
- **Modal.** `Ui::modal()` es la última capa visible. Tab recorre solo lo enfocable de esa capa. Esc emite `Event::Dismiss(capa)`, igual que un clic que termina sobre el fondo mismo; un clic en un hueco del panel no cierra (`click_target` corta en la capa si el clic no fue sobre ella).
- **Foco.** Al abrirse, la capa recuerda el foco que había y, al final del siguiente `layout` (cuando sus hijos ya son visibles), enfoca lo primero enfocable que tenga. Al cerrarse, devuelve el foco a donde estaba si ese nodo sigue visible.

## Diálogos de archivo (`ly.open_file`…)

- **rfd.** `layrs-platform/src/dialogs.rs` envuelve `rfd::AsyncFileDialog` (0.18): en Windows el `IFileDialog` del sistema, en macOS `NSOpenPanel`/`NSSavePanel`, en Linux el portal XDG. `file_dialog(FileDialog, FileRequest)` devuelve las rutas elegidas, vacío si se cancela.
- **Modal.** Al crear la ventana se guarda en `PARENT` (y se borra al salir de `run_app`); el diálogo la usa como padre, así que el sistema la deshabilita mientras está abierto.
- **Sin bloquear la UI.** El diálogo se espera con `pollster::block_on` en el hilo que lo pide. En Python, `files.py` lo lanza con `asyncio.to_thread` y `_layrs.file_dialog` suelta el GIL (`py.detach`), así que ni el bucle de asyncio ni el de winit se paran.
- **Filtros.** `files.py` acepta `{"Imágenes": ["png", ".jpg", "*.gif"]}` y deja solo la extensión; una lista vacía se convierte en `*`.

## Menús y bandeja (`ly.menu_bar`, `context_menu=`, `ly.tray`)

Python (`menus.py`) describe el menú con tuplas y manda órdenes `Shell` por una cola aparte de los `Command`. `layrs-platform/src/menus.rs` tiene lo común (construir menús con `muda`, bandeja con `tray-icon`) y `native/` lo propio de cada sistema:

- **Windows** (`windows.rs`) y **macOS** (`macos.rs`): menús del sistema. En macOS se antepone el menú de la app (ocultar, salir) y el contextual se abre desde la cola principal, fuera del manejador de winit.
- **Linux** (`linux.rs` y `drawn.rs`): la barra es el primer hijo de la raíz y los menús son una `Layer` con sus filas, sin GTK. Los ids de los elementos son también los de sus nodos. `intercept` se queda con sus clics antes de que lleguen a Python. Los submenús se despliegan en el sitio. La bandeja usa StatusNotifierItem por D-Bus (`ksni`); `close_to_tray` pregunta antes si hay quien la muestre.

En todos:

- **Clics.** Cada elemento tiene un id de `new_id`, así que su clic llega a Python como un `Click` normal.
- **Cambios.** Un estado en `label`, `disabled=` o `checked=` actualiza solo ese elemento (`Shell::Update`). Si la lista entera es una función, se rehace el menú. Windows cambia la marca de un elemento al pulsarlo; se restaura y manda siempre el estado de la app.
- **Menú contextual.** Clic derecho, tecla Menú, Shift+F10 o la acción del lector de pantalla emiten `Context` para el nodo más cercano con `context_menu=`. Enfoca la fila, pero no la pulsa. Python crea el menú en ese momento.
- **Sin congelar la ventana.** El menú se abre desde un mensaje propio de la ventana (`OPEN_POPUP`), fuera del manejador de winit. Mientras hay uno abierto, `about_to_wait` no corre y Windows casi no entrega repintados: un temporizador los fuerza si hay cambios o animaciones.
- **Atajos.** Se traducen en el `msg_hook` de winit. Con un campo enfocado se respetan las teclas de edición (letras, Supr, flechas, Ctrl+A/C/V/X); con un `ly.dialog` abierto no actúan.
- **Letras de acceso.** winit responde a `WM_MENUCHAR` cerrando el menú; se intercepta para que funcionen. Alt+letra ya no escribe en el campo enfocado.
- **Tema.** Siguen el tema de la app, no el del sistema (`SetPreferredAppMode`, una función de Windows sin documentar; si falta, quedan claros).
- **Menú de `ly.input`.** Sin `context_menu=`, el clic derecho emite `EditMenu`, que no llega a Python: `lib.rs` abre el menú, guarda la selección y al elegir la restaura y simula la tecla (Ctrl+Z/Y/X/C/V/A). El clic coloca el cursor salvo que caiga dentro de la selección.
- **Notificaciones** (`notify.rs`). Cada una va en su hilo y su clic vuelve como el de un menú. Windows exige que la app esté registrada: se escribe su nombre en `HKCU\Software\Classes\AppUserModelId\Layrs.<título>`. Python guarda los `on_click` de las últimas 50.
- **Pruebas en ventana real.** `tests/native/` maneja `examples/10_menus.py` con ratón y teclado en Linux (Xvfb con XFCE) y macOS; corren en GitHub con `.github/workflows/native.yml`. En Linux cada fotograma se presenta entero: el servidor X puede perder el contenido de la ventana y pedirlo de nuevo.
- **Icono.** Un nombre de Lucide se dibuja a 32 px con el pintor por CPU y se tiñe con `color=`; también vale un `.png`.

## Spinner (`ly.spinner`)

`ly.spinner(size=20, stroke=2, **estilos)` crea un nodo `Spinner` de `size`×`size` px, con color `primary` por defecto. `layrs-render` pinta un círculo tenue (el color al 20 %) y encima un arco de un 28 % de vuelta que da una vuelta cada 0,8 s. El ángulo sale de la hora del frame, medida desde un instante común, así que todos los spinners giran sincronizados.

Mientras haya un spinner visible, `Ui::animating` devuelve `true` y la ventana sigue pidiendo frames. Se considera visible si tiene tamaño y ni él ni ningún ancestro está oculto, así que un spinner dentro de una vista oculta con `keep_alive` o con `visible=False` no gasta frames.

## Zonas que se reconstruyen (`ly.dynamic`)

`ly.dynamic(fn, **estilos)` crea una caja y ejecuta `fn` dentro de un efecto. Cuando cambia algo que `fn` leyó directamente, se eliminan los nodos que creó la vez anterior (con sus efectos) y se vuelve a ejecutar. Lo que leen los hijos en sus propios valores reactivos (`ly.text(lambda: ...)`) no reconstruye la zona. Sirve para contenido cuya forma cambia con los datos, como el detalle de un elemento elegido.

## Vistas (`ly.switch`)

`with ly.switch(valor, keep_alive=False, view_style=None, **estilos):` con `ly.case(valor, función, keep_alive=None)` dentro es Python puro sobre `box`. `valor` puede ser una señal, una función o un valor fijo.

- Cada caso se construye la primera vez que se muestra, dentro de una caja propia (estilo `VIEW`: columna con `grow=1`, más `view_style`). La función corre con `untracked`, así el switch no depende de lo que la vista lea.
- Un solo efecto, creado al cerrar el bloque `with`, sigue a `valor`. Al cambiar, la vista anterior se oculta (`keep_alive`, con una señal `visible` por caso) o se elimina con `Node.remove()`, que libera sus efectos; la nueva se muestra o se construye.
- Con `keep_alive` la vista oculta conserva todo su estado: texto de inputs, posición del scroll, filas de listas. Un nodo oculto no ocupa layout ni se pinta, así que mantener vistas vivas solo cuesta memoria.
- `keep_alive` de `ly.case` sobrescribe el del switch. Un valor sin caso no muestra nada. `switch.current` dice qué caso se ve.
- `view_style` sirve para animar el cambio: `view_style=ly.fade` aplica `enter` y `exit` a cada vista.
- Al ocultar un nodo, si el foco estaba dentro (en él o en un descendiente), se quita el foco (`restyle` en Rust), para que no quede en un input invisible.

## Navegación (`ly.nav`)

`ly.nav(items, bind=estado, direction="column")` es Python puro sobre `box` y `text`. Cada elemento es `(valor, etiqueta)`, `(valor, icono, etiqueta)`, un dict con `value`, `label` e `icon`, o un valor suelto. El icono puede ser un nombre de Lucide (`"git-commit"`), cualquier otro texto (se muestra como carácter) o una función que construye un nodo.

- Un clic en un elemento hace `bind.set(valor)` y llama a `on_change(valor)`. Sin `bind`, la navegación usa un estado propio que empieza en el primer elemento.
- El elemento elegido se marca con el estado `active` (comando `SetActive`) sobre la caja, el icono y la etiqueta, porque en Layrs los estilos no se heredan. Los estilos por defecto (`ITEM`, `LABEL`, `ICON` en `nav.py`) usan la capa `active=`; `item_style`, `label_style` e `icon_style` se combinan encima.
- Un solo efecto sigue a `bind` y solo cambia los dos elementos afectados (el que se apaga y el que se enciende).
- `labels_from="md"` oculta las etiquetas por debajo de ese punto de corte (`hide_below`), para barras laterales que se reducen a iconos.
- Si `items` es una señal, la navegación se reconstruye cuando cambia.
- El contenedor es un grupo con flechas (`SetArrows`): las flechas recorren los elementos y Tab entra por el activo. `arrows=False` lo desactiva y cada elemento vuelve a ser una parada de Tab.

Orden de las capas de estado, de menor a mayor prioridad: `hover`, `active`, `focus`, `pressed`, `disabled`. Así el elemento activo conserva su color aunque el ratón esté encima.

## Imágenes (`ly.image`)

`ly.image(src, fit="contain", on_error=None, **estilos)` crea un nodo `Kind::Image`. `src` es una ruta, una URL `http(s)`, `bytes` o `None`, también reactivo.

- **Carga.** `set_image` apunta el pedido y `flush` lo reparte, después de los `Command`, entre 1 y 4 hilos (`layrs-py/src/images.rs`), para que la imagen nunca llegue antes que su nodo. Cada pedido lleva un número: si el nodo pide otra imagen mientras tanto, la vieja se descarta. La anterior se sigue viendo hasta que llega la nueva. Las imágenes de archivo se guardan en una caché de 64 MB por ruta, tamaño y fecha; si está en la caché, aparece en el mismo frame.
- **URLs** (`_download.py`). Las baja `urllib` en hasta 4 hilos propios, con 20 s de espera por operación y 64 MB como máximo. La misma URL se pide una sola vez aunque la usen varios nodos, y los datos quedan en una caché de 32 MB en memoria (no en disco, y sin mirar las cabeceras de caché). Una redirección solo puede ir a otra dirección de red, nunca a un archivo.
- **Decodificación** (`layrs-render/src/picture.rs`, crate `image`). Aplica la orientación EXIF, rechaza lo que ocupe más de 512 MB en memoria y reduce lo que pase de 4096 px de lado. Los perfiles de color RGB se convierten a sRGB (`moxcms`); los CMYK y los de gris no. De cada imagen se guardan mitades sucesivas y se pinta la menor que cubra el tamaño en pantalla, para que las miniaturas no salgan dentadas. `vello` y `vello_cpu` comparten los mismos píxeles, ya multiplicados por su alfa.
- **Animaciones.** GIF, WebP y PNG animados guardan todos sus fotogramas y respetan los tiempos y las repeticiones del archivo (menos de 20 ms cuenta como 100, igual que en los navegadores). Si pasan de 96 MB se reduce su resolución. `Ui::next_picture_frame` despierta la ventana justo cuando toca el siguiente fotograma, y solo si la imagen está a la vista; con el procesador se repinta solo su caja.
- **SVG** (`resvg`). Se dibuja una vez al doble de su tamaño, entre 512 y 2048 px de lado largo; ampliado más allá se ve borroso. El texto usa las fuentes del sistema, que se leen la primera vez que un SVG las necesita (puede tardar unos segundos). No se cargan imágenes enlazadas ni incrustadas: así un SVG ajeno no puede leer archivos del disco.
- **Medida.** Sin `w` ni `h` ocupa su tamaño en px, sin pasar del espacio disponible ni de `max_w`/`max_h`, y nunca se agranda. Con uno de los dos, el otro sale de la proporción. Un `w` o `h` numérico pone `shrink=0`. Al pedir un archivo o unos `bytes` se lee su tamaño de los primeros 256 KB y se reserva el hueco (`SetImageSize`) antes de decodificar. Con una URL no se sabe hasta que baja y mide 0: ahí conviene fijar `w` y `h`.
- **Errores.** `on_error(mensaje)`; sin él, se escribe en stderr y la app sigue.
- **Accesibilidad.** Con `alt` es una `Image`; sin él, es decorativa.

## Iconos (`ly.icon`)

`ly.icon(nombre, size=None, stroke=None, **estilos)` crea un nodo `Kind::Icon` cuyo texto es el nombre del icono.

- **Datos.** `tools/gen_icons.py <carpeta de lucide-static>` lee los SVG del paquete npm `lucide-static` y escribe `crates/layrs-icons/data/lucide.txt`: una línea por icono con `nombre`, los trazos y las partes rellenas, cada figura como un path SVG separado por `|` (los `circle`, `rect`, `line`, `polyline` y `ellipse` se convierten a path). Los alias (por ejemplo `alert-circle`) se guardan como `nombre<TAB>=destino`. Para actualizar Lucide basta con volver a correr el script. La licencia (ISC, con la parte MIT de Feather) se copia a `data/LICENSE-lucide` y queda en el binario (`ly.icon.license()`).
- **Medida.** Un icono es cuadrado. Sin `w`/`h` mide `size × 1.25` redondeado, es decir 20 px con el texto por defecto de 16 px, así acompaña al texto de al lado. `ly.icon(size=24)` fija `w` y `h`.
- **Dibujo.** Se escala la caja de 24 × 24 de Lucide al lado menor del contenido y se centra. Se dibuja con trazo redondeado de ancho `stroke` (por defecto 2, en unidades de la caja de 24, así que escala con el icono) y se rellenan las partes con `fill`. El color es `color`, así que las capas `hover`, `active` y `disabled` funcionan igual que en el texto.
- **Validación.** Python revisa el nombre al crear el nodo (y cada vez que cambia, si es reactivo) y propone nombres parecidos: `unknown icon 'git-comit'; did you mean 'git-commit' or ...?`. `ly.icon.names()` da la lista completa.

## Dueños de los nodos

Cada `Node` es dueño de los nodos que se crean dentro de su bloque `with` (también los que se agregan después, en un callback, con `with nodo:`). `remove()` libera los efectos y handlers del nodo y de todos sus descendientes, y se quita de la lista de su dueño. Sin esto, cada fila destruida de una lista dejaría efectos vivos.

## Eventos

`Ui` acumula los eventos (`Click`, `Change`, `Submit`, `Focus`, `Blur`, `Scroll`) y la plataforma los saca con `take_events()` después de cada entrada y de cada lote de comandos. En Python, `next_event` devuelve `(tipo, id, dato)` y `_handle` busca el handler en `handlers[id][tipo]`.

Con `bind=`, el input y la señal se sincronizan en los dos sentidos sin bucles: el último valor que llegó de la UI se guarda en `synced`, y el efecto que manda `set_text` solo actúa si el valor de la señal es distinto. `SetText` sobre un input no emite `Change`.

## Hilos

```
hilo principal (sin GIL)        hilo layrs-events        hilo layrs-dispatch (asyncio)
────────────────────────        ─────────────────        ─────────────────────────────
winit + layout + render ─clic─▶ next_event, agrupa ──▶   callback o tarea del usuario
         ▲                                                     │ efectos → comandos
         └──────────────── flush (lote) ◀──────────────────────┘
```

- `ly.run()` libera el GIL y entra en el bucle de winit en el hilo principal (macOS lo exige).
- El hilo `layrs-dispatch` ejecuta un bucle de asyncio (`asyncio.run`). Todo el código del usuario corre ahí: `main()` antes, y después los callbacks, las tareas y las funciones de `@ly.on_start`. Un solo hilo, así que no hacen falta locks.
- El hilo `layrs-events` espera en `next_event`, agrupa los eventos y los pasa al bucle con `call_soon_threadsafe`.
- Un callback que devuelve algo esperable (`async def`) se lanza como tarea. El bucle usa una fábrica de tareas propia (`_task_factory`) que envuelve cada corrutina: después de cada paso, es decir, en cada `await`, si hay comandos pendientes (`has_pending`) los envía con `flush`. Así `await asyncio.sleep(1); estado.set(x)` se ve en pantalla sin llamar a nada, también en tareas creadas a mano con `asyncio.create_task`. Los errores de una tarea se imprimen con su traza.
- El trabajo que bloquea va a otro hilo con `await asyncio.to_thread(...)`; el resultado vuelve al bucle y se asigna al estado allí.
- **Otros hilos.** `ly.call_soon(fn, *args)` se puede llamar desde cualquier hilo: ejecuta `fn` en el bucle (`call_soon_threadsafe`) y después envía los cambios. Lo que llega antes de que arranque el bucle se guarda en `_early` y se ejecuta al arrancar; después de cerrar la app no hace nada. Mientras la app está abierta, `_ui_thread` guarda el hilo del bucle y `Signal.set` desde cualquier otro hilo lanza un `RuntimeError` que explica cómo usar `ly.call_soon`; sin la app abierta (al construir la interfaz, en tests) no se comprueba.
- Al cerrar la ventana se cancelan las tareas que sigan vivas (hasta 1 s para que terminen) y el bucle se cierra.
- Los cambios que produce un callback se acumulan en `PENDING` y se envían juntos con `flush()` al terminar. El hilo de UI los aplica todos antes del siguiente frame, así que nunca se pinta un estado a medias.
- Durante `ly.run()` se restaura el manejo por defecto de Ctrl+C, porque el hilo principal no ejecuta código Python y no podría atender la señal.

## Estado reactivo

`ly.state` crea un `Signal`. Leerlo dentro de un `Effect` registra la dependencia; al cambiarlo se vuelven a ejecutar sus efectos. Los argumentos que son funciones o señales (`ly.text(lambda: ...)`, `color=lambda: ...`, `visible=state.loading`) se envuelven en un efecto que manda `set_text` o `set_style` solo cuando su valor cambia. Las dependencias se recalculan en cada ejecución, así que una rama que deja de leerse deja de suscribirse.

## Ventana y primer frame

La ventana se crea oculta y se muestra justo antes de presentar el primer frame, para evitar un destello blanco. En Windows una ventana oculta no recibe `RedrawRequested` y su superficie devuelve `Occluded`, por eso el primer frame se pinta directamente tras inicializar y la ventana se hace visible antes de pedir la textura.

El tamaño de la superficie se limita a `max_texture_dimension_2d` del dispositivo.

## CPU o GPU

- **Un solo código de pintado.** `layrs-render` escribe sobre el trait `Canvas` (rellenar, trazar, sombra, capa de opacidad, capa de recorte, cerrar capa, glifos). `vello::Scene` lo implementa para la GPU y `CpuCanvas` (vello_cpu, hasta 4 hilos) para la CPU, así que se ven igual.
- **Elección.** `ly.app(render="auto")` decide al abrir la ventana: si la pantalla tiene hasta 2560×1440 px (`CPU_MAX_PIXELS`), CPU; si es mayor, GPU. Si la GPU no arranca, CPU. No cambia al redimensionar, porque iniciar la GPU a mitad de camino costaría ~1 s y ~100 MB. `render="cpu"`/`"gpu"` fuerzan uno, y la variable `LAYRS_RENDER` también (para pruebas).
- **CPU.** `CpuRenderer` dibuja en el buffer de softbuffer, que Windows conserva entre frames. Una ventana sencilla ocupa ~20 MB en lugar de ~140 MB: con GPU, el driver y wgpu ya ocupan ~64 MB.
- **Repintar solo lo que cambia.** `damage.rs` recorre el árbol como el pintado y guarda, por nodo, su recuadro en pantalla y una huella (transformación, rect, estilo visible, texto, opacidad heredada, estado del input; el instante solo en spinners). La barra de scroll y el cursor tienen entradas propias, para que aparecer o parpadear no marque el contenedor entero. Se repintan el recuadro viejo y el nuevo de cada huella distinta, más los de nodos nuevos o quitados. Los recuadros cercanos se unen; con más de 6, o si suman más del 25 % de la ventana, se repinta todo. Cada recuadro se dibuja en un lienzo pequeño (`paint_region` descarta los nodos que no lo tocan) que se compone en su sitio del buffer, y se presenta con `present_with_damage`. El test `layrs-render/tests/damage.rs` compara píxel a píxel el repintado parcial con el completo tras hover, texto, nodos quitados, foco, cursor, scroll y cambio de tema.
- **Scroll.** Dentro de un scroll (o una lista virtual) las huellas usan coordenadas del contenido (posición + desplazamiento), así que lo que solo se ha movido no cuenta como cambio. Si un scroll se movió un número entero de píxeles físicos, sin transformaciones ni opacidad encima, `CpuRenderer` desplaza los píxeles de su zona visible (`Blit`) y repinta solo la franja que entra, los bordes y esquinas del scroll, lo que cambió dentro y lo que se dibuja encima sin moverse (barras de scroll, otros nodos que se solapan). Si el desplazamiento no es entero (por ejemplo, al llegar al final de la lista), se repinta la zona entera. Los recuadros se unen solo si la unión no desperdicia mucha área; si quedan más de 6, se une la pareja que menos desperdicia.
- **Ritmo.** softbuffer no espera al vsync, así que la plataforma limita los frames de animación a la frecuencia del monitor (`ControlFlow::WaitUntil`). Sin ese límite, un spinner pedía cientos de frames por segundo y gastaba un núcleo entero.
- **Sombras.** La sombra exterior solo se dibuja fuera de la caja, como en CSS. En CPU se usa `fill_blurred_rounded_rect_in` con ese contorno; difuminar también el interior tapado costaba 10 veces más.

## Accesibilidad

- **AccessKit.** `layrs-platform` crea un `accesskit_winit::Adapter` antes de mostrar la ventana. El sistema pide el árbol solo cuando hay un lector de pantalla u otra herramienta de UI Automation activa; sin ellos, `update_if_active` no construye nada.
- **Del árbol de Layrs al de AccessKit** (`access.rs`). Se recorre desde la raíz como el pintado, saltando nodos ocultos o saliendo. Las cajas sin significado no aparecen: sus hijos suben al ancestro más cercano que sí lo tiene. Raíz → `Window` (con el título); `Text` → `Label`; `Button` y cajas clicables → `Button`, con el texto de sus descendientes como nombre (o el nombre del icono si no tienen texto), y esos textos no se repiten como hijos; `Input` → `TextInput`/`PasswordInput` (valor con la máscara; el placeholder como nombre); `Scroll` → `ScrollView` con su posición; `List` → `List`; `Spinner` → `ProgressIndicator` ocupado; la capa modal → `Dialog` modal, nombrada por su primer texto.
- **Listas y selección.** Cada fila de una lista virtual es un `ListItem` con su posición y el total (`position_in_set`, `size_of_set`), aunque solo existan las filas visibles. Si la fila es un hueco no clicable con una caja clicable que lo ocupa entero, esa caja es el elemento. Una caja con un hijo clicable activo (`selected=`, `ly.nav`) es una `List` de elementos seleccionables.
- **`alt` y `live`.** Viven en `Node.access` (`Option<Box<Access>>`, para no agrandar los nodos que no los usan), con `Command::SetAlt` y `Command::SetLive`. `alt` reemplaza el nombre; dentro de un clicable, el `alt` de un hijo (por ejemplo, un icono) entra en el nombre del padre. Un icono con `alt` es una `Image`; sin él, es decorativo. Una caja con `alt` o `live` y sin otro papel es un `Group`. AccessKit emite `LiveRegionChanged` cuando cambia el nombre de un nodo `live`.
- **Cursor en los campos.** Cada `Input` tiene un hijo `TextRun` (id `id | 1<<60`) con el texto mostrado (enmascarado si es contraseña), la longitud, posición y ancho de cada carácter (con `Cursor::geometry` de parley, en píxeles físicos), los comienzos de palabra y la dirección; el `Input` lleva la selección (`text_selection`). El lector puede mover el cursor o seleccionar (`SetTextSelection` → `Ui::select_text`).
- **Cuándo se actualiza.** Tras cada frame en el que cambió algo (`needs_paint`), no en los frames que solo animan.
- **Acciones.** Pulsar (`Ui::activate`, el mismo evento que un clic), enfocar (`focus_from_keyboard`, muestra el anillo y desplaza hasta el nodo), poner valor o reemplazar texto en un input (`set_value`, emite `Change`), mostrar un nodo (`reveal`) y desplazar un scroll una página.
- **Posición en la lista.** `position_in_set` empieza en 0 (AccessKit suma 1 para Windows) y el total (`size_of_set`) va también en la `List` contenedora, porque el adaptador de Windows lo busca ahí. Un grupo seleccionable necesita al menos dos clicables y no puede ser una fila de lista virtual (si no, la fila seleccionada se volvía otra lista).
- **Comprobado con NVDA 2026.3.3** (registro de lo que dice) y con UI Automation (la interfaz que usa Narrador): árbol del contador y de la app git, pulsar un botón, escribir en el buscador y filtrar la lista, cambiar de vista desde la navegación y abrir un diálogo. Crear el adaptador cuesta 3–5 ms.

## Texto

- **`truncate=True`.** El texto se construye en una sola línea. Al colocar el nodo, si no cabe, `truncate_text` busca con `Cursor::from_point` el último carácter que entra dejando sitio para «…», construye esa versión corta (recortando espacios finales) y la guarda en `Node.truncated` junto con el ancho. Se rehace solo si cambia el ancho o el texto; el pintado usa la versión corta. La medida del nodo sigue usando el texto completo.
- **Tabuladores.** En textos normales cada tabulador se pinta como cuatro espacios; en inputs como un espacio (mismos bytes, así no se descuadran cursor ni selección). El valor no cambia.

## Estilos por defecto de los botones

Los botones traen `hover` (`primary/85`) y `pressed` (`primary/70`). Si se les da un `bg` propio y no definen el `bg` de esas capas, `defaults::with_defaults` las deriva de ese `bg` con la misma opacidad relativa (85 % y 70 %), también para valores responsive. Así `bg="subtle"` no se vuelve azul al pasar el ratón.

## Tamaño y posición iniciales de la ventana

El tamaño pedido se limita al 95 % del ancho y al 88 % del alto del monitor principal (winit no da el área útil sin la barra de tareas). La ventana se centra en su monitor al crearla, antes de mostrarse.
