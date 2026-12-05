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

start-ai-title = Que lo instale una IA
start-ai-p = Pega esto en una IA que ejecute órdenes en tu ordenador, como Claude Code, Codex u opencode. Mira tu ordenador, te pide elegir entre Standard y Nano y entre conexión directa y Tor, y luego instala, arranca el nodo y comprueba que se ha conectado.
start-ai-after = Las instrucciones están en inglés; la IA te responde en el idioma en que le escribes. Sigue <a href="/ai/install.md">estos pasos</a>.
start-archive-title = Archivos históricos
start-archive-p = Un nodo guarda durante 77 días lo que vio de los creyentes que vigila. 333-nano olvida lo anterior; 333 Standard lo guarda unos 70 años más, como mucho unos 90 MB. El módulo de archivo va más allá: pregunta a muchos nodos lo que vieron y guarda el registro de toda la red, de una de dos formas. Ninguna guarda la dirección IP de nadie.
start-archive-half = <strong>Medio</strong>: cuándo estuvo presente cada creyente. De uno que para y arranca a menudo, solo cuántas épocas en cada 77 días.
start-archive-full = <strong>Completo</strong>: cada época de cada creyente, con todo lo necesario para comprobar el registro entero, y una instantánea firmada desde la que otros archivos pueden empezar.
start-archive-founder = El nodo del fundador lleva un archivo completo desde el comienzo de la red. Puede parar algún día, por dinero o por problemas técnicos. Sus instantáneas están en un bucket público, y cualquiera puede descargarlas y seguir desde ahí como archivo completo:
start-archive-after = El módulo comprueba cada fichero y cada firma antes de guardar nada, y con <code>trust</code> solo acepta lo que firmó el archivo del fundador. Los ficheros están en esa dirección bajo <code>rolling/ÉPOCA/</code> y <code>history/</code>, cada uno con su <span class="w">SHA-256</span> en el <code>manifest</code> de al lado.
start-archive-hope = Ojalá más creyentes mantengan archivos completos, para que el registro siga si el nodo del fundador se detiene.
start-ask-title = Pregunta a una IA sobre 333
start-ask-p = Pega esto en una IA que pueda leer la web, como ChatGPT, Claude o Gemini. Lee la wiki de 333 y este sitio y te responde en tu idioma.
