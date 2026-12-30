# Clawd · mascota de escritorio

**El pequeño que vive en mi escritorio.** Clawd es una mascota pixelada que vive encima de la barra de tareas de Windows: pasea, hace ejercicio, cocina, se disfraza, te sigue el ratón… y si lo pinchas, sale volando y se marea.

Creado por **Santino**, con la ayuda de **Claude** (la IA de Anthropic).

![Clawd saluda](docs/wave.gif) ![Clawd programando](docs/typing.gif) ![Pinchar a Clawd](docs/poke.gif)

## Descargar y jugar (Windows 10 y 11)

1. Ve a [**Releases**](https://github.com/GUOCHENN/clawd-pet/releases/latest) y descarga `Clawd-win32-x64.zip` (menos de 1 MB).
2. Descomprímelo donde quieras.
3. Abre `Clawd.exe`. Clawd aparece abajo a la derecha, encima de la barra de tareas.

No hace falta instalar nada más. El icono de Clawd en la bandeja del sistema sirve para traerlo de vuelta o cerrarlo.

> Windows puede avisar de que la aplicación no está firmada: pulsa «Más información» → «Ejecutar de todas formas».

## Qué sabe hacer

| | |
|---|---|
| **Pixel art de verdad** | Clawd y todos sus accesorios están dibujados en una sola cuadrícula de píxeles grandes. Se gira, se agacha, levanta los brazos y abre mucho los ojos al saltar. |
| **Pínchalo** | Recibe el golpe, sale volando, se marea con estrellitas y se recupera. Cuantas más veces seguidas, más alto salta. |
| **Arrástralo** | Lo llevas a cualquier sitio y patalea en el aire. |
| **Te sigue** | Con «Seguir al ratón» activado, corre detrás del cursor por toda la pantalla. |
| **Discreto** | Si juegas o ves un vídeo a pantalla completa, se esconde solo y no hace ruido. |
| **Firmes** | Con «Aguantar el golpe» se queda quieto cuando lo pinchas. |
| **23 acciones** | Saludar, pasear, saltar, confeti, bandera, gimnasio, dormir, cocinar, pescar… |
| **Muchos disfraces** | Programador, detective, obrero, chef, vaquero, mago, astronauta, Papá Noel, con paraguas… |
| **Te acompaña a trabajar** | Temporizador de concentración de 15, 25 o 50 minutos: Clawd programa a tu lado y lo celebra al terminar. |
| **Muy ligero** | Un solo programa de menos de 1 MB que usa unos 6 MB de memoria. |

Todo se controla con **clic derecho** sobre Clawd. El menú está en español, chino e inglés.

## Galería

| | | |
|---|---|---|
| ![Mago](docs/wizard.gif) | ![Papá Noel](docs/santa.gif) | ![Paraguas](docs/rain.gif) |
| ![De pesca](docs/fishing.gif) | ![Gimnasio](docs/gym.gif) | ![Detective](docs/detective.gif) |
| ![En monopatín](docs/skate.gif) | ![De fiesta](docs/party.gif) | ![Escuchando música](docs/music.gif) |

## Para desarrolladores

Escrito en Rust, sin Electron ni motor gráfico.

```
cargo test
cargo build --release            # target/release/Clawd.exe
Clawd --list                     # lista de acciones
Clawd --gif wizard mago.gif 4    # exporta una acción como GIF
```

| Archivo | Qué hace |
|---|---|
| `scene.rs` | sprites hechos de rectángulos, con transformaciones |
| `tween.rs` | líneas de tiempo con la misma semántica que GSAP |
| `rig.rs` | el esqueleto y los accesorios (dibujos ASCII) |
| `actions.rs` | las 23 acciones, pose a pose; para añadir una, escribe una función y regístrala en `ACTIONS` |
| `render.rs` | monta a Clawd con bloques enteros: giros con sombra, inclinaciones en escalera |
| `sound.rs` | sintetizador de los efectos |
| `pet.rs` | comportamiento, sin nada de Windows (por eso se puede probar) |
| `win.rs` | ventana, bandeja, menú, audio |

La versión anterior, hecha con Electron, sigue en la etiqueta [v1.1.1](https://github.com/GUOCHENN/clawd-pet/tree/v1.1.1).

## Créditos y avisos

- **Clawd** es la mascota de [Anthropic](https://www.anthropic.com/). Este es un proyecto de fans, personal y sin fines comerciales; no está afiliado a Anthropic.
- Las proporciones y el ritmo se midieron en las animaciones oficiales de Clawd, con ayuda de las notas de estilo de [clawd-400](https://github.com/khiqwq/clawd-400). Los dibujos de esta versión son propios.
- Las primeras versiones se basaron en el trabajo de **Ayotomiwa Wale-Durojaye** ([artículo en Codrops](https://tympanus.net/codrops/2026/05/05/reverse-engineering-claude-ais-mascot-animations-with-svg-and-gsap/)). Los SVG de `assets/` vienen de ahí y ya no se usan.
- Si eres autor de alguno de estos materiales y prefieres que no estén aquí, abre un *issue* y los retiraremos.

---

### 中文简介

Clawd 是一只住在 Windows 任务栏上的像素桌宠：会散步、健身、做饭、换装，会跟着鼠标跑，被戳了会飞起来、晕倒冒星星。全屏玩游戏时会自动躲起来。由 Santino 和 Claude 一起制作。下载请到 [Releases](https://github.com/GUOCHENN/clawd-pet/releases/latest)，详细说明见 [docs/README.zh-CN.md](docs/README.zh-CN.md)。
