# Avance de Layrs

Última actualización: 26-12-2026 (textos largos)

## Hecho: versión 0.1 (MVP)

- Workspace de Rust con 6 crates en `crates/`:
  - `layrs-style`: colores, paleta, tema, responsive, estados.
  - `layrs-text`: texto con parley.
  - `layrs-core`: árbol, layout con taffy, clics y hover.
  - `layrs-render`: dibujo con vello.
  - `layrs-platform`: ventana con winit y wgpu.
  - `layrs-py`: bindings con PyO3.
- Paquete de Python en `python/layrs/`: `box`, `row`, `column`, `grid`, `text`, `button`, `ly.state` (señales y efectos), `ly.style` (se combinan con `|`), `ly.theme`, `@ly.app` y `ly.run`.
- Estados `hover`, `pressed` y `disabled`, con estilos por defecto para el botón.
- Responsive por propiedad (`{"base": ..., "md": ...}`), `hide_below` y `hide_above`.
- Modo oscuro automático según el sistema.
- Ejemplos funcionando y verificados con capturas: `examples/00_estilos.py` y `examples/01_hola_mundo.py`.
- Tests: 17 en Rust (`cargo test --workspace --exclude layrs-py`) y 12 en Python (`pytest tests/python`).
- Documentación interna en `docs/arquitectura.md`.

## Hecho: versión 0.2

### Hecho: `ly.input`

- API: `ly.input(value="", bind=state, placeholder=..., password=False, on_change=fn(texto), on_submit=fn, on_focus=fn, on_blur=fn, disabled=..., **estilos)`. `Node.focus()` y `Node.blur()`.
- Foco con clic, Tab y Shift+Tab, Escape. Estilo `focus=` (por defecto, borde `primary`).
- Edición: flechas, Ctrl+flechas (por palabra), Inicio/Fin, Retroceso/Supr (Ctrl para palabras enteras), Shift para seleccionar, Ctrl+A/C/X/V, Enter (`on_submit`).
- Ratón: clic coloca el cursor, arrastrar selecciona, doble clic selecciona la palabra, triple clic todo, Shift+clic extiende.
- Placeholder, modo contraseña (sin copiar), scroll horizontal, cursor parpadeante, cursor de texto al pasar el ratón.
- Ejemplo `examples/02_formulario.py`, verificado en una ventana real (escritura con tildes, Tab, contraseña, Enter, selección, scroll, doble clic y portapapeles).
- Tests: 22 en Rust y 14 en Python.

### Hecho: `ly.scroll`

- API: `with ly.scroll(axis="y" | "x" | "both", **estilos) as area:` y `area.scroll_to(x=..., y=...)` con números, `"start"` o `"end"`.
- Rueda del ratón y touchpad, Shift+rueda para el eje horizontal, scroll anidado (la rueda pasa al contenedor de fuera al llegar al tope).
- Barra superpuesta: aparece con el ratón encima, se arrastra y un clic en el carril avanza una página.
- `scroll_to(y="end")` mantiene el contenido pegado al final mientras el usuario no se mueva (útil para chats y registros).
- Enfocar un input dentro de un scroll lo hace visible.
- No se pintan los nodos fuera del área visible.
- Ejemplo `examples/03_scroll.py` (chat con tira horizontal de etiquetas), verificado en una ventana real.
- Tests: 27 en Rust y 15 en Python.

### Hecho: `ly.list` virtualizada

- API: `ly.list(items, row=fn(item) o fn(item, i), key=fn(item), gap=0, estimate=None, overscan=200, on_scroll=fn(info), **estilos)`. `items` puede ser una lista, una señal o una función. Devuelve un nodo con `scroll_to(y=...)`, `scroll_to_index(i)` y `visible`.
- Filas de cualquier alto, que pueden cambiar; `gap` entre filas.
- Al cambiar `items`, las filas se reutilizan por clave y lo que se está viendo no salta (por ejemplo, al agregar elementos arriba).
- Sin pérdida de precisión: la posición es un ancla (fila + px) y las cuentas grandes van en `f64`. Probado con 50 millones de filas.
- La virtualización vive en Rust (medición, posiciones, rango visible); Python solo construye las filas que Rust pide.
- Sin huecos al arrastrar la barra: Rust espera la respuesta de Python antes de pintar.
- `ly.scroll(on_scroll=fn(info))`, `ly.untracked(fn)` y `Node.remove()` libera los efectos de todo lo que creó dentro.
- Ejemplo `examples/04_lista.py` (1 000 000 de commits de alto variable, saltar a una fila, agregar arriba), verificado en una ventana real.

### Hecho: valores configurables

- Estilos por widget: `placeholder_color`, `selection_color`, `caret_color`, `scrollbar` (`hover`, `always`, `never`), `scrollbar_color`, `scrollbar_size`.
- Tema: `scrollbar={...}`, `scroll_step`, `input_width`, `caret_blink`, `double_click`, `placeholder_color`, `selection_color`. El parpadeo y el doble clic se leen de Windows si no se configuran.
- `ly.input(password="*")`, `ly.app(reply_wait=32)`.

### Hecho: `ly.nav`

- API: `ly.nav(items, bind=estado, direction="column" | "row", item_style=, label_style=, icon_style=, labels_from="md", on_change=fn(valor), **estilos)`.
- Elementos como `(valor, etiqueta)`, `(valor, icono, etiqueta)` o dicts; `items` puede ser una señal.
- El elemento activo usa la capa de estilo `active=` (nuevo comando `SetActive`). Ahora `active` gana sobre `hover`.
- Sirve como barra lateral y como pestañas (ver `examples/05_nav.py`, verificado en una ventana real: clic en la barra, clic en pestañas, etiquetas ocultas por debajo de `md`).

### Hecho: `ly.icon`

- API: `ly.icon("git-commit", size=24, stroke=2, color=..., **estilos)`. El nombre puede ser reactivo. `ly.icon.names()` y `ly.icon.license()`.
- Juego incluido: Lucide 1.95 (2529 nombres contando alias, licencia ISC + MIT de Feather), en el crate nuevo `layrs-icons`. Se regenera con `python tools/gen_icons.py <carpeta de lucide-static>`.
- Iconos vectoriales dibujados con vello: nítidos a cualquier tamaño, color por estilo (con `hover`, `active`...), trazo configurable.
- Nombres mal escritos dan un error con sugerencias.
- `ly.nav` acepta nombres de Lucide como icono; `examples/05_nav.py` ya los usa (verificado en una ventana real).
- Tests: 2 en `layrs-icons` (todos los iconos se leen y caben en la caja), 1 en `layrs-core` y 2 en Python.

## Hecho: versión 0.3

### Hecho: transiciones animadas

