# Clawd · mascota de escritorio (edición Rust)

El mismo Clawd de siempre, reescrito como programa nativo de Windows: un solo `Clawd.exe` de menos de 1 MB, sin Electron, sin GSAP y sin instalar nada.

![Mago](docs/wizard.gif) ![Papá Noel](docs/santa.gif) ![Paraguas](docs/rain.gif)

## 中文

- **单个 exe，不到 1 MB**，空闲时约占 3 MB 私有内存，CPU 几乎为 0；画面和位置都没变时不重绘。
- 原版的 19 个动作、11 套装扮、连击、跟随鼠标、全屏自动隐藏全部保留。
- **新增**
  - 三个新装扮：圣诞老人（12 月会经常自己出现）、下雨撑伞、钓鱼
  - 专注计时（15 / 25 / 50 分钟）：头顶显示倒计时，Clawd 陪你敲代码，结束时放烟花并弹出通知
  - 中文 / 西班牙语 / 英语菜单，默认跟随系统语言
  - 四档大小、四档音量、重力（松手会掉回任务栏）、开机自动启动
  - 记住上次待的位置；拔掉显示器后会自己走回可见区域；不同缩放比例的多显示器都清晰
  - 可以把任意动作导出成 GIF 或 PNG
- 不再启动常驻的 PowerShell 进程来检测全屏，直接调用系统接口。

操作和原来一样：点一下捉弄它，按住拖动，右键打开菜单。再次运行 `Clawd.exe` 会把它叫回右下角。

```
Clawd --action wizard            启动后直接播放某个动作
Clawd --list                     列出所有动作
Clawd --gif wizard mago.gif 4    导出 GIF（最后的数字是放大倍数）
Clawd --png wizard 1.5 mago.png  导出动作第 1.5 秒的画面
```

设置保存在 `%APPDATA%\clawd-pet\settings.json`。

## Compilar

```
cargo test
cargo build --release      # target/release/Clawd.exe
```

| Archivo | Qué hace |
|---|---|
| `scene.rs` | grupos y rectángulos con transformaciones; lee los SVG |
| `tween.rs` | líneas de tiempo con la misma semántica que GSAP |
| `rig.rs` | el esqueleto y los accesorios (dibujos ASCII) |
| `actions.rs` | las 22 acciones; para añadir una, escribe una función y regístrala en `ACTIONS` |
| `render.rs` | pixel art: un color exacto por píxel, sin bordes borrosos |
| `sound.rs` | sintetizador de los efectos |
| `pet.rs` | comportamiento, sin nada de Windows (por eso se puede probar) |
| `win.rs` | ventana, bandeja, menú, audio |

## Créditos

Clawd es la mascota de [Anthropic](https://www.anthropic.com/); este es un proyecto de fans sin fines comerciales. Los dibujos de confeti, bandera y gimnasio y los tiempos de varias animaciones son de **Ayotomiwa Wale-Durojaye** ([artículo en Codrops](https://tympanus.net/codrops/2026/05/05/reverse-engineering-claude-ais-mascot-animations-with-svg-and-gsap/)). La cuadrícula de 12×8 viene de [ClawdMoji](https://github.com/afspies/clawdmoji).
