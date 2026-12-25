# Layrs · interfaces nativas para Python, responsive y rápidas

> Librería open source de interfaces gráficas para Python, con motor en Rust.
>
> «Nativa» quiere decir código compilado que dibuja directamente, sin navegador ni WebView por debajo. Layrs dibuja sus propios controles (como Flutter), no usa los del sistema operativo.

Escribes la interfaz en Python, con pocas líneas y estilos declarados como argumentos. El layout, el render y las animaciones corren en Rust y nunca esperan a Python, así que la interfaz se mantiene fluida aunque tu código esté ocupado.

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

---

## Por qué

| Problema en las opciones actuales | Cómo lo resuelve Layrs |
|---|---|
| QSS y QML se rompen en pantallas chicas, grandes o con escalado de 125–150 % | Flex y grid reales, unidades relativas, breakpoints y DPI fraccional correctos desde el diseño |
| Cambiar de vista tarda porque se recrea todo | `keep_alive`: cada vista se crea una vez; reactividad fina que solo actualiza los nodos afectados |
| Listas grandes lentas | Listas virtualizadas por defecto: solo se pinta lo visible |
| Trabajo pesado congela la interfaz | `async`/`await` en los callbacks; el render corre en su propio hilo y no toma el GIL |
| Mucho código para algo simple | API declarativa: la estructura de `with` *es* el árbol de la interfaz |
| Opciones rápidas de escribir dependen de un navegador | Render nativo (CPU o GPU), sin navegador por debajo; una ventana sencilla ocupa unos 20 MB |

## Principios

1. **Python fuera del camino crítico.** Python declara y reacciona; Rust calcula layout, pinta y anima cada frame.
2. **Pocas líneas para lo común, escapes para lo avanzado.** Buenos defaults y la posibilidad de bajar de nivel (widgets propios, canvas) sin abandonar la librería.
3. **Estilos en el código.** Sin hojas de estilo aparte para lo básico; temas para lo global.
4. **Un solo modo de hacer cada cosa.** Piezas que se combinan, no cinco APIs para lo mismo.
5. **Rendimiento medible.** Benchmarks públicos en cada versión.

---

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
    disabled={"opacity": 0.4},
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

---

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

`ly.input` ya trae su menú de cortar, copiar, pegar y seleccionar todo con clic derecho; `context_menu=` lo sustituye y `context_menu=[]` lo quita.

En macOS, `Ctrl` en `key=` equivale a `Cmd`, y el icono de la barra abre su menú con cualquier clic. En Linux la barra y los menús contextuales los dibuja Layrs dentro de la ventana; la bandeja necesita un escritorio que la admita (en GNOME, la extensión AppIndicator) y, si no lo hay, cerrar la ventana cierra la app.

## Ejemplo completo: app tipo git

Sidebar que colapsa a iconos en pantallas chicas, vistas que se crean una sola vez, lista virtualizada y carga asíncrona.

```python
import layrs as ly
import git

state = ly.state(view="commits", commits=[], loading=True)

nav_item = ly.style(px=12, h=34, radius=6, color="muted",
                    hover={"bg": "subtle"},
                    active={"bg": "primary/15", "color": "primary"})

@ly.app(title="Mi Git", size=(1100, 700))
def main():
    with ly.row(fill=True):
        with ly.column(w={"base": 56, "md": 220}, bg="surface",
                       border_r="1 subtle", p=8, gap=2):
            ly.nav([("commits", "git-commit", "Commits"),
                    ("branches", "git-branch", "Ramas"),
                    ("status", "file-diff", "Cambios")],
                   bind=state.view, item_style=nav_item, labels_from="md")

        with ly.switch(state.view, keep_alive=True, grow=True):
            ly.case("commits", commits_view)
            ly.case("branches", branches_view)
            ly.case("status", status_view)

def commits_view():
    ly.spinner(visible=state.loading, m=24)
    ly.list(state.commits, row=commit_row, grow=True)

def commit_row(c):
    with ly.row(gap=12, px=16, h=44, align="center", border_b="1 subtle",
                hover={"bg": "subtle/50"}):
        ly.text(c.hash[:7], mono=True, color="primary", size="sm")
        ly.text(c.msg, grow=True, truncate=True)
        ly.text(c.date.ago(), color="muted", size="sm")

@ly.on_start
async def load():
    state.commits = await git.log()
    state.loading = False

ly.run()
```