- `transition=` en ms (`120`, `"120ms"`, `"0.2s"`, `"theme"`) y `easing=` (`linear`, `ease`, `ease-in`, `ease-out`, `ease-in-out`). En el tema: `ly.theme(transition=120, easing="ease")`.
- Se animan `bg`, `color`, bordes, `radius`, `opacity`, `scale`, `shadow` y el trazo de los iconos, en cualquier cambio de estilo (estados, valores reactivos, tema claro/oscuro). Una transición interrumpida sigue desde donde estaba.
- Botones, inputs y `ly.nav` animan por defecto con la duración del tema.
- La ventana repinta solo mientras hay transiciones; después vuelve a dormir.
- Verificado en una ventana real (botón que cambia de color, radio, escala y sombra; fila con borde y fondo; ida y vuelta al quitar el ratón).
- Tests: 1 en `layrs-core/tests`, 2 unitarios en `anim.rs`, 1 del parser y 1 en Python.

### Hecho: aparecer y desaparecer

- Capas de estilo `enter=` y `exit=`: cómo se ve un nodo al aparecer y al irse. Atajos en Python: `ly.fade`, `ly.pop`, `ly.slide("down", distance=16)`.
- Animan al crear un nodo, al mostrarlo u ocultarlo (`visible=`, `hidden`, `hide_below`) y al eliminarlo (`Node.remove()`). Lo que sale se sigue pintando en su sitio mientras el resto se acomoda; no recibe clics ni foco.
- Nuevos estilos `translate_x` y `translate_y` (desplazan el dibujo, no el layout), también animables.
- Ejemplo `examples/06_animaciones.py` (panel que se desliza, notificaciones que aparecen y se cierran), verificado en una ventana real.
- Tests: 3 en `layrs-core/tests` (ocultar, crear, eliminar) y 1 en Python.

### Hecho: animación del tamaño

- Con `transition=`, los cambios de `w`, `h`, `padding`, `margin`, `gap` o de punto de corte animan el tamaño real del nodo (también si es `auto` o un porcentaje). Lo de alrededor se mueve con él.
- `enter`/`exit` aceptan `w` y `h`: `ly.collapse` y `ly.collapse_x` abren y cierran el hueco poco a poco (`ly.pop | ly.collapse`). Al cerrarse, el padding, el borde y el `gap` del padre también llegan a 0, sin salto final.
- Ejemplo `examples/06_animaciones.py` actualizado (panel y notificaciones que abren y cierran su hueco, barra que cambia de ancho), verificado en una ventana real con transiciones lentas.
- Tests: 3 en `layrs-core/tests` (ancho y padding, entrar y salir, padding y gap al cerrar) y 1 en Python.

### Hecho: aviso de colores desconocidos

- Un color del tema mal escrito en un estilo (`bg="brnad"`, también en capas como `hover=` y en valores responsive) da un `ValueError` al crear el nodo, con sugerencia, la lista de colores del tema y cómo agregar uno con `ly.theme(colors=...)`. Antes se pintaba de magenta sin aviso.
- `ly.theme` revisa también sus propios colores (`selection_color`, `placeholder_color`, `scrollbar.color`).
- Tests: 1 en `layrs-style` y 1 en Python.

### Hecho: foco con teclado en todo lo clicable

- Tab y Shift+Tab recorren inputs, botones, nodos con `on_click` y elementos de `ly.nav`; se saltan los deshabilitados y los ocultos. Enter o Espacio activan (con estado `pressed` mientras la tecla está abajo), Escape quita el foco. `Node.focus()` funciona también con botones.
- Anillo de foco solo con teclado (capa nueva `focus_visible=`, como `:focus-visible` en CSS). Estilos nuevos `ring` y `ring_offset`, que no mueven el layout. Anillo por defecto en el tema: `focus_ring`, `focus_ring_offset`.
- Verificado en una ventana real: formulario completo con el teclado hasta «Enviar» y Espacio; navegación lateral con Tab y Enter.
- Tests: 2 en `layrs-core/tests` y 1 en Python.

### Hecho: flechas en `ly.nav`

- Flechas arriba/abajo (o izquierda/derecha con `direction="row"`) mueven el foco entre elementos, con vuelta al final; Inicio y Fin van al primero y al último. Enter o Espacio seleccionan.
- Tab entra en la navegación una sola vez, por el elemento activo, y la siguiente Tab sale (como `roving tabindex` en ARIA). `ly.nav(arrows=False)` vuelve a una parada de Tab por elemento.
- En Rust es genérico: comando nuevo `SetArrows` marca un contenedor como grupo; la dirección se lee del estilo resuelto (también responsive). Servirá para `ly.list`.
- Verificado en una ventana real con `examples/05_nav.py` (barra lateral y pestañas, con el teclado).
- Tests: 1 en `layrs-core/tests` y 1 en Python.

### Hecho: flechas en `ly.list`

- Con el foco en una fila: arriba/abajo van a la anterior o siguiente, RePág/AvPág (teclas nuevas) saltan una vista, Inicio/Fin van a la primera y la última. Se saltan las filas sin nada enfocable. Sin vuelta al final.
- Si la fila destino todavía no existe (por ejemplo, Fin en un millón de filas), Rust hace scroll, espera a que Python la construya y la enfoca. Queda a la vista aunque el alto real no coincida con el estimado.
- Tab entra en la lista una sola vez, por la última fila enfocada o la primera visible.
- `on_focus` y `on_blur` en cualquier nodo. En `examples/04_lista.py` la selección sigue al foco.
- Verificado en una ventana real con `examples/04_lista.py` (flechas, AvPág, Fin hasta la fila 999.999, RePág, Inicio).
- Tests: 2 en `layrs-core/tests` y 1 en Python.
- La fila con foco no se destruye al salir de la vista con la rueda (el rango lleva su índice como `keep`); la siguiente flecha sigue desde ella. Test: 1 en `layrs-core/tests` y 1 caso en Python.

### Hecho: `focusable=False`

- Cualquier nodo acepta `focusable=` (valor o señal). Con `False` sigue recibiendo clics, pero Tab, las flechas, `Node.focus()` y el clic no le dan el foco. Un clic sobre él no le quita el foco a un input (botones de barra de herramientas).
- `Node.focus()` sobre un nodo que no puede tener foco ya no desenfoca el actual.
- Verificado en una ventana real: escribir, clic en un botón `focusable=False` que añade texto y seguir escribiendo; Tab lo salta.
- Tests: 1 en `layrs-core/tests` y 1 en Python.
- `ly.button` es clicable siempre, aunque no tenga `on_click` (cursor de mano, `pressed`, foco con Tab), como `<button>` en HTML. Para uno inactivo: `disabled=True`. Verificado en ventana real. Test: 1 en Python.

## Hecho: versión 0.4

### Hecho: asyncio

