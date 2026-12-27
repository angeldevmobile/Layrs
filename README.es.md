<h1 align="center">Layrs</h1>

<p align="center"><b>Interfaces de escritorio nativas para Python, con motor en Rust</b></p>

<p align="center">
<a href="https://pypi.org/project/layrs/"><img alt="PyPI version" src="https://flat.badgen.net/pypi/v/layrs?scale=1.4&amp;icon=pypi&amp;label=version&amp;color=blue"></a>
<a href="https://pypi.org/project/layrs/"><img alt="Python versions" src="https://flat.badgen.net/badge/python/3.10%2B/3776ab?scale=1.4"></a>
<a href="https://github.com/angeldevmobile/Layrs#license"><img alt="License: MIT or Apache 2.0" src="https://flat.badgen.net/badge/license/MIT%20%7C%20Apache%202.0/green?scale=1.4"></a>
<a href="https://github.com/angeldevmobile/Layrs/commits/main"><img alt="Last commit" src="https://flat.badgen.net/github/last-commit/angeldevmobile/Layrs/main?scale=1.4&amp;icon=github"></a>
<a href="https://github.com/angeldevmobile/Layrs/pulls"><img alt="PRs welcome" src="https://flat.badgen.net/badge/PRs/welcome/green?scale=1.4&amp;icon=github"></a>
</p>

<p align="center">
<img alt="Rust" src="https://flat.badgen.net/badge/engine/Rust/b7410e?scale=1.1">
<img alt="Windows" src="https://flat.badgen.net/badge/icon/Windows/0078d4?scale=1.1&amp;icon=windows&amp;label">
<img alt="macOS" src="https://flat.badgen.net/badge/icon/macOS/333333?scale=1.1&amp;icon=apple&amp;label">
<img alt="Linux" src="https://flat.badgen.net/badge/icon/Linux/e07b00?scale=1.1&amp;icon=terminal&amp;label">
<a href="https://github.com/angeldevmobile/Layrs/actions/workflows/tests.yml"><img alt="Tests" src="https://github.com/angeldevmobile/Layrs/actions/workflows/tests.yml/badge.svg?branch=main"></a>
</p>

<p align="center">
Responsive, animadas y rápidas, sin navegador por debajo.
</p>

<p align="center">
<a href="https://github.com/angeldevmobile/Layrs/blob/main/docs/guide.md">📖 Guía</a> ·
<a href="https://github.com/angeldevmobile/Layrs/blob/main/CHANGELOG.md">✨ Novedades</a> ·
<a href="https://github.com/angeldevmobile/Layrs/tree/main/examples">🧩 Ejemplos</a> ·
<a href="https://github.com/angeldevmobile/Layrs/issues">💬 Issues</a>
</p>

<p align="center">
<a href="https://github.com/angeldevmobile/Layrs/blob/main/README.md">English</a> · <b>Español</b>
</p>

<p align="center"><img src="https://raw.githubusercontent.com/angeldevmobile/Layrs/main/docs/images/demo.gif" alt="Un dashboard hecho con Layrs: los gráficos se animan y el tema cambia entre claro y oscuro"></p>

Escribes la interfaz en Python, con pocas líneas y estilos declarados como argumentos. El layout, el dibujo y las animaciones corren en Rust y nunca esperan a Python, así que la ventana se mantiene fluida aunque tu código esté ocupado.

```python
import layrs as ly

count = ly.state(0)

@ly.app(title="Contador", size=(360, 240))
def main():
    with ly.column(fill=True, center=True, gap=16):
        ly.text(lambda: f"Clics: {count()}", size="2xl", weight="bold")
        ly.button("Sumar", on_click=lambda: count.set(count() + 1),
                  bg="primary", color="on-primary", radius="full", px=24, h=40,
                  hover={"bg": "primary/85"})

ly.run()
```

## Instalación

```bash
pip install layrs
```

Hay un wheel por sistema, para Python 3.10 y posteriores. No hace falta Rust.

| Sistema | Wheel |
|---|---|
| Windows | x86-64 |
| macOS | Apple Silicon e Intel |
| Linux (glibc 2.17 o posterior) | x86-64 y ARM64 |