Más ejemplos en [`examples/`](https://github.com/angeldevmobile/Layrs/tree/main/examples): estilos, formulario con validación, dashboard responsive y la app git completa.

---

## Arquitectura

```
┌──────────────────────── Python ────────────────────────┐
│  API declarativa · estado reactivo · callbacks · async │
└───────────────┬────────────────────────────▲───────────┘
        cambios agrupados              eventos
        (sin GIL en el render)
┌───────────────▼──────────── Rust ──────────┴───────────┐
│  Árbol de widgets · signals · estilos y temas          │
│  Layout (taffy) · Texto (parley) · Render (vello)      │
│  Ventanas y eventos (winit) · Accesibilidad (accesskit)│
└────────────────────────────────────────────────────────┘
```

- **Árbol retenido en Rust.** Python crea la interfaz una vez y luego solo envía cambios puntuales.
- **Reactividad fina con signals.** Cada valor sabe qué nodos dependen de él; no hay virtual DOM ni reconstrucción.
- **Un layout y un render por frame.** Los cambios de un callback se agrupan.
- **El hilo de render no toma el GIL.** Compatible con Python free-threaded (3.13t+).
- **Datos grandes sin cruzar ítem por ítem.** Las listas leen de modelos en Rust o de buffers Arrow/numpy.
- **Accesible.** Lectores de pantalla como Narrador, NVDA o VoiceOver ven la interfaz a través de AccessKit: botones, textos, campos, listas (con «elemento 4 de 50» también en listas virtuales), elementos seleccionados y diálogos modales, sin escribir nada extra. Pueden pulsar, enfocar, escribir y desplazar. Si no hay ningún lector activo, no cuesta nada.
- **Dibujo por CPU o por GPU.** `ly.app(render="auto")` (por defecto) dibuja con la CPU en pantallas de hasta 2560×1440 y con la GPU en pantallas más grandes; si la GPU no arranca, usa la CPU. `render="cpu"` o `render="gpu"` fuerzan uno. Se ven igual: el mismo código de pintado escribe en los dos.

### Stack

| Capa | Crate |
|---|---|
| Ventanas y eventos | `winit` |
| Layout | `taffy` |
| Texto | `parley` |
| Render | `vello_cpu` + `softbuffer` (CPU) o `wgpu` + `vello` (GPU) |
| Accesibilidad | `accesskit` |
| Bindings | `pyo3` + `maturin` |
| Perfilado | `tracy` / `puffin` |
| Benchmarks | `criterion` |

### Metas de rendimiento

| Métrica | Meta | Medido hoy (ver [Métricas](#métricas)) |
|---|---|---|
| Frame (60 Hz / 120 Hz) | < 16 ms / < 8 ms | Dibujo por CPU, frame completo: 2,9 ms a 1180×720, 6,8 ms a 1920×1080 y 10,5 ms a 2560×1440. Un hover o un paso de rueda repintan solo lo que cambia: 0,8–5 ms |
| Clic → pintado | < 16 ms | Sin medir |
| Cambio de vista (`keep_alive`) | < 1 frame | Sin medir |
| Layout de 10 000 nodos | < 5 ms | **No se cumple todavía:** ~42 ms el primero y ~13 ms al cambiar el ancho de la ventana; 0,14 ms cuando solo cambia un estilo. Con 1 000 nodos, 4 ms y 1 ms |
| Scroll en lista de 1 000 000 filas | 60 fps constantes | 0,09 ms de CPU por paso de rueda (sin contar la GPU) |
| Memoria de una ventana sencilla | < 100 MB | 19 MB (contador) dibujando por CPU; 138 MB con GPU |

### Métricas

Medidas el 24-12-2026 en un portátil con Intel Core i7-1165G7 (4 núcleos), gráfica integrada Intel Iris Xe, 24 GB de RAM, Windows 11 y Python 3.13, con todo compilado en modo release. Cada cifra es la mediana de varias repeticiones; donde varió entre ejecuciones se da el rango.

**Motor, sin ventana** (`cargo run --release -p layrs-render --example bench`). Cada fila de prueba es una caja con borde, dos textos y un botón dentro de un scroll.

| | 1 000 nodos | 10 000 nodos |
|---|---|---|
| Crear los nodos (incluye preparar el texto) | 17 ms | 140–160 ms |
| Primer layout | 4 ms | 39–46 ms |
| Layout al cambiar el ancho de la ventana | 0,7–1 ms | 13 ms |
| Construir la escena de un frame | 0,06 ms | 0,12–0,16 ms |
| Hover: restyle + layout + escena | 0,05 ms | 0,13–0,14 ms |

Lista virtual (`ly.list`) con 1 000 000 de filas de texto: primer frame en 11 ms construyendo solo las 38 filas visibles; un paso de rueda cuesta 0,05 ms y saltar a otra zona de la lista 0,6 ms.

Cada texto guarda lo que mide: un texto que cabe en una línea mide lo mismo con cualquier ancho, así que al redimensionar no se vuelve a medir ni a partir en líneas. Al cruzar un breakpoint solo se recalcula el estilo de los nodos que tienen valores por breakpoint. Lo que queda es el cálculo de taffy, unos 0,75 µs por nodo.

**Lado de Python, sin ventana** (`python benchmarks/python_bench.py`). Mide construir el árbol en Python y codificar los comandos; aplicarlos en Rust es la fila «Crear los nodos» de arriba.

| | Tiempo |
|---|---|
| Crear un widget | 8–10 µs |
| Cambiar una señal que leen 1 000 textos | 1,9–2,2 ms |
| Cambiar 1 de 1 000 señales que lee un efecto | 0,29 ms |
| Cambiar una señal que lee un texto | 0,002 ms |
| `import layrs` | 121 ms |

**Apps reales, con ventana.** Arranque: desde lanzar el proceso hasta que la ventana es visible. Memoria: memoria privada del proceso tres segundos después. Mediana de 5 arranques.

| App | CPU (por defecto hasta 1440p) | GPU |
|---|---|---|
| Contador (`examples/01_hola_mundo.py`) | 0,71 s · 19 MB | 0,93 s · 138 MB |
| App git sobre este repositorio (`examples/git/app.py`) | 0,75 s · 41 MB | 1,08 s · 152 MB |
| Lista de 1 000 000 de commits (`examples/04_lista.py`) | 1,73 s · 267 MB | 1,91 s · 378 MB |

- La lista incluye 211 MB y 0,9 s que tarda el propio ejemplo en crear el millón de tuplas de Python.
- `import layrs` sin ventana ocupa 15 MB. Con GPU, solo iniciar el driver y wgpu ya son unos 64 MB (`cargo run --release -p layrs-platform --example mem`); por eso en pantallas normales se dibuja con la CPU.
- Dibujo por CPU (`cargo run --release -p layrs-render --example cpu`). Frame completo: 2,9 ms a 1180×720, 6,8 ms a 1920×1080, 10,5 ms a 2560×1440 y 23 ms en 4K; por eso en 4K se usa la GPU. Solo se repinta la zona que cambia: el hover de un botón cuesta 0,8 ms, 1,4 ms, 2 ms y 5,2 ms en esos tamaños (un 7–12 % de la ventana). Al hacer scroll se desplazan los píxeles ya dibujados y solo se pinta la franja que entra: un paso de rueda cuesta 1,2 ms, 1,9 ms, 5 ms y 8,4 ms (un 6–11 % de la ventana).
- Un spinner girando en una ventana de 1875×1125 px gasta un 4,4 % de un núcleo dibujando por CPU, frente a un 17 % con GPU. Las animaciones van a la frecuencia del monitor.
- Las sombras solo se dibujan fuera de la caja, como en CSS: en CPU, difuminar también la parte tapada costaba 10 veces más.
- Al principio cada ventana ocupaba unos 550 MB: vello reservaba unos 160 MB de buffers fijos para cualquier escena, y wgpu pedía la memoria de la GPU en bloques grandes. Layrs usa una copia de vello (`vendor/`) que empieza con buffers pequeños y los agranda cuando la GPU avisa de que una escena no cabe; ese frame se repite antes de mostrarse, así que nunca se ve a medias. `cargo run --release -p layrs-platform --example grow` comprueba que el resultado es idéntico píxel a píxel al de los buffers grandes.

**Tamaño del proyecto.** La extensión compilada (`_layrs.pyd`, con los iconos de Lucide incluidos) pesa 12,1 MB. El código son 5 331 líneas de Rust (más las copias de vello en `vendor/`) y 934 de Python, sin contar líneas vacías ni tests. Hay 68 tests en Rust y 46 en Python.

---

## Estructura del proyecto

```
layrs/
├── Cargo.toml                    # workspace de Rust
├── pyproject.toml                # build con maturin, metadatos de PyPI
├── README.md
├── LICENSE-MIT, LICENSE-APACHE   # doble licencia
├── CONTRIBUTING.md
│
├── crates/
│   ├── layrs-core/               # árbol de widgets, signals, ciclo de frame
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── tree.rs           # nodos, ids, inserción/borrado
│   │       ├── reactive.rs       # signals, efectos, agrupado por frame
│   │       ├── events.rs         # hit testing, foco, teclado
│   │       └── frame.rs          # scheduler: cambios → layout → render
│   │
│   ├── layrs-style/              # estilos, temas, tokens, breakpoints
│   │   └── src/
│   │       ├── parse.rs          # "1 dashed danger", "primary/40", "2rem"
│   │       ├── theme.rs          # tokens, modo claro/oscuro
│   │       ├── states.rs         # hover, pressed, focus, disabled, active
│   │       ├── responsive.rs     # valores por breakpoint
│   │       └── transition.rs     # interpolación de propiedades
│   │
│   ├── layrs-layout/             # puente con taffy, unidades, DPI
│   ├── layrs-text/               # parley, caché de glifos, edición de texto
│   ├── layrs-render/             # wgpu + vello, capas, recorte
│   ├── layrs-widgets/            # box, text, button, input, list virtual, nav...
│   ├── layrs-platform/           # winit, portapapeles, diálogos, accesskit
│   │
│   └── layrs-py/                 # bindings PyO3 (cdylib → módulo _layrs)
│       └── src/
│           ├── lib.rs
│           ├── app.rs
│           ├── state.rs          # ly.state ↔ signals
│           ├── widgets.rs
│           ├── style.rs          # ly.style, ly.theme
│           └── asyncio.rs        # integración con el event loop de Python
│
├── python/
│   └── layrs/                    # API pública en Python (delgada)
│       ├── __init__.py
│       ├── _layrs.pyi               # tipos para autocompletado
│       ├── app.py
│       ├── state.py
│       ├── widgets.py
│       ├── style.py
│       └── py.typed
│
├── examples/
│   ├── 00_estilos.py
│   ├── 01_hola_mundo.py
│   ├── 02_formulario.py
│   ├── 03_dashboard.py
│   └── 04_git_app.py
│
├── benches/                      # criterion: layout, render, listas, cambio de vista
├── tests/
│   ├── rust/                     # tests de cada crate
│   ├── python/                   # pytest de la API
│   └── visual/                   # capturas de referencia por plataforma y DPI
│
├── docs/                         # guía, referencia de estilos, arquitectura
│
└── .github/workflows/
    ├── ci.yml                    # tests en Windows, macOS, Linux
    ├── bench.yml                 # detecta regresiones de rendimiento
    └── release.yml               # wheels con maturin-action → PyPI
```

---

## Hoja de ruta

- [x] **0.1 · MVP:** ventana, `box`, `text`, flex/grid, clics, breakpoints, tema básico (además: `button`, `state` básico, `hover`/`pressed`/`disabled`, `ly.style`)
- [x] **0.2 · Widgets base:** `button`, `input`, `scroll`, `list` virtualizada (alto variable, claves, 50 M de filas), `nav`, `icon` (Lucide)
- [x] **0.3 · Reactividad y estilos completos:** `state`, estados (`hover`, `pressed`, `focus`, `focus_visible`, `active`, `disabled`), transiciones, animaciones al aparecer, desaparecer y cambiar de tamaño, `ly.style`, foco y navegación con teclado (Tab, flechas en `nav` y `list`)
- [x] **0.4 · Async y vistas:** integración con asyncio (callbacks `async`, `@ly.on_start`, `ly.call_soon` para otros hilos), `switch` con `keep_alive`, `spinner`
- [ ] **0.5 · Dogfooding:** app tipo git completa construida con Layrs
- [ ] **1.0 · Publicación:** wheels para Windows, macOS y Linux, documentación, benchmarks públicos

## Instalación (objetivo)

```bash
pip install layrs
```

Todavía no está en PyPI. Cuando se publique no hará falta compilar nada: un wheel por sistema, válido para Python 3.10 y posteriores.

| Sistema | Wheel |
|---|---|
| Windows | x86-64 |
| macOS | Apple Silicon e Intel |
| Linux (glibc 2.17 o posterior) | x86-64 y ARM64 |

En un Linux sin escritorio instalado hacen falta `fontconfig`, alguna fuente y las librerías de X11 (`libxkbcommon-x11`, `libXcursor`, `libXi`, `libXrandr`, `libX11-xcb`). Alpine (musl) no tiene wheel.

## Desarrollo

```bash
git clone https://github.com/angeldevmobile/Layrs.git && cd Layrs
python -m venv .venv
source .venv/bin/activate          # Windows: .venv\Scripts\activate
pip install maturin pytest
maturin develop --release
python examples/01_hola_mundo.py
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
