# Take the program: the installers, every file, and the first commands.

start-meta-title = Obtener el programa · 333
start-meta-description = Instala 333 Standard o 333-nano en Windows, macOS o Linux, o pon nano zero en una placa ESP32-S3, y comprueba cada archivo con la versión publicada.

start-heading = Obtener el programa
start-lede = 333 es un programa pequeño que dejas en marcha en un ordenador del que puedas prescindir. Viene en tres formas; toma la que te encaje.
start-files-machine = Tu máquina
start-row-macos-aarch64 = Mac, Apple silicon
start-row-macos-x86_64 = Mac, Intel
start-row-windows = Windows
start-rule = Nada arranca hasta que tú lo arrancas.
start-rule-detail = El instalador deja un archivo en su sitio y no ejecuta nada. Tu nodo se conecta a alguien por primera vez cuando tú ejecutas <code>333-nano start</code> o <code>333-nano run</code>, o lo creas en la ventana de 333 Standard.
start-standard-title = 333 Standard
start-standard-p = La aplicación de escritorio: el nodo, su ventana y sus módulos en una sola instalación. Ábrela una vez instalada y crea tu nodo en su ventana. La ventana muestra una vez una cadena de respaldo; anótala.
start-files-file = Archivo
start-row-ubuntu = Ubuntu y Debian
start-row-fedora = Fedora
start-row-arch = Arch Linux
start-standard-after = Los paquetes de Linux llevan la versión en el nombre, así que esos enlaces abren la página de versiones. Nada aquí está firmado con un certificado de desarrollador, así que Windows o un Mac pueden negarse a abrir un archivo hasta que lo permitas.
start-nano-title = 333-nano
start-nano-p = El nodo solo, para una terminal, un servidor o una máquina pequeña. En Linux o en un Mac, en una terminal:
start-nano-installer = El instalador elige el archivo para la máquina en la que se ejecuta, lo comprueba con el <code>SHA256SUMS</code> de la versión y lo deja en <code>~/.local/bin/333-nano</code>. No pone nada en marcha ni pide contraseña. <a href="/install.sh">Léelo antes</a>; es corto.
start-nano-then = Después, crea tu nodo y ponlo en marcha:
start-nano-after = <code>enter</code> crea tu nodo y encuentra la red por sí solo, y muestra una vez una cadena de respaldo; anótala. <code>start</code> pone el nodo en marcha ahora y cada vez que arranca el ordenador. <code>333-nano status</code> muestra si está conectado, <code>333-nano stop</code> lo detiene y <code>333-nano help</code> lista todas las órdenes.
start-nano-invite = Si alguien te dio una invitación, úsala en lugar de <code>enter</code>. El nodo de este sitio tiene una:
start-nano-windows = En Windows, ejecuta 333-nano en WSL2, o toma 333 Standard, que lo incluye.
start-zero-title = nano zero
start-zero-p = El nodo en una placa ESP32-S3 con 16 MB de flash y 8 MB de PSRAM, sin hacer nada más. 333 Standard lo graba en la placa, y 333-nano también: <code>333-nano module add esp32</code> y luego <code>333-nano esp32 flash</code>.
start-check-title = Comprobar un archivo
start-check-p = Todos los archivos están en <a href="https://github.com/needmoretruth/333/releases/latest">la página de versiones</a>. <code>sha256sum -c SHA256SUMS --ignore-missing</code> dice <code>OK</code> junto a cada archivo que es, byte a byte, el de allí. <code>gh attestation verify FILE --repo needmoretruth/333</code> dice que lo construyeron los flujos de trabajo de este repositorio, y desde qué commit.