- Los callbacks pueden ser `async def`; `@ly.on_start` registra funciones (normales o `async`) que se ejecutan al abrir la ventana.
- Todo el código de Python corre en un bucle de asyncio en el hilo `layrs-dispatch`; un hilo `layrs-events` le pasa los eventos de Rust.
- Los cambios de estado se envían solos después de cada `await` (fábrica de tareas propia), también en tareas creadas con `asyncio.create_task`. Los errores de las tareas se imprimen.
- Trabajo que bloquea: `await asyncio.to_thread(...)`.
- Al cerrar la ventana se cancelan las tareas vivas y el proceso termina limpio.
- `ly.call_soon(fn, *args)`: desde cualquier hilo, ejecuta `fn` en el bucle y envía los cambios. Antes de arrancar se guarda; después de cerrar no hace nada. Cambiar el estado desde otro hilo con la app abierta da un error claro que lo explica.
- Ejemplo `examples/07_async.py` (carga inicial, reloj, cálculo en otro hilo sin congelar la ventana, contador que avanza desde un hilo propio con `ly.call_soon`), verificado en una ventana real.
- Tests: 4 en Python.

### Hecho: `ly.switch` y `keep_alive`

- API: `with ly.switch(valor, keep_alive=False, view_style=None, **estilos):` y dentro `ly.case(valor, función, keep_alive=None)`. `valor` puede ser una señal, una función o fijo. `switch.current`.
- Las vistas se construyen la primera vez que se muestran. Con `keep_alive` se ocultan y conservan su estado (texto, scroll, filas); sin él se destruyen y liberan sus efectos. `keep_alive` por caso sobrescribe el del switch.
- Al ocultar un contenedor, el foco que estuviera dentro se quita (antes se quedaba en un input invisible).
- Ejemplo `examples/08_vistas.py` (lista de 100 000 filas y notas con `keep_alive`, vista temporal sin él), verificado en una ventana real: el scroll y el texto se conservan, la temporal se crea de nuevo.
- Tests: 1 en `layrs-core/tests` y 2 en Python.

### Hecho: `ly.spinner`

- API: `ly.spinner(size=20, stroke=2, color="primary", **estilos)`; acepta `visible=` y el resto de estilos.
- Nodo nuevo `Spinner` en Rust: arco que gira (una vuelta cada 0,8 s) sobre un círculo tenue. La ventana repinta solo mientras haya un spinner visible; si él o un ancestro está oculto, no pide frames.
- `examples/07_async.py` muestra spinners durante la carga inicial y el cálculo. Verificado en una ventana real (dos capturas seguidas con el arco en otra posición; desaparece al terminar).
- Tests: 1 en `layrs-core/tests` y 1 en Python.

## En curso: versión 0.5 (dogfooding)

### Hecho: primera versión de la app tipo git

- `examples/git/`: `repo.py` (acceso a git con `asyncio.create_subprocess_exec`, sin interfaz) y `app.py` (la interfaz). Se abre con `python examples/git/app.py [ruta del repositorio]`; sin ruta usa la carpeta actual.
- Historial: lista virtual de commits con búsqueda (mensaje, autor, hash), etiquetas de ramas, detalle del commit (mensaje, autor, hash, archivos con líneas añadidas y quitadas) y diff coloreado del archivo elegido. Navegable con flechas (la selección sigue al foco).
- Cambios: archivos sin preparar y preparados en una sola lista virtual con cabeceras, diff del archivo elegido, botones para preparar y quitar (`focusable=False`), mensaje y botón para confirmar.
- Ramas: locales y remotas, la actual marcada, a qué rama remota sigue, botón para cambiar de rama.
- Se refresca sola cada 2,5 s (estado, rama actual, ramas; el historial se recarga si cambia `HEAD`). Errores de git en un aviso arriba que se puede cerrar.
- Usa `ly.switch` con `keep_alive`, `ly.list`, `ly.nav`, `ly.spinner`, callbacks `async` y `@ly.on_start`.
- Verificado en una ventana real con el repositorio de Layrs (solo lectura) y con un repositorio temporal para lo que escribe: preparar, confirmar (el commit quedó en `git log`), cambiar de rama, cambio hecho fuera de la app detectado por el refresco, error de git al cambiar de rama con cambios.

### Hecho: las 6 carencias que destapó la app

1. `truncate=True` termina en «…» en lugar de cortar a mitad de letra.
2. Los tabuladores se pintan como espacios (cuatro en textos, uno en inputs para no descuadrar el cursor).
3. Un botón con `bg` propio deriva de él su `hover` y `pressed` (antes se volvía azul).
4. `ly.dynamic(fn)`: zona que se reconstruye cuando cambia lo que `fn` leyó. El detalle del commit de la app ya lo usa.
5. La ventana se centra en el monitor y su tamaño inicial se limita a la pantalla. (El problema en la app era la posición: Windows la ponía en cascada y quedaba bajo la barra de tareas.)
6. `selected=` en cualquier nodo activa el estado `active` (gana a `hover`), con `primary/15` por defecto. Las filas de la app lo usan.
- Verificado en la app tipo git en una ventana real: «…» en mensajes largos, fila seleccionada que se mantiene con el ratón encima, detalle con `ly.dynamic`, ventana centrada (213 px a cada lado, borde inferior sobre la barra de tareas), botón «Cambiar» gris con el ratón encima y el mensaje de error de git sin cuadros.
- Tests: 4 en `layrs-core/tests`, 1 en `layrs-platform` y 2 en Python.

## Fallos corregidos

- En Windows la ventana no aparecía: el primer frame ahora se pinta al iniciar.
- El texto de los botones no salía centrado: la alineación se fija antes de cortar las líneas.
- Una ventana muy alta cerraba el programa: el tamaño de la superficie se limita al máximo de la GPU.
- Los colores de `ly.theme(colors=...)` no se aplicaban en modo oscuro.
- Los bordes se dibujaban media línea por fuera de la caja; ahora van por dentro, donde los cuenta el layout.
- El anillo de foco se cortaba en el borde de una lista o un scroll; ahora se mete hacia dentro para caber en el área visible.

## Repaso del README para cerrar la 0.3 (24-12-2026)

Se ejecutó cada fragmento de las secciones «Estilos» y del estado del README contra la librería: colores (token, hex, paleta, opacidad), bordes (`dashed`, un lado), radios (`full`, por esquina), espaciado y tamaños (`%`, `fill`, `auto`, `rem`, `max_w`), sombras, texto, estados (`hover`, `pressed`, `focus`, `disabled`, `transition`), responsive, `hide_below`, `ly.style` con `|`, `ly.theme` (colores, `dark`, `radius`, `font`, `mode`, breakpoints), `ly.state(...)` con atributos, asignación y lectura. Todo funciona; se revisó en el código que `dashed`, `font`, `rem` y `mode` no se ignoran. La 0.3 quedó marcada como hecha en el README.

Diferencias del README que no son de la 0.3 (quedan para más adelante):

