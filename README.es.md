# maku

[English](README.md) | **Español**

Mira anime desde la terminal en tu **iPad / iPhone** con **VLC**, en **Android** con la app **mpv**, o en **Windows** y **Linux** con **mpv**. Sin Mac, sin navegador y sin descargar nada, salvo que tú quieras.

*maku* (幕) es el telón de un teatro, o un acto de una obra: el telón se levanta cuando empieza un episodio. Es el sucesor de isekari, reescrito en Rust, y está basado en la parte de anime de [kari](https://github.com/dhairya3391/kari), de Dhairya.

```
$ maku frieren
Select anime: Frieren: Beyond Journey's End  (TV, 2023) [28 eps]
Episode (1-28): Episode 1
Ready: first segment 790 KB in 0.4s, buffering ahead in the background.

~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
~  Tap here to open in VLC  ~
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
```

Los mensajes de maku están en inglés; aquí abajo se explica qué significa cada cosa.

## Qué necesitas

**iPad / iPhone:**
- **iSH Shell** (gratis, App Store)
- **VLC for Mobile** (gratis, App Store)

**Windows 10/11 (64 bits):** **mpv** (el instalador lo añade). Opcional: `fzf` para menús más cómodos y `ffmpeg` para guardar las descargas como `.mkv`.

**Linux (64 bits):** **mpv**. Opcional: `fzf` para menús más cómodos y `ffmpeg` para guardar las descargas como `.mkv`.

**Android (móviles y tablets de 64 bits):**
- **Termux** (gratis, desde [F-Droid](https://f-droid.org/packages/com.termux/); la versión de Play Store está anticuada)
- **mpv** (gratis, Play Store, de Ilya Zhuravlev), o VLC

macOS llegará más adelante.

## Instalación

Abre la sección de tu dispositivo.

<details>
<summary><b>iPad / iPhone (iSH)</b></summary>

Abre iSH y pega esto:

```sh
wget -qO- https://raw.githubusercontent.com/AeroDyn4m1c/maku/main/install.sh | sh
```

El instalador descarga el programa maku en `/usr/local/bin` e instala `fzf` para los menús.

</details>

<details>
<summary><b>Android (Termux)</b></summary>

Abre Termux y pega:

```sh
pkg update && pkg upgrade
curl -sL https://raw.githubusercontent.com/AeroDyn4m1c/maku/main/install.sh | sh
```

El instalador pone maku en Termux e instala `fzf` para los menús. Los episodios se abren en la app **mpv** (o VLC): la primera vez, Android te pregunta con qué app abrirlos; elígela y toca **Siempre**.

Para descargar, deja una vez que Termux use el almacenamiento del móvil con `termux-setup-storage`, e instala ffmpeg para los archivos `.mkv` con `pkg install ffmpeg`.

Si un episodio se para mientras Termux está en segundo plano, pon el uso de batería de Termux en **Sin restricciones** (Ajustes › Aplicaciones › Termux › Batería).

</details>

<details>
<summary><b>Windows</b></summary>

Todo se instala desde la consola, sin descargar archivos a mano. En PowerShell o Windows Terminal:

```powershell
irm https://raw.githubusercontent.com/AeroDyn4m1c/maku/main/install.ps1 | iex
```

Instala `maku.exe` en `%LOCALAPPDATA%\Programs\maku` (y añade esa carpeta al PATH) y, con `winget`, lo que falte: **mpv** (reproductor), **fzf** (menús más cómodos) y **ffmpeg** (descargas como `.mkv`). Después abre una ventana de terminal nueva y ejecuta `maku`. Funciona en PowerShell, cmd y Git Bash.

Versión de prueba: `$env:MAKU_TEST=1; irm https://raw.githubusercontent.com/AeroDyn4m1c/maku/maku-test-branch/install.ps1 | iex`. Para no instalar los programas extra, escribe antes `$env:MAKU_NO_DEPS=1`.

Tus datos están en `%LOCALAPPDATA%\maku`.

</details>

<details>
<summary><b>Linux</b></summary>

```sh
curl -sL https://raw.githubusercontent.com/AeroDyn4m1c/maku/main/install.sh | sh
```

El instalador descarga el programa maku en `/usr/local/bin` (o en `~/.local/bin` si no se puede escribir ahí).

</details>

maku es un único archivo y no necesita nada más.

**Actualizar:** `maku -u`.

**¿Usabas isekari (kari)?** La primera vez que se abre, maku copia tu historial, tu lista de pendientes, las series que sigues y el estado de las noticias de kari, así que no pierdes nada.

## Uso

```sh
maku                 # menú de inicio (ver más abajo)
maku frieren         # buscar directamente
maku -d one piece    # doblaje en inglés
maku -e 5 frieren    # empezar en el episodio 5
maku -c              # seguir viendo (historial)
maku -w dandadan     # añadir a la lista de pendientes (maku -w sin nombre la abre)
maku -W "my hero academia"  # orden para verla: temporadas, películas, OVAs, spin-offs
maku -f frieren      # seguir un anime para recibir noticias (maku -f sin nombre abre la lista)
maku -n              # noticias de los animes que sigues
maku -D frieren 1-12 # descargar los episodios 1-12 (ver "Descargar para ver sin conexión")
maku -S              # sincronizar con tus otros dispositivos (ver "Sincronizar entre dispositivos")
maku -u              # actualizar maku
maku -h              # todas las opciones
```

En el iPad / iPhone:

1. Elige el anime y el episodio. Escribe para filtrar y luego toca la opción o pulsa Enter.
2. Espera a que aparezca **"Ready: first segment ..."** (listo). maku comprueba que el vídeo llega de verdad antes de mostrar el enlace.
3. **Toca el recuadro verde "Tap here to open in VLC"** (toca aquí para abrir en VLC). VLC se abre y empieza a reproducir, con subtítulos en inglés si es la versión subtitulada.
4. Cuando termines, vuelve a iSH, pulsa **Enter** y elige una opción: **next** (siguiente), **replay** (repetir), **previous** (anterior), **select** (elegir episodio), **switch to dub/sub** (cambiar a doblado/subtitulado), **quality** (calidad), **search** (buscar otro anime), **start menu** (menú de inicio) o **quit** (salir).

En Windows y Linux el episodio se abre directamente en mpv (VLC solo se usa si mpv no está instalado), y el mismo menú aparece en la terminal.

### La primera vez en iPad / iPhone: permite el acceso a la ubicación

La primera vez que reproduzcas algo, iOS pregunta si **iSH** puede usar tu ubicación. Elige **Permitir al usar la app** (o **Siempre**).

maku no usa tu ubicación. Leerla es el truco habitual para que iSH siga funcionando en segundo plano, y iSH tiene que seguir funcionando mientras ves el episodio (ver "Cómo funciona"). Si dices que no, la reproducción se para a los pocos segundos de tener VLC delante.

## Menú de inicio, pendientes y noticias

`maku` sin nada más abre el menú de inicio:

```
maku 3.0.0
  1 JUJUTSU KAISEN - next: ep 7/24 (sub)
  2 ONE PIECE - next: ep 1101/1179 (sub)
  w Watchlist (3)
  f Following (4)
  n News (15, 2 new!)
  h All history
Number, letter, or an anime name to search (Enter quits):
```

- **Un número** reproduce el siguiente episodio de ese anime. La lista muestra los 5 más recientes que no has terminado.
- **Escribe un nombre** y pulsa Enter para buscar, igual que `maku <nombre>`.
- **w, Watchlist (pendientes):** animes que quieres ver. Escribe un nombre para añadirlo, `d2` borra la entrada 2, y un número busca esa entrada como si escribieras `maku <nombre>`, así que ahí eliges la temporada. Un anime sale de la lista en cuanto empiezas a verlo.
- **f, Following (siguiendo):** cuando empiezas el último episodio disponible, maku pregunta si quieres seguir ese anime. En esta lista, escribe un nombre para buscar y seguir cualquier anime (también los que viste en otro sitio), `a` añade uno de tu historial y `d2` deja de seguir la entrada 2.
- **n, News (noticias):** revisa todo lo que sigues de una vez y muestra solo lo nuevo: episodios nuevos, temporadas nuevas, y películas, especiales y OVAs. Las temporadas que no has visto siguen en la lista hasta que las veas o las descartes. Las películas y especiales que ya existían cuando empezaste a seguir el anime no cuentan como noticia. Si no hay nada, dice "Nothing new." (nada nuevo). El menú de inicio muestra `News (15, 2 new!)` en verde solo para lo que todavía no has visto en Noticias. maku también lo revisa solo una vez al día, la primera vez que abres el menú de inicio.
- **h, All history (historial):** todo tu historial. Un número sigue con ese anime, y `d2` borra la entrada 2 del historial.

## Sincronizar entre dispositivos

Empieza un episodio en el iPad y sigue en el PC. maku mantiene igual en todos tus dispositivos el **historial, la lista de pendientes y las series que sigues**, usando un **gist privado** (una nota secreta) de tu propia cuenta de GitHub. Nadie más lo ve, y para esto maku solo habla con GitHub.

En cada dispositivo ejecuta `maku -S` (o pulsa `s` en el menú de inicio) y sigue los pasos: crea un token en <https://github.com/settings/tokens/new> (un token *classic* con solo la casilla **gist** marcada), pégalo y listo. El primer dispositivo crea el gist; los demás lo encuentran solos. Después maku sincroniza por sí mismo al abrirse, al empezar un episodio y al salir.

- Si los dos dispositivos cambiaron algo, gana el anime visto más recientemente; las listas se juntan. Lo que quitas en un dispositivo se quita también en el otro.
- Volver a ejecutar `maku -S` sincroniza al momento, o desconecta el dispositivo (`d`). El token se guarda en la carpeta de datos de maku (en Linux/iSH solo lo puedes leer tú); para anularlo, bórralo en <https://github.com/settings/tokens>.

## Orden para ver una serie

`maku -W <anime>` busca el anime y muestra toda la franquicia por fecha de estreno: temporadas, películas, OVAs, especiales y spin-offs.

```
Watch order: My Hero Academia
By release date.
 1. Season    My Hero Academia  (2016, 13 eps)  <- searched
 2. Season    My Hero Academia Season 2  (2017, 25 eps)
 3. OVA       Boku no Hero Academia: Sukue! Kyuujo Kunren!  (2017)
 4. OVA       Boku no Hero Academia: Training of the Dead  (2017)
 5. Season    My Hero Academia Season 3  (2018, 25 eps)
 6. Movie     My Hero Academia: Two Heroes  (2018)
   ...
```

El orden es el de estreno, que normalmente es el orden en que hay que verla. Los resúmenes, los crossovers y los remakes no aparecen. `<- searched` marca el anime que buscaste.

## Descargar para ver sin conexión

```sh
maku -D frieren 5        # un episodio
maku -D frieren 1-12     # varios seguidos
maku -D frieren 13-      # del episodio 13 al último
maku -D -d frieren all   # todos los episodios, doblados
maku -D frieren          # eliges la temporada y luego escribes qué episodios
maku -D                  # pregunta el anime, la temporada y los episodios
maku -c -D 6-10          # más episodios de un anime de tu historial
maku -D -o ~/videos frieren 1-3   # guardar en otra carpeta
```

Antes de descargar siempre eliges la temporada (AniList trata cada temporada por separado). Los episodios van después del título; si el propio título termina en un número, ponlo entre comillas: `maku -D "mob psycho 100" 3`.

Cada episodio se guarda como `<título> - Episode 05 (sub).mkv`, con los subtítulos dentro del archivo. Un episodio de 24 minutos ocupa unos 250-450 MB. Si descargas varios, cada uno se guarda mientras se descarga el siguiente.

**Una sola vez en iPad / iPhone: conecta la carpeta de VLC con iSH.** Las descargas van a `/mnt/vlc`, que maku espera que sea la carpeta de VLC, así aparecen directamente en la biblioteca de VLC:

```sh
mkdir -p /mnt/vlc && mount -t ios . /mnt/vlc
```

En la ventana que se abre, elige **En mi iPhone** (o **En mi iPad**) › **VLC**. iSH puede olvidarlo después de reiniciarse; maku te avisa cuando tengas que volver a ejecutar la línea `mount`. En Android, las descargas van a la carpeta **Download/maku** del móvil (antes ejecuta una vez `termux-setup-storage`; maku te lo recuerda); en Linux y Windows, a `Downloads/maku`.

**Para archivos .mkv, instala ffmpeg una vez:** `apk add ffmpeg` en iSH (unos 100 MB), `pkg install ffmpeg` en Android. Sin ffmpeg, maku guarda un vídeo `.ts` con un archivo de subtítulos `.vtt` aparte. En iSH, ffmpeg tarda unos 20 segundos por episodio.

Para descargar, iSH tiene que seguir funcionando, igual que al reproducir: déjalo abierto, o permite el acceso a la ubicación (ver arriba) y cambia a otras apps. Si una descarga se interrumpe, vuelve a ejecutar el mismo comando: sigue donde se quedó y se salta los episodios que ya están guardados.

## Cómo funciona

maku sigue el mismo camino que el proveedor AniCine del kari original:

1. Busca el título en **AniList**, que da el número de episodios y el identificador de MyAnimeList.
2. Abre el reproductor de **Megaplay** para `identificador / episodio / sub|dub`.
3. Pide a Megaplay las fuentes y descifra el token AES, que da la lista de reproducción HLS.
4. Firma la dirección del CDN (HMAC-SHA256), igual que kari.

El servidor de vídeo rechaza cualquier petición sin la cabecera `Referer`, y VLC para iOS no puede enviarla. Por eso, en iSH, maku tiene un pequeño servidor local en `127.0.0.1:8642`: VLC reproduce desde ahí, y maku descarga los trozos de vídeo él mismo (con la cabecera), un poco por delante de donde va VLC, y los guarda en memoria. Si VLC pide un trozo que todavía no está, por ejemplo al adelantar, el servidor espera a tenerlo en vez de responder "no encontrado", porque VLC lo tomaría como el final del vídeo. Por eso iSH tiene que seguir vivo en segundo plano mientras VLC reproduce.

Android usa el mismo servidor local: allí las apps de vídeo tampoco pueden enviar la cabecera. maku abre el episodio en la app que elegiste (mpv o VLC), con los subtítulos como una pista dentro del vídeo, y mantiene Termux despierto mientras lo ves.

En Windows y Linux, maku no necesita el servidor local y abre mpv directamente con las cabeceras (VLC si no hay mpv).

maku está escrito en Rust y es un único programa sin dependencias. La versión para iSH está hecha para procesadores antiguos de 32 bits (i586) y usa cifrado escrito en Rust puro, porque el emulador de iSH calcula mal algunas instrucciones de procesadores modernos.

## Ajustes

Se configuran con variables de entorno, por ejemplo en `~/.profile`:

| Variable | Por defecto | Qué hace |
| --- | --- | --- |
| `MAKU_MODE` | `sub` | `sub` (subtitulado) o `dub` (doblado) |
| `MAKU_QUALITY` | `best` | `best`, `worst`, `1080`, `720`, `480`, `360` |
| `MAKU_SUB_LANG` | `English` | idioma de los subtítulos (`Spanish`, `French`, ...) o `none` (sin subtítulos) |
| `MAKU_PLAYER` | auto | `ish`, `android`, `mpv`, `vlc` o `link` (solo muestra la dirección del vídeo) |
| `MAKU_PORT` | `8642` | puerto del servidor local (iSH, Android) |
| `MAKU_AHEAD` | `20` | trozos de vídeo (unos segundos cada uno) que se cargan por delante de VLC |
| `MAKU_PARALLEL` | `2` | trozos que se descargan a la vez al reproducir |
| `MAKU_DOWNLOAD_DIR` | `/mnt/vlc` en iSH, `Download/maku` en Android | dónde guarda `-D` los episodios |
| `MAKU_DL_PARALLEL` | `4` | trozos que `-D` descarga a la vez |
| `MAKU_NO_FZF` | | ponla para usar menús numerados en vez de fzf |
| `MAKU_NO_CLEAR` | | ponla para que no se limpie la pantalla |
| `MAKU_NO_KEEPALIVE` | | ponla para no usar el truco de la ubicación |
| `MAKU_DEBUG` | | ponla para ver cuánto tarda cada paso |

Tu historial, lista de pendientes, series que sigues y noticias están en `~/.local/state/maku/` (Windows: `%LOCALAPPDATA%\maku`).

## Problemas frecuentes

- **VLC se abre pero no reproduce nada, o se para a los pocos segundos.** iSH se suspendió. Permite el acceso a la ubicación para iSH (Ajustes → iSH → Ubicación → **Siempre**) y no cierres iSH del todo mientras ves algo. Para ver qué hizo el servidor local: `tail -30 ~/.cache/maku/proxy.log`.
- **Android: el episodio se para al rato.** Samsung y otros móviles cierran las apps en segundo plano para ahorrar batería. Pon el uso de batería de Termux en **Sin restricciones** (Ajustes › Aplicaciones › Termux › Batería).
- **Android: no hay subtítulos.** Si maku dijo "Subtitles could not be loaded" (no se pudieron cargar los subtítulos), vuelve a poner el episodio. Si no, toca el botón de subtítulos del reproductor y elige la pista (VLC la deja apagada al principio).
- **"Could not download the first video segments"** (no se pudieron descargar los primeros trozos): el servidor de vídeo no entregó el principio del episodio. Puede que tu Wi-Fi o tu proveedor de internet lo bloquee; prueba con otra red.
- **Al adelantar se queda parado un momento.** maku solo descarga un poco por delante de VLC, así que después de adelantar primero descarga la parte nueva; VLC espera y luego sigue.
- **"Episode N (dub) is not available"** (el episodio N doblado no está disponible): ese episodio todavía no tiene doblaje. Cambia a subtitulado.
- **"The video server asks maku to slow down"** (el servidor pide ir más despacio): demasiadas descargas en poco tiempo. maku espera y sigue solo.
- **Tarda en empezar.** Ejecuta `MAKU_DEBUG=1 maku frieren` para ver qué paso tarda. Con menos calidad (`maku -q 720 ...`) también carga antes.
- **"Local proxy failed to start"** (no se pudo iniciar el servidor local): otro programa usa el puerto. Ejecuta `MAKU_PORT=8700 maku`.
- **No aparece nada que se pueda tocar:** actualiza iSH. Las versiones antiguas no admiten enlaces en la terminal.
- **De repente la búsqueda o la reproducción dejan de funcionar:** probablemente cambió la web de origen. Ejecuta `maku -u` para tener los últimos arreglos.

## Compilar

```sh
cargo build --release        # este ordenador
./build-ish.sh               # iSH (necesita: rustup target add i586-unknown-linux-musl)
./build-release.sh           # archivos de iSH, Linux y Android (arm64) en dist/
```

En Windows (rustup + Visual Studio Build Tools): `powershell -File build-windows.ps1`.

## Créditos

- [kari](https://github.com/dhairya3391/kari) de Dhairya (MIT), de donde viene la lógica del proveedor y las claves de Megaplay.
- [ani-cli](https://github.com/pystardust/ani-cli), por la idea de usar iSH y VLC.

Esta herramienta no aloja ningún contenido; solo enlaza a vídeos que ya son públicos.

## Licencia

MIT. Ver [LICENSE](LICENSE).
