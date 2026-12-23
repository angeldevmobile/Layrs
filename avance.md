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

## Fallos corregidos

- En Windows la ventana no aparecía: el primer frame ahora se pinta al iniciar.
- El texto de los botones no salía centrado: la alineación se fija antes de cortar las líneas.
- Una ventana muy alta cerraba el programa: el tamaño de la superficie se limita al máximo de la GPU.
- Los colores de `ly.theme(colors=...)` no se aplicaban en modo oscuro.

## Siguiente: versión 0.2

1. ~~`ly.input`~~ (hecho).
2. `ly.scroll`: rueda del ratón, recorte y barra de scroll.
3. `ly.list` virtualizada: solo pinta las filas visibles.
4. `ly.nav`: lista de navegación con `bind=` a un estado.

## Pendientes conocidos

- Ctrl+C mata el proceso de golpe en lugar de cerrar la app con normalidad.
- Las transiciones animadas (`transition=`) se aceptan, pero todavía no animan.
- Faltan `ly.on_start` y `async` en callbacks (versión 0.4).
- Faltan `ly.switch` con `keep_alive` y `ly.spinner`.
- `ly.input`: falta deshacer/rehacer (Ctrl+Z), IME (chino, japonés…), texto multilínea (`ly.textarea`) y alineación distinta de la izquierda.
- `_layrs.pdb` (5,5 MB) quedó en el historial de git por error. Ya está ignorado, pero solo desaparece del todo si se reescribe el historial.
- Los cambios se suben directo a `main`. Hay que decidir si se trabaja con ramas.

## Cómo retomar

```
.venv\Scripts\activate
maturin develop --release
python examples\02_formulario.py
```