- El ejemplo completo usa `ly.switch`, `ly.case`, `ly.spinner` y `@ly.on_start` con `async`: son de la 0.4.
- «Estructura del proyecto» describe la meta, no lo que hay: no existen `reactive.rs`, `frame.rs`, `states.rs` ni el crate `layrs-widgets`, y las señales viven en Python, no en Rust. Tampoco hay `docs/` de guía ni de referencia, ni `.github/workflows`.
- «Más ejemplos» promete un formulario con validación, un dashboard responsive y la app git completa (esta última es la 0.5).
- Listas desde buffers Arrow/numpy y benchmarks públicos: sin empezar. (Accesibilidad: hecha, ver «Camino nativa».)

## Scroll horizontal en listas virtuales (24-12-2026)

- `ly.list(..., axis="both")`: la lista se desplaza también en horizontal hasta la fila más ancha. Las filas se miden con su ancho propio (mínimo el de la vista) y todas toman el de la más ancha, así los fondos de color llegan hasta el final.
- Las flechas arriba/abajo no mueven el desplazamiento lateral.
- La app git usa `axis="both"` en el diff: las líneas largas ya no se cortan. Verificado en ventana real con la rueda horizontal.
- Tests: 1 en `layrs-core/tests` y 1 en Python.

## Stash en la app git (24-12-2026)

- Vista nueva «Stash»: lista de stashes (mensaje, `stash@{n}`, rama, hora). Al elegir uno se ven sus archivos y el diff de cada uno, incluidos los archivos sin seguimiento.
- Botones «Aplicar y borrar» (`pop`), «Aplicar» y «Borrar…»; borrar pide confirmación en la misma cabecera.
- En «Cambios», «Guardar en stash» guarda todo (también lo no seguido) con el texto del mensaje del commit, si hay.
- `git stash show` no acepta una ruta: se pide el parche completo una vez y se parte por archivo. Las acciones buscan la referencia actual por hash, porque `stash@{n}` cambia al borrar otros.
- Sin mensaje, git guarda «WIP on rama: hash asunto»; se muestra «Sin mensaje · sobre «asunto»» en vez de confundir el asunto del commit con un mensaje.
- Cada acción limpia el aviso de error anterior.
- Verificado en ventana real sobre un repositorio de prueba: guardar con y sin mensaje, aplicar, `pop` con conflicto (sale el error de git y el stash se queda), `pop` normal y borrar.

## `ly.dialog` y stash más seguro (24-12-2026)

- `ly.dialog(open, on_close=None, backdrop=..., **estilos)`: diálogo modal sobre una capa nueva (`Kind::Layer`) que cuelga siempre de la raíz y cubre la ventana. Tab se queda dentro, Esc o un clic en el fondo emiten `dismiss` (por defecto pone `open` en `False`), lo de abajo no recibe hover ni clics, y al cerrar el foco vuelve adonde estaba. Si se destruye la vista que lo creó, el diálogo se va con ella. Detalles en `docs/arquitectura.md`.
- App git: borrar un stash pide confirmación en un `ly.dialog` (el foco empieza en «Cancelar»).
- Aplicar un stash conserva lo preparado (`--index`). Si el índice actual choca, se aplica sin `--index` y un aviso lo explica.
- Verificado en ventana real: Tab dentro del diálogo, Esc devuelve el foco a «Borrar…», clic en el fondo cierra, «Borrar» borra, lo preparado vuelve preparado. La alternativa sin `--index` se probó con `repo.py` en un repositorio armado para que choque.
- Tests: 1 en `layrs-core/tests` y 1 en Python.

## Pull/push en la app git (24-12-2026)

- Barra de sincronización arriba: rama, a qué remota sigue (o «sin publicar» / «sin remoto»), ↑ commits por enviar y ↓ por traer, y botones «Obtener» (`fetch`), «Traer» (`pull --ff-only`) y «Enviar» / «Publicar rama» (`push -u`). El botón que toca hacer se resalta.
- `fetch` automático al abrir y cada 3 min, sin ventanas de credenciales (`GCM_INTERACTIVE=never`, `BatchMode` para ssh); si falla, no molesta.
- Las operaciones de red se cancelan a los 120 s y matan el proceso de git.
- Errores de red traducidos a mensajes claros (remoto con commits nuevos, ramas separadas, sin conexión, credenciales, cambios locales que se pisarían, conflictos).
- Ramas separadas: «Traer» pregunta en un diálogo si unir (merge). Si `pull --ff-only` falla por eso, se pregunta igual. Tras un `push` rechazado se hace `fetch` para que las flechas muestren lo que falta.
- Unión con conflictos: aviso «Hay una unión en curso» con «Abandonar la unión» (pide confirmación), sección «Con conflictos» con botón «Resuelto» (avisa si el archivo aún tiene marcas de conflicto), mensaje del commit rellenado con el de git y botón «Confirmar la unión». Durante la unión se desactivan stash, traer, enviar y cambiar de rama.
- Diálogo de confirmación genérico en la app (`ask`); el de borrar stash lo usa.
- Arreglado en la app: el historial solo se releía al cambiar el nombre de la rama, no al moverse; ahora se relee cuando se mueve cualquier referencia (HEAD, ramas, remotas, etiquetas).
- Arreglado en el framework: tras cerrar un diálogo con Esc, un clic sin mover el ratón se perdía porque la lista de nodos bajo el ratón seguía apuntando a la capa oculta. Ahora se recalcula después de cada `layout`. Test: 1 en `layrs-core/tests`.
- Verificado en ventana real con un remoto de prueba (repositorio vacío + un segundo clon como «otra persona»): traer en avance rápido, envío rechazado, ramas separadas, unión con conflicto, abandonar la unión, aviso de marcas, resolver, confirmar la unión, enviar y publicar una rama nueva. El límite de tiempo se probó aparte.

## Crear y borrar ramas en la app git (24-12-2026)

- Vista «Ramas» con «Nueva rama» (desde la rama actual) y, por fila, «Rama desde aquí». Un diálogo pide el nombre con validación mientras se escribe (caracteres no permitidos, nombre repetido) y ofrece «Solo crear» o «Crear y cambiar» (Enter). git valida el nombre otra vez con `check-ref-format --branch`.
- Ramas remotas sin rama local: «Crear local» rellena el nombre y crea la rama siguiendo a la remota (`--track`).
- «Borrar…» en ramas locales (no la actual) con confirmación. Si tiene commits que no están en otra rama, un segundo diálogo lo explica y ofrece «Borrar igual» (`-D`).
- Verificado en ventana real: validación, crear y cambiar con Enter, crear desde una remota, borrar con y sin commits propios.

## Rendimiento y métricas