En un Linux sin escritorio instalado hacen falta `fontconfig`, alguna fuente y las librerías de X11 (`libxkbcommon-x11`, `libXcursor`, `libXi`, `libXrandr`, `libX11-xcb`). Alpine (musl) no tiene wheel.

## Hecho con Layrs

Ventanas reales, cada una en un solo archivo de Python. Pulsa una imagen para ver su código.

<table>
<tr>
<td width="50%"><a href="https://github.com/angeldevmobile/Layrs/blob/main/examples/showcase/music.py"><img src="https://raw.githubusercontent.com/angeldevmobile/Layrs/main/docs/images/music.png" alt="Reproductor de música: portadas, reproducción, favoritos y animaciones"></a><br><sub>Reproductor de música: portadas, reproducción, favoritos y animaciones</sub></td>
<td width="50%"><a href="https://github.com/angeldevmobile/Layrs/blob/main/examples/showcase/board.py"><img src="https://raw.githubusercontent.com/angeldevmobile/Layrs/main/docs/images/board.png" alt="Tablero de tareas: tres columnas reactivas y barra de progreso"></a><br><sub>Tablero de tareas: tres columnas reactivas y barra de progreso</sub></td>
</tr>
<tr>
<td width="50%"><a href="https://github.com/angeldevmobile/Layrs/blob/main/examples/showcase/chat.py"><img src="https://raw.githubusercontent.com/angeldevmobile/Layrs/main/docs/images/chat.png" alt="Chat: burbujas, contactos y respuestas asíncronas"></a><br><sub>Chat: burbujas, contactos y respuestas asíncronas</sub></td>
<td width="50%"><a href="https://github.com/angeldevmobile/Layrs/blob/main/examples/showcase/dashboard.py"><img src="https://raw.githubusercontent.com/angeldevmobile/Layrs/main/docs/images/dashboard-dark.png" alt="Dashboard en modo oscuro: 100 000 pedidos ficticios con búsqueda, diálogos y datos en vivo"></a><br><sub>Dashboard en modo oscuro: 100 000 pedidos ficticios con búsqueda, diálogos y datos en vivo</sub></td>
</tr>
</table>

El mismo dashboard se adapta a una ventana estrecha: la barra lateral se reduce a iconos y la cuadrícula pasa a dos columnas.

<p align="center"><img src="https://raw.githubusercontent.com/angeldevmobile/Layrs/main/docs/images/dashboard-narrow.png" alt="El dashboard en una ventana estrecha" width="360"></p>

