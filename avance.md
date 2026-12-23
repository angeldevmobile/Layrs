# Avance de Layrs

Última actualización: 22-12-2026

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

## Versión 0.2 (en curso)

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

- API: `ly.list(items, row=fn(item) o fn(item, i), row_height=40, overscan=4, on_scroll=fn(info), **estilos)`. `items` puede ser una lista, una señal o una función. Devuelve un nodo con `scroll_to(...)`, `scroll_to_index(i)` y `visible` (índices construidos).
- Solo se construyen las filas visibles más un margen. Con 1 000 000 de filas se crean unas 25.
- Sin huecos al arrastrar la barra: Rust espera la respuesta de Python antes de pintar (máximo 32 ms).
- `ly.scroll(on_scroll=fn(info))` con `info.x`, `info.y`, `info.width`, `info.height`. `ly.untracked(fn)`.
- Arreglo general: `Node.remove()` ahora libera los efectos de todos los nodos que creó dentro (antes quedaban vivos).
- El despachador agrupa los eventos pendientes y descarta los `scroll` repetidos.
- Ejemplo `examples/04_lista.py` (1 000 000 de commits, saltar a una fila, seleccionar), verificado en una ventana real: 0 capturas en blanco de 23 durante un arrastre rápido.
- Tests: 28 en Rust y 20 en Python.

## Fallos corregidos

- En Windows la ventana no aparecía: el primer frame ahora se pinta al iniciar.
- El texto de los botones no salía centrado: la alineación se fija antes de cortar las líneas.
- Una ventana muy alta cerraba el programa: el tamaño de la superficie se limita al máximo de la GPU.
- Los colores de `ly.theme(colors=...)` no se aplicaban en modo oscuro.

## Siguiente: versión 0.2

1. ~~`ly.input`~~ (hecho).
2. ~~`ly.scroll`~~ (hecho).
3. ~~`ly.list` virtualizada~~ (hecho).
4. `ly.nav`: lista de navegación con `bind=` a un estado.

## Pendientes conocidos

- Ctrl+C mata el proceso de golpe en lugar de cerrar la app con normalidad.
- Las transiciones animadas (`transition=`) se aceptan, pero todavía no animan.
- Faltan `ly.on_start` y `async` en callbacks (versión 0.4).
- Faltan `ly.switch` con `keep_alive` y `ly.spinner`.
- `ly.input`: falta deshacer/rehacer (Ctrl+Z), IME (chino, japonés…), texto multilínea (`ly.textarea`) y alineación distinta de la izquierda.
- `ly.scroll`: falta el desplazamiento suave (animado), el evento `on_scroll`, las teclas (RePág, AvPág, flechas) y que la barra se desvanezca en lugar de desaparecer de golpe.
- `ly.list`: solo filas de alto fijo (falta alto variable), al cambiar `items` se reconstruyen todas las filas visibles (falta reutilizar por clave), falta navegar con el teclado. Más allá de ~67 millones de px de contenido las posiciones `f32` pierden precisión.
- `_layrs.pdb` (5,5 MB) quedó en el historial de git por error. Ya está ignorado, pero solo desaparece del todo si se reescribe el historial.
- Los cambios se suben directo a `main`. Hay que decidir si se trabaja con ramas.

## Cómo retomar

```
.venv\Scripts\activate
maturin develop --release
python examples\04_lista.py
```