- Medir destapó tres problemas: cada nodo ocupaba 17 KB (las capas de estado de `Decl` iban siempre reservadas), insertar hijos en un mismo padre era cuadrático (se reescribía la lista entera en taffy) y el render recorría todos los nodos aunque estuvieran fuera de la vista.
- Arreglado: capas de estado y nodos en `Box` (4 KB por nodo), `insert_child_at_index`, y `bounds` por subárbol para saltarse ramas enteras al pintar. Crear 10 000 hijos de un padre pasó de 1,5 s a 33 ms; la escena de 10 000 nodos de 9,3 a 0,12 ms; el primer frame de la lista de 1M de ~42-200 a ~12 ms.
- `crates/layrs-render/examples/bench.rs` y `benchmarks/python_bench.py` miden el motor y el lado Python. Las cifras están en el README, sección «Métricas».
- Probado DX12 por defecto: menos memoria (325 MB frente a 550) pero el arranque sube a ~6 s. Se queda Vulkan.
- Memoria: de ~550 a ~140 MB por ventana. vello reservaba buffers fijos (~160 MB) y wgpu pedía memoria en bloques grandes (`MemoryHints::Performance`). Ahora `vendor/vello` y `vendor/vello_encoding` (aplicados con `[patch.crates-io]`) empiezan con `BufferLimits::SMALL`, leen el contador de la GPU tras cada frame y, si algo no cupo, agrandan y repiten el frame antes de mostrarlo. Ojo: ptcl lleva además 64 u32 fijos por tile de la ventana, que no pasan por el contador. `util.rs` pide `MemoryHints::MemoryUsage`. Ejemplos `mem` y `grow` en `layrs-platform`.
- Si se actualiza vello hay que volver a aplicar estos cambios (buscar `BufferLimits` en `vendor/`).
- Layout: cada nodo de texto guarda sus medidas (`TextSizes` en `tree.rs`: tamaño natural, hasta 4 anchos partidos y el último corte aplicado). Si el texto cabe en una línea, la medida es la natural sin partir nada, y `place` solo vuelve a partir líneas si cambia el corte (los textos alineados a la izquierda que caben no se tocan). Se borra en `rebuild_text`. Al cruzar un breakpoint solo se hace restyle de los nodos con `Decl::responsive()`. 10 000 nodos: primer layout de 75 a ~42 ms, al cambiar el ancho de 35 a 13 ms.
- Pendiente: el layout de 10 000 nodos sigue sin cumplir la meta de < 5 ms; lo que queda es taffy (~0,75 µs por nodo). Haría falta layout incremental.
- Pendiente: comprobar en ventana real los textos centrados y los que se parten en líneas tras la caché de medidas (la sesión estaba bloqueada al terminar).

## Camino «nativa» (decidido: dibujar los propios controles y comportarse como app nativa)

Orden: dibujo por CPU, AccessKit, diálogos del sistema, IME, menús y bandeja, GPU compartida entre ventanas.

### Dibujo por CPU (por defecto hasta 1440p)

- `layrs-render` pinta sobre el trait `Canvas` (7 operaciones), implementado para `vello::Scene` (GPU) y `CpuCanvas` (vello_cpu 0.5, hasta 4 hilos). La plataforma elige `Backend::Gpu` o `Backend::Cpu` (softbuffer) al abrir la ventana.
- Las sombras exteriores se recortan fuera de la caja, como en CSS (antes una tarjeta semitransparente dejaba ver su sombra debajo). En CPU usa `fill_blurred_rounded_rect_in` con ese recorte: sin él, el difuminado del área tapada costaba 10 veces más.
- Medido: contador 19 MB y 0,71 s (GPU: 138 MB y 0,93 s); app git 41 MB y 0,75 s (GPU: 152 MB); lista de 1M 267 MB (GPU: 378). Frame en CPU con 3 hilos: 2,7 ms a 1180×720, 6,4 ms a 1920×1080, 8,4 ms a 2560×1440 (`cargo run --release -p layrs-render --example cpu`); app git maximizada 9-12 ms por frame.
- Se ve igual que en GPU (comparado en `00_estilos` y la app git).
- `ly.app(render="auto"|"cpu"|"gpu")`. `auto` (por defecto) mira la pantalla al abrir la ventana: hasta 2560×1440 (`CPU_MAX_PIXELS`) usa CPU, por encima GPU; si la GPU falla, CPU. No cambia al redimensionar (iniciar la GPU a mitad de camino costaría ~1 s y 100 MB). `LAYRS_RENDER` sigue forzando uno para pruebas.
- Repintado parcial (`layrs-render/src/damage.rs`): huella por nodo, recuadros viejo y nuevo de lo que cambia, unión de recuadros cercanos, todo si pasa del 25 % o hay más de 6. Barra de scroll y cursor con entradas propias. Presentación con `present_with_damage`. Test `tests/damage.rs`: el parcial coincide píxel a píxel con el completo.
- Los frames de animación en CPU van a la frecuencia del monitor (softbuffer no espera al vsync).
- Medido: hover 0,8 / 1,4 / 2 / 5,2 ms en 1180×720 / 1080p / 1440p / 4K (frame completo 2,9 / 6,8 / 10,5 / 23 ms). Spinner en 1875×1125: 4,4 % de un núcleo (antes 139 %; GPU 17 %).
- Scroll por CPU: huellas en coordenadas del contenido; se desplazan los píxeles de la zona visible y se pinta solo la franja nueva, bordes, lo cambiado y lo que queda encima. Paso de rueda: 1,2 / 1,9 / 5 / 8,4 ms en 1180×720 / 1080p / 1440p / 4K (un 6–11 % de la ventana). Test `tests/damage.rs` con scroll abajo, arriba, fraccionario y con hover.
- El límite del modo automático sigue en 1440p: en 4K el scroll ya cabe en 60 Hz, pero el frame completo (abrir, redimensionar, cambiar de tema) cuesta 23 ms.

### Accesibilidad (AccessKit)

- `accesskit_winit` 0.34 en `layrs-platform`; el bucle de eventos pasa a `Wake::{Inbox, Access}`. Árbol en `layrs-platform/src/access.rs`; acciones nuevas en `layrs-core/src/access.rs` (`activate`, `can_focus`, `focus_from_keyboard`, `set_value`, `reveal`, `scroll_node`).
- Roles: ventana, etiquetas, botones (nombre = textos de dentro o nombre del icono), campos (placeholder como nombre, contraseña enmascarada), scroll, lista con «elemento N de M» en listas virtuales, grupos con elemento activo como lista seleccionable (`ly.nav`, `selected=`), spinner ocupado, diálogo modal con su título.
- Solo se construye si hay un lector activo y tras frames con cambios. Crear el adaptador: 3–5 ms; memoria igual (contador 18 MB, app git 36 MB).
- Probado con UI Automation (PowerShell) en el contador y la app git: pulsar, escribir y filtrar, navegar entre vistas, diálogo. 3 tests en `layrs-platform`.
- `alt=` (nombre a mano, acepta signals) y `live=True`/`"assertive"` en cualquier widget; la app git los usa en el contador de commits («44 commits», se anuncia al filtrar) y en «N por enviar/traer».
- Cursor y selección dentro de los campos: `TextRun` con posiciones por carácter; probado con el TextPattern de UI Automation (texto, cursor en la posición 10, seleccionar «la » desde el lector, rectángulo del texto).
- Probado con NVDA 2026.3.3 portable (hash y firma de NV Access verificados; sintetizador en silencio y registro de lo que dice) en la app git: «lista, Historial, 1 de 4», «Obtener, botón», «Buscar mensaje, autor o hash…, edición, en blanco», eco de cada letra, «12 commits» y «4 commits» al filtrar, la letra o palabra bajo el cursor con flechas y Ctrl+←, y los commits con «3 de 4». Destapó tres fallos ya corregidos: la fila seleccionada se volvía otra lista (se oía «lista, lista»), el total va en la lista contenedora (Windows lo toma de ahí) y la posición de AccessKit empieza en 0.