Hay más en [`examples/`](https://github.com/angeldevmobile/Layrs/tree/main/examples), incluido un [cliente de Git](https://github.com/angeldevmobile/Layrs/blob/main/examples/git/app.py) con historial, diffs, ramas y stash.

### Animaciones de carga incluidas

Seis spinners, barras y anillos, en cualquier tamaño y color. Los mueve el motor, así que no se congelan mientras Python trabaja. Si ninguno te sirve, dibuja el tuyo con `ly.canvas`.

[![Seis spinners, dos anillos de progreso, dos barras y una onda dibujada en un lienzo, todo en movimiento](https://raw.githubusercontent.com/angeldevmobile/Layrs/main/docs/images/loading.gif)](https://github.com/angeldevmobile/Layrs/blob/main/examples/15_loading.py)

```python
ly.spinner("dots", size=32, color="success")     # ring, dots, bars, orbit, pulse, wave
ly.progress(done, h=10, color="warning")
ly.progress_ring(done, size=72, label=lambda v: f"{v:.0f} MB")
```

## Estilos

Todo estilo se declara como argumento.

### Colores

```python
ly.box(bg="primary")       # token del tema (respeta modo oscuro)
ly.box(bg="#1e1e2e")       # hex
ly.box(bg="blue-500")      # paleta incluida (50..950)
ly.box(bg="primary/40")    # cualquier color con opacidad
```

### Bordes y esquinas

```python
ly.box(border="1 subtle")            # ancho + color
ly.box(border="2 dashed danger")     # ancho + estilo + color
ly.box(border_b="1 subtle")          # un solo lado: border_t / _r / _b / _l
ly.box(radius=8)                     # todas las esquinas
ly.box(radius="full")                # píldora o círculo
ly.box(radius=(12, 12, 0, 0))        # por esquina
```

### Espaciado, tamaño, sombra y texto

```python
ly.box(p=16, px=24, m=8, gap=12)
ly.box(w="100%", h=48, max_w=640)    # px, %, "fill", "auto", "2rem"
ly.box(shadow="md")                  # none | sm | md | lg | xl
ly.text("Hola", size="lg", weight="bold", color="muted")
```

### Estados

```python
ly.button("Guardar",
    bg="primary", color="on-primary", radius=8, px=16, h=36,
    hover={"bg": "primary/85"},
    pressed={"bg": "primary/70", "scale": 0.98},
    focus={"border": "2 primary/50"},
    style=ly.style(disabled={"opacity": 0.4}),   # su aspecto con disabled=True
    transition=120)                  # ms, anima el cambio entre estados
```

### Responsive por propiedad

```python
ly.box(p={"base": 8, "md": 16, "lg": 24},
       direction={"base": "column", "md": "row"})

ly.grid(cols={"base": 1, "md": 2, "lg": 4})
ly.text("Autor", hide_below="lg")
```

Breakpoints por defecto: `sm` 640 · `md` 768 · `lg` 1024 · `xl` 1280 (configurables en el tema).

### Estilos reutilizables

```python
card   = ly.style(bg="surface", border="1 subtle", radius=12, p=16, shadow="sm")
danger = card | ly.style(border="1 danger", bg="danger/10")   # se combinan con |

with ly.column(style=card): ...
with ly.column(style=danger, p=24): ...   # los argumentos directos tienen prioridad
```

### Tema global

```python
ly.theme(
    colors={"primary": "#7c3aed", "surface": "#ffffff", "subtle": "#e5e7eb",
            "muted": "#6b7280", "danger": "#dc2626"},
    dark={"surface": "#18181b", "subtle": "#27272a", "muted": "#a1a1aa"},
    radius=8,
    font="Inter",
    mode="system",                   # light | dark | system
)
```

## Accesibilidad

Los lectores de pantalla leen la interfaz sin escribir nada extra: el texto de un botón es su nombre, el placeholder nombra un campo y las filas de una lista dicen su posición. Para lo que no tiene texto, o para avisar de un cambio, hay dos props que acepta cualquier widget:

```python
ly.button("", on_click=cerrar, alt="Cerrar")           # un botón con solo un icono
ly.icon("check", alt="Guardado")                       # sin alt, un icono es decorativo
ly.text(lambda: str(len(resultados())),                # se anuncia cada vez que cambia
        alt=lambda: f"{len(resultados())} resultados", live=True)
```

`alt` (texto o signal) reemplaza el nombre que el lector diría. `live=True` (o `"assertive"` para interrumpir) anuncia el elemento cuando su texto cambia.

## Diálogos de archivo

Para abrir y guardar se usan los diálogos del sistema (el explorador de Windows, el panel de macOS, el portal de Linux), modales sobre la ventana de la app. Son funciones `async`: la interfaz sigue viva mientras el diálogo está abierto.

```python
async def abrir():
    ruta = await ly.open_file(title="Abrir imagen", filters={"Imágenes": ["png", "jpg"]})
    if ruta:                                   # None si se cancela
        archivo.set(ruta)

ly.button("Abrir…", on_click=abrir)
```

`ly.open_file`, `ly.open_folder` y `ly.save_file(name="informe.pdf")` devuelven una ruta o `None`; `ly.open_files` devuelve una lista. Todas aceptan `title=` y `folder=` (carpeta inicial), y las de archivos, `filters=`. Si prefieres un selector con el estilo de tu app, `examples/09_selector.py` construye uno con `ly.dialog` y `ly.list`, junto al del sistema para comparar.

**Menús, bandeja y notificaciones del sistema**:

```python
ly.menu_bar([
    ly.menu("&Archivo", [
        ly.menu_item("&Abrir…", abrir, key="Ctrl+O"),
        "-",
        ly.menu_item("&Salir", ly.quit, key="Ctrl+Q"),
    ]),
])
ly.row(context_menu=[ly.menu_item("Borrar", borrar)])
ly.tray("bell", tooltip="Mi app", close_to_tray=True, menu=[ly.menu_item("Salir", ly.quit)])
ly.notify("Copia terminada", "Se guardaron 12 archivos", on_click=abrir_copia)
```

La etiqueta, `disabled=` y `checked=` aceptan estados y funciones. `&` marca la letra de acceso con Alt (`&&` escribe un `&`). `context_menu=` va en cualquier widget y también acepta una función que devuelva la lista. Con `close_to_tray=True`, cerrar la ventana la oculta y un clic en el icono la recupera. Sin `on_click=`, pulsar una notificación muestra la ventana. Ejemplo completo: `examples/10_menus.py`.

`ly.textarea(bind=nota, rows=3, max_rows=8, on_submit=enviar)` es un campo de varias líneas: crece hasta `max_rows` y después se desplaza; `Ctrl+Enter` llama a `on_submit`.

`ly.image("foto.jpg", w=48, h=48, fit="cover", radius="full", alt="Ada")` muestra PNG, JPEG, WebP, GIF y SVG, también animados, desde una ruta, una URL o `bytes`. Se cargan en segundo plano, reservan su hueco mientras tanto y las miniaturas se ven nítidas. `on_error=` avisa si alguna no se puede mostrar.

`Ctrl+Z` y `Ctrl+Y` (o `Ctrl+Shift+Z`) deshacen y rehacen en todos los campos de texto, salvo en contraseñas.

`ly.input` ya trae su menú de deshacer, rehacer, cortar, copiar, pegar y seleccionar todo con clic derecho; `context_menu=` lo sustituye y `context_menu=[]` lo quita.

En macOS, `Ctrl` en `key=` equivale a `Cmd`, y el icono de la barra abre su menú con cualquier clic. En Linux la barra y los menús contextuales los dibuja Layrs dentro de la ventana; la bandeja necesita un escritorio que la admita (en GNOME, la extensión AppIndicator) y, si no lo hay, cerrar la ventana cierra la app.

## Rendimiento

Medido en un portátil con Intel Core i7-1165G7, Windows 11 y Python 3.13. Método y cifras completas en [métricas](https://github.com/angeldevmobile/Layrs/blob/main/docs/metricas.md).

| | |
|---|---|
| Memoria de una ventana sencilla | 19 MB |
| Frame completo a 1920×1080, con la CPU | 6,8 ms |
| Hover de un botón a 1920×1080 | 1,4 ms |
| Primer frame de una lista de 1 000 000 de filas | 11 ms |

## Estado

Layrs está en fase **alfa**: funciona en los tres sistemas, pero la API todavía puede cambiar. Lo que falta:

- En Linux está probado con X11, y en Wayland con GNOME, KDE Plasma y Sway.

## Desarrollo

```bash
git clone https://github.com/angeldevmobile/Layrs.git && cd Layrs
python -m venv .venv
source .venv/bin/activate          # Windows: .venv\Scripts\activate
pip install maturin pytest
maturin develop --release
python examples/01_hello_world.py
```

Tests:

```bash
cargo test --workspace --exclude layrs-py
pytest tests/python
```

Cómo está organizado el código por dentro: [`docs/arquitectura.md`](https://github.com/angeldevmobile/Layrs/blob/main/docs/arquitectura.md).

## Licencia

Layrs se distribuye bajo doble licencia, a tu elección:

- MIT ([LICENSE-MIT](https://github.com/angeldevmobile/Layrs/blob/main/LICENSE-MIT))
- Apache 2.0 ([LICENSE-APACHE](https://github.com/angeldevmobile/Layrs/blob/main/LICENSE-APACHE))

Los iconos incluidos son de [Lucide](https://lucide.dev) (licencia ISC; algunos derivan de Feather, licencia MIT). El aviso completo está en [crates/layrs-icons/data/LICENSE-lucide](https://github.com/angeldevmobile/Layrs/blob/main/crates/layrs-icons/data/LICENSE-lucide).

Salvo que indiques lo contrario, cualquier contribución que envíes para incluirla en Layrs, según se define en la licencia Apache 2.0, se publicará bajo esta misma doble licencia, sin términos ni condiciones adicionales.