### Diálogos del sistema

- `ly.open_file`, `ly.open_files`, `ly.open_folder` y `ly.save_file` (async; `title=`, `filters=`, `folder=`, `name=`) sobre `rfd` 0.18, con la ventana de la app como padre. En Python van por `asyncio.to_thread` y sin GIL. Test en `tests/python/test_api.py`.
- Probado en ventana real: el diálogo «Abrir repositorio» sale en español, con el tema oscuro y modal (la app queda deshabilitada); al cancelar, la app vuelve a responder y el estado no cambia.
- `examples/09_selector.py`: selector de carpetas hecho con Layrs (lugares, recientes, migas de pan, buscador, lista y estado git de la carpeta) junto al botón del diálogo del sistema, para comparar.

### IME (chino, japonés, coreano)

- `ly.input` muestra el texto en composición dentro del campo, subrayado (más grueso el tramo elegido), y la ventana de candidatos sigue al cursor. `on_change` y `bind` solo cambian al confirmar. Clic fuera o cambio de foco confirma; cancelar devuelve la selección anterior. Desactivado en contraseñas. Detalles en `docs/arquitectura.md`.
- Tests: 3 en `layrs-core`, 1 en `layrs-platform` y la composición añadida a `layrs-render/tests/damage.rs`.
- Probado en ventana real con un IME simulado (mensajes `WM_IME_*` y funciones de `imm32` sustituidas dentro del proceso): componer, convertir, confirmar, cancelar, clic en otro campo a media composición, Tab ignorado y contraseña.
- **Pendiente:** probarlo con un IME de verdad. El equipo solo tiene teclados en español y Windows no activa el coreano ni el japonés sin añadir su idioma.

### Menús, bandeja y notificaciones (Windows, Linux y macOS)

- `ly.menu_bar`, `ly.menu`, `ly.menu_item`, `context_menu=`, `ly.tray` (con `close_to_tray=True`), `ly.notify(título, texto, on_click=)`, `ly.show_window`, `ly.hide_window` y `ly.quit`. `ly.input` trae cortar, copiar, pegar y seleccionar todo con clic derecho. Detalles en `docs/arquitectura.md`. Ejemplo: `examples/10_menus.py`.
- **Windows**, probado en ventana real: el icono de la bandeja visto y pulsado, su menú, el menú de edición y el clic en la notificación. Atajos, submenús y temas ya estaban probados.
- **Linux**, probado en XFCE con X11 (Docker y Ubuntu en GitHub): todo lo anterior, y cerrar sin bandeja sale de la app. La barra y los menús los dibuja Layrs.
- **macOS**, probado en un Mac de GitHub: barra, atajos con Cmd, menú de edición, contextual, bandeja, cerrar y salir. El sistema acepta la notificación y su clic (simulado) llega a la app.
- Arreglado de paso: un clic sin mover el ratón después de cerrar un menú no hacía nada, y en Linux la ventana no se redibujaba al volver a la pantalla.
- **Pendiente:** ver a ojo una notificación en un Mac (los de GitHub no muestran ninguna, ni las del sistema); en macOS la barra de título no sigue el tema de la app.
- Las pruebas con ventana real están en `tests/native/` y corren en GitHub (`.github/workflows/native.yml`) al subir una rama `native-*` o a mano.

### Publicación en PyPI

- Un wheel por sistema (`abi3`, Python 3.10 o posterior): Windows x86-64, macOS Apple Silicon e Intel, Linux x86-64 y ARM64 (glibc 2.17). En Linux `fontconfig` se carga al ejecutar, sin empaquetarlo.
- `.github/workflows/release.yml` compila los wheels y el código fuente (con `vendor/`), los instala en limpio y abre una ventana (`tests/native/smoke.py`) en 12 entornos: Windows 2022 y 2025, macOS ARM e Intel, Ubuntu 22.04 y 24.04 (x86 y ARM), Debian 12 (con y sin fuentes), Fedora y Arch; Python 3.10, 3.12 y 3.14 en los de GitHub. Todo pasa.
- Corre al subir una rama `release-*`, a mano o con una etiqueta `v*`. **Una etiqueta `v*` publica en PyPI**; a mano, con la casilla `testpypi`, sube a TestPyPI. Se autentica con Trusted Publishing (entornos `pypi` y `testpypi`), sin tokens.
- `README.md` está en inglés (es la página de PyPI) y `README.es.md` en español. Las cifras completas están en `docs/metricas.md`. Las imágenes de `docs/images/` son capturas reales de las cuatro apps de `examples/showcase/`.
- **Layrs 0.1.0 (alfa) publicada en PyPI el 25-12-2026** (https://pypi.org/project/layrs/), con ensayo previo en TestPyPI. Instalada desde PyPI en un entorno limpio de Windows: los tests pasan y la ventana abre.
- `examples/showcase/dashboard.py` es funcional: 100 000 pedidos ficticios en SQLite en memoria, búsqueda, filtros, pedidos nuevos, devoluciones, stock, modo Live y tiempos medidos en Settings. Con 100 000 pedidos, el resumen del mes tarda 7 ms y listar todos 62 ms; con 500 000, 26 y 324 ms (consulta y actualización en Python, sin el dibujo). Falta probarlo escribiendo con el teclado.
- Para la siguiente versión: subir el número en `pyproject.toml`, `Cargo.toml` y `python/layrs/__init__.py`, y crear la etiqueta `vX.Y.Z`. Una versión subida no se puede reutilizar ni editar.

## 0.1.1 (publicada en PyPI el 26-12-2026)

- Incluye también lo que iba a ser la 0.2.0: `ly.textarea`, deshacer/rehacer y `ly.image`.
- Todos los mensajes de error, de Python y de Rust, en inglés. En la app git y en `avance.md`/`docs` sigue el español.
- Ejemplos numerados en inglés, también los nombres de archivo (`01_hello_world.py`, `02_form.py`, `09_folder_picker.py`…).
- Tipos en toda la API pública. Las propiedades de estilo están en `python/layrs/_types.py` y se pasan con `**props: Unpack[...]`: el editor autocompleta `bg=`, `hover={...}`, etc. y marca los nombres o valores mal escritos. `ly.state(0)` es un `Signal[int]`; `ly.state(campo=...)` da señales de tipo `Any`.
- `tests/typing/api.py` comprueba los tipos con mypy (estricto) y pyright, con casos que deben fallar. Un test de Python compara las propiedades de `_types.py` con las de `decl.rs`: al añadir una en Rust hay que añadirla también ahí.
- `.github/workflows/tests.yml`: tests de Rust y de Python y una ventana real en Windows, macOS y Linux, más los tipos, en cada subida a `main` (salvo si solo cambian `avance.md` o `docs/`) y en los pull requests.
- Fallo corregido (dibujo por CPU, visto en Linux): si la línea base de un texto caía justo en medio píxel, tras un scroll podía saltar 1 px al repintarse. Lo destapó el workflow nuevo.
- Los tests de animación y del cursor ya no dependen de lo rápida que sea la máquina.
- Publicada con la etiqueta `v0.1.1` (commit `0229ce4`). Instalada desde PyPI en un entorno limpio de Windows: los 56 tests de Python pasan y la ventana abre. El índice de PyPI puede tardar unos minutos en mostrar una versión nueva.

## Seguridad (25-12-2026)

- Revisión antes de la 0.1.1: nada malicioso en el código ni en los paquetes de la 0.1.0 publicados (huellas, procedencia, Defender, sin conexiones a internet, sin secretos en el historial).
- Acciones de GitHub fijadas a un commit exacto; Dependabot propone las actualizaciones cada semana.
- `.github/workflows/audit.yml` pasa `cargo audit` cada lunes y al cambiar `Cargo.lock`. Avisos conocidos sin vulnerabilidad: `ttf-parser`, `zvariant`, `zvariant_derive` y `zbus_names`, sin mantenimiento.
- El entorno `pypi` solo admite etiquetas `v*` y pide aprobación en GitHub antes de publicar. `main` no se puede borrar ni reescribir.

## Textos largos en `ly.textarea` (26-12-2026)

- El texto se guarda por párrafos (`layrs-text/src/field.rs`): una tecla solo rehace los que cambian. Editar + layout + escena: de 23 a 0,13 ms con 100 KB y de 260 a 1,9 ms con 1 MB (`bench.rs`). En ventana real, de la tecla al `on_change`: ~1,5 ms con 100 KB y ~5 ms con 1 MB.
- Un test compara cursor, selección, clics y medidas con un único layout de parley sobre 300 textos al azar.
- Corregido de paso: Ctrl+Retroceso al final del texto, tras una palabra de una sola letra, borraba también la anterior.
- Un párrafo gigante sin saltos de línea también es rápido: se parte en trozos al editarlo. En ventana real, con texto variado: ~3 ms por tecla con 100 KB y ~6 ms con 1 MB (antes, más de 22 y 260 ms). La primera tecla paga el corte: ~20-40 ms y ~170 ms.
- Pendiente: abrir 1 MB tarda ~0,6 s; un texto que repite siempre la misma frase puede tardar ~45 ms por tecla con 100 KB.

## Revisión de seguridad de las imágenes (26-12-2026)

- Con las listas de la skill `rust-review` de Trail of Bits (revisadas, sin instalarla) y la skill `property-based-testing`, instalada en `~/.claude/skills`.
- Corregido: un SVG de 1 KB con `<use>` encadenados congelaba la interfaz ~2 s, porque para saber su tamaño se procesaba entero en el hilo de Python. Ahora se lee solo la etiqueta `<svg>`. Mayor pausa medida con ese archivo: 20 ms.
- Corregido: leer el tamaño se hacía con el candado de las imágenes tomado; un fallo del decodificador habría dejado sin cargar todas las siguientes.
- Corregido: una animación con millones de fotogramas diminutos se saltaba el límite de memoria.
- `crates/layrs-render/examples/hostile.rs` ataca el cargador con archivos dañados (`cargo run --release -p layrs-render --example hostile -- fuzz 1`): más de 500 000 archivos, ningún cierre.
- Pendiente: dibujar un SVG hostil puede ocupar varios segundos uno de los hilos de carga (la interfaz no se detiene, pero otras imágenes pueden esperar).

## Guía de la API y notas de versión (26-12-2026)

- `docs/guide.md`: guía en inglés de toda la API pública, enlazada desde `README.md`. `CHANGELOG.md`: notas de cada versión.
- `tests/python/test_guide.py` ejecuta cada ejemplo de la guía y comprueba que aparezcan todos los nombres públicos, estilos y opciones del tema: al añadir uno hay que documentarlo.
- Corregido en los README: `disabled={...}` en `ly.button` dejaba el botón desactivado siempre. El aspecto se cambia con `style=ly.style(disabled={...})`. Desde la 0.1.2, un dict en `disabled=` da un `TypeError` que lo explica.

## Linux con Wayland (26-12-2026)

- Probado con ventana real en Docker (Ubuntu 24.04): GNOME 46 y Sway 1.9 sin X11, este al 100, 125 y 200 %. Escribir (también `ñ` y AltGr), menús, atajos, copiar y pegar, bandeja (GNOME), mover y ocultar.
- Corregido: el portapapeles solo sabía de X11; ahora usa `smithay-clipboard` con la conexión de la ventana.
- Corregido: `ly.hide_window()` y `close_to_tray=True` no hacían nada, porque Wayland no permite ocultar una ventana. Ahora se destruye y se crea otra al mostrarla, con el mismo tamaño; la posición la decide el escritorio.
- Corregido: con escala fraccionaria la ventana salía recortada (`winit` redondea la escala del monitor), y en GNOME la barra de título le quitaba 35 px al contenido (había que dejar que `winit` la dibujara antes del primer pintado).
- Pruebas: `tests/native/wayland.sh` (Sway) y `tests/native/gnome.sh`, también en `native.yml`. Usan un teclado y un ratón virtuales (`wayland_input.py`, con `pywayland`) y las interfaces D-Bus de GNOME.
- KDE Plasma (Fedora, KWin sin pantalla) probado al 100 y al 125 % con `tests/native/kde.sh`: todo pasa sin tocar nada. El contenedor necesita `--cap-add SYS_NICE`, y las capturas (`SHOTS=1`) cierran KWin si no hay gráfica.
- La GPU real en Wayland solo se mirará si alguien avisa de un problema (no hay equipo para probarla).
- Pendiente: una notificación propia de GNOME, un IME real y que la barra de título siga el tema de la app (sale clara con `mode="dark"` si el sistema está en claro). Con CPU se repinta la ventana entera en cada cambio, porque Wayland alterna dos buffers: falta medirlo.

## 0.1.2 (publicada en PyPI el 26-12-2026)

- Los cuatro arreglos de Wayland, el error de `disabled={...}` y el README corregido. Etiqueta `v0.1.2` (commit `320fa6e`).
- Instalada desde PyPI en un entorno limpio de Windows: 98 tests de Python pasan y la ventana abre. En Sway al 125 %, `tests/native/wayland.sh` pasa entero.

## Dónde nos quedamos (26-12-2026)

La 0.1.2 está publicada y `main` está al día con `textarea`. La 0.1.1 incluyó, sin una 0.2.0 aparte: `ly.textarea` (ejemplo `examples/11_textarea.py`), deshacer/rehacer y `ly.image`. Falta probar `ly.textarea` con un IME y un lector de pantalla reales.

También incluye: `ly.text` parte las palabras de 20 caracteres o más que no caben. Y deshacer/rehacer (Ctrl+Z, Ctrl+Y, Ctrl+Shift+Z y clic derecho) en `ly.input` y `ly.textarea`. Y `ly.image` (PNG, JPEG, WebP, GIF y SVG, animaciones, perfiles de color y URLs; ejemplo `examples/12_image.py`).

Estado de los tests: 60 en `layrs-core/tests/ui.rs`, 14 en `layrs-style`, 2 en `layrs-icons`, 2 unitarios en `layrs-core`, 19 en `layrs-platform` (18 en Linux, 12 en macOS), 5 en `layrs-text`, 9 unitarios y 3 de integración en `layrs-render` y 98 en Python. Todos pasan.

## Siguiente

**0.2.0: publicada en PyPI el 26-12-2026 (etiqueta `v0.2.0`), instalada desde ahí y probada en Windows.** Contiene:

- Widgets de uso diario: `controls.py`, `select.py`, `dates.py`, `tables.py`, `popover.py`, `shortcuts.py` (ejemplo `13_widgets.py`).
- Lienzo (`canvas.py`, `layrs-render/src/drawing.rs`) y gráficos (`charts.py`, colores `chart-1` a `chart-8` del tema, comprobados para daltonismo).
- Texto con formato y seleccionable: `rich.py` y `layrs-core/src/rich.rs`. La selección es de un solo texto y los enlaces solo van con el ratón.
- Arrastrar y soltar: `layrs-core/src/drag.rs`. Los archivos del sistema se probaron en una ventana real de Windows (`tests/native/windows_files.py`). En X11 y macOS no se han probado con archivos reales; en Wayland `winit` 0.30 no los ofrece.
- Varias ventanas: `windows.py`; en `layrs-platform/src/lib.rs` cada ventana es un `Win` con su `Ui`, y `App::enter` cambia la actual. Probado en Windows, macOS, X11 y Sway (`tests/native/two_windows.py`, también en GitHub).
- Recarga en vivo: `python -m layrs app.py` (`live.py`). Reconoce cada `ly.state` por archivo, función y texto de su línea.
- Ejemplo de todo esto: `examples/14_dashboard.py`.
- Animaciones de carga: `ly.spinner(kind)` (seis) y `ly.progress_ring`, pintadas en `layrs-render/src/lib.rs`; ejemplo `15_loading.py`. El GIF del README se genera con `python docs/images/loading.py`.

`_layrs.Headless` mueve la interfaz sin ventana (ratón, teclado y capturas); `tests/python/screen.py` lo envuelve para los tests.

**Más adelante:** probar el IME con un teclado real (añadir coreano o japonés en Windows). Después, seguir el camino «nativa»: GPU compartida entre ventanas, y opcionalmente `ly.alert`/`ly.confirm` nativos. Pendientes pequeños: el hash que se sale en la app git con la ventana estrecha, una prueba de sesión larga para detectar fugas de memoria y el anclaje de la lista al vaciar el filtro. Falta probar el diálogo eligiendo una carpeta de verdad (solo se probó cancelando).

La app tipo git cubre historial, cambios, ramas, stash y pull/push. Cada cosa que falte en el framework se anota y se arregla como estas 6.

Nota para probar en ventana real: la pantalla está al 125 %; el script de capturas tiene que llamar a `SetProcessDPIAware` o las capturas salen cortadas.

## Pendientes conocidos

- Ctrl+C mata el proceso de golpe en lugar de cerrar la app con normalidad.
- `ly.icon`: solo Lucide; falta permitir SVG propios. Algunos símbolos Unicode no tienen glifo en la fuente del sistema y se ven como un cuadro (falta revisar el respaldo de fuentes).
- Animación del tamaño: el tamaño final se mide una vez al empezar; si el contenido cambia mientras tanto, el ajuste llega al final. No se anima el cambio de tamaño que viene de los hijos (por ejemplo, un texto más largo), igual que en CSS.
- Si el ratón se mueve y hace clic en el mismo instante (lo hacen los scripts de prueba, no las personas), el clic puede llegar antes que el movimiento y aplicarse en la posición anterior.
- `ly.image`: caché de descargas en disco, volver a dibujar los SVG muy ampliados y perfiles CMYK. Los paquetes se compilan con el perfil `dist` (LTO); en local sigue bastando `--release`.
- `ly.input`: falta alineación distinta de la izquierda (`ly.textarea` sí la admite).
- `ly.scroll`: falta el desplazamiento suave (animado), las teclas (RePág, AvPág y flechas ya existen como `Key`, falta usarlas en `ly.scroll`) y que la barra se desvanezca en lugar de desaparecer de golpe.
- `ly.list`: Una fila que se mueve más de 1000 posiciones al cambiar `items` se reconstruye en vez de reutilizarse.
- En macOS y Linux el parpadeo del cursor y el tiempo de doble clic todavía no se leen del sistema (se usan 530 y 500 ms).
- `_layrs.pdb` (5,5 MB) quedó en el historial de git por error. Ya está ignorado, pero solo desaparece del todo si se reescribe el historial.
- Los cambios se suben directo a `main`. Hay que decidir si se trabaja con ramas.

**Para la 0.2.1 (en `main`, sin publicar):** `icon=` en `ly.app` y, en Windows, la ventana usa el icono del `.exe`; la guía explica cómo empaquetar con PyInstaller. Probado en Windows, también a mano con el panel de ejemplo. Falta ver el icono en Linux con X11, empaquetar en macOS y abrir el `.exe` en un Windows sin Python.

## Hoja de ruta (acordada el 26-12-2026)

No añadir más widgets por ahora: lo que falta es uso real.

1. Publicar en Hacker News y dev.to, y corregir lo que reporten.
2. Hacer una app propia con Layrs y usarla a diario unas semanas.
3. Sacar la 0.2.1 con el icono de la ventana y esos arreglos.

**Mejoras pendientes:**
- Probar los campos de texto con un IME real (chino, japonés, coreano) y `ly.textarea` con un lector de pantalla.
- `ly.scroll`: desplazamiento suave y con el teclado.
- Enlaces de `ly.rich_text` con el teclado.
- Soltar archivos en Wayland: winit 0.30 no lo permite.

**Solo si la gente lo pide:** vídeo y audio, páginas web dentro de una app, editor de código con colores, actualización automática de las apps y una web de documentación con capturas. De estas, la primera sería la web de documentación.

**Antes de la 1.0:** dejar fija la API, después de escuchar a los primeros usuarios.

## Cómo retomar

```
.venv\Scripts\activate
maturin develop --release
python examples\git\app.py
cargo test --workspace --exclude layrs-py
python -m pytest tests\python
```
