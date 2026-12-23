# Take the program: the installers, every file, and the first commands.

start-meta-title = Obtener el programa · 333
start-meta-description = Descarga 333 Standard para Windows, macOS o Linux, usa 333-nano en una terminal o pon nano zero en una placa ESP32-S3. Una IA puede guiarte paso a paso.

start-heading = Obtener el programa
start-lede = 333 es un programa pequeño que dejas en marcha en un ordenador del que puedas prescindir. Casi todo el mundo toma 333 Standard, la aplicación de escritorio.
start-tab = Puedes probarlo antes sin instalar nada.
start-row-macos-aarch64 = Mac con Apple silicon
start-row-macos-x86_64 = Mac con chip Intel
start-row-windows = Windows
start-rule = Nada arranca hasta que tú lo arrancas.
start-rule-detail = El instalador deja un archivo en su sitio y no ejecuta nada. Tu nodo se conecta a alguien por primera vez cuando tú ejecutas <code>333-nano start</code> o <code>333-nano run</code>, o eliges cómo se conecta en 333 Standard.
start-row-ubuntu = Ubuntu y Debian
start-row-fedora = Fedora
start-row-arch = Arch Linux
start-nano-title = 333-nano
start-nano-p = El nodo solo, para una terminal, un servidor o una máquina pequeña. En Linux o en un Mac, en una terminal:
start-nano-installer = El instalador elige el archivo para la máquina en la que se ejecuta, lo comprueba con el <code>SHA256SUMS</code> de la versión y lo deja en <code>~/.local/bin/333-nano</code>. No pone nada en marcha ni pide contraseña. <a href="/install.sh">Léelo antes</a>; es corto.
start-nano-then = Después, crea tu nodo y ponlo en marcha:
start-nano-after = <code>enter</code> crea tu nodo y encuentra la red por sí solo, y muestra una cadena de respaldo, que te devuelve tu nombre si pierdes este ordenador; guarda una copia en otro sitio. <code>333-nano backup</code> la vuelve a mostrar. <code>start</code> pone el nodo en marcha ahora y cada vez que arranca el ordenador. <code>333-nano status</code> muestra si está conectado, <code>333-nano stop</code> lo detiene y <code>333-nano help</code> lista todas las órdenes.
start-nano-invite = Si alguien te dio una invitación, úsala en lugar de <code>enter</code>. El nodo de este sitio tiene una:
start-nano-windows = En Windows, ejecuta 333-nano en WSL2, o toma 333 Standard, que lo incluye.
start-zero-title = nano zero
start-zero-p = El nodo en una placa ESP32-S3 con 16 MB de flash y 8 MB de PSRAM, sin hacer nada más. 333 Standard lo graba en la placa, y 333-nano también: <code>333-nano module add esp32</code> y luego <code>333-nano esp32 flash</code>.
start-check-p = Para comprobar un archivo, descarga <a href="https://github.com/needmoretruth/333/releases/latest/download/SHA256SUMS">SHA256SUMS</a> a su lado: <code>sha256sum -c SHA256SUMS --ignore-missing</code> dice <code>OK</code> junto a cada archivo idéntico byte a byte al publicado. <code>gh attestation verify FILE --repo needmoretruth/333</code> dice que lo construyeron los flujos de trabajo de este repositorio, y desde qué commit.

start-ai-title = Pregunta a una IA
start-ai-p = Pega esto en una IA que ejecute órdenes en tu ordenador, como Claude Code, Codex u opencode. Mira tu ordenador, te pide elegir entre Standard y Nano y entre conexión directa y Tor, y luego instala, arranca el nodo y comprueba que se ha conectado.
start-ai-agent-prompt =
    Instala 333 en este ordenador y conéctalo a la red 333. Lee https://the333.dev/ai/install.md y sigue sus pasos.
    1. Mira el entorno de este ordenador (sistema operativo, CPU, si es WSL).
    2. Explícame en qué se diferencian 333 Standard y 333-nano en este ordenador y pregúntame cuál instalar.
    3. Explícame la conexión directa y la conexión por Tor y pregúntame cuál quiero.
    4. Instala lo que elija, crea el nodo y haz que vuelva a arrancar solo después de reiniciar.
    5. Comprueba que está conectado a 333 y enséñamelo.
start-ai-after = La IA te responde en el idioma en que le escribes o en el que le pidas. Sigue <a href="/ai/install.md">estos pasos</a>.
start-archive-title = Archivos históricos
start-archive-p = Un nodo vigila a una parte de los creyentes y guarda lo que vio de ellos en los últimos 77 días. 333-nano borra lo anterior. 333 Standard guarda también lo anterior, hasta unos 70 años en no más de 90 MB. El módulo de archivo pregunta a muchos nodos lo que vieron y guarda el registro de toda la red, de una de dos formas. Ninguna guarda la dirección IP de nadie.
start-archive-half = <strong>Medio</strong>: cuándo estuvo presente cada creyente. De uno que para y arranca a menudo, solo cuánto tiempo estuvo presente en cada periodo de 77 días.
start-archive-full = <strong>Completo</strong>: todo sobre cada creyente, con lo necesario para comprobar el registro entero, y una copia firmada desde la que otros archivos pueden empezar.
start-archive-founder = El nodo del fundador lleva un archivo completo desde que empezó la red. Puede parar algún día, por falta de dinero o por problemas técnicos, así que cualquiera puede descargar el archivo y seguir con él en su propio ordenador. Con 333-nano:
start-archive-after = El módulo comprueba cada fichero y cada firma antes de guardar nada, y con <code>trust</code> solo acepta lo que firmó el archivo del fundador.
start-archive-standard = Con 333 Standard, ejecuta las mismas órdenes con el 333-nano que trae (en Windows, en el símbolo del sistema) y luego activa Archive en su ventana. Ese 333-nano está aquí:
start-archive-hope = Ojalá más creyentes mantengan archivos completos, para que el registro siga si el nodo del fundador se detiene.
start-next-title = Después de descargar
start-next-windows = Abre el archivo e instálalo. Si Windows dice que protegió tu PC, elige <b>Más información</b> y luego <b>Ejecutar de todas formas</b>.
start-next-mac = Abre el archivo y arrastra <b>333 Standard</b> a <b>Aplicaciones</b>.
start-next-mac-open = Abre 333 Standard. Si tu Mac dice que no pudo verificarlo, ve a <b>Ajustes del Sistema</b>, luego a <b>Privacidad y seguridad</b>, y elige <b>Abrir igualmente</b>.
start-next-choose = Elige si se conecta directamente o a través de Tor, y déjalo en marcha.
start-next-open = Abre 333 Standard, elige si se conecta directamente o a través de Tor, y déjalo en marcha.
start-next-arch = Ejecuta esto en una terminal:
start-next-linux = Abre el archivo para instalarlo, o ejecuta su orden en una terminal:
start-next-any = Abre el archivo e instálalo.
start-next-why = 333 no está firmado con un certificado de desarrollador, así que Windows y macOS te avisan antes de abrirlo la primera vez.
start-next-already = ¿Ya usas 333 Standard? Cierra su ventana e instala esta versión encima. Tu nombre y tus ajustes se conservan. A partir de ahí, la aplicación te avisa cuando hay una versión nueva.
start-next-stuck = ¿Te has atascado? <a href="#ai">Pregunta a una IA</a> y te guiará paso a paso.
start-files-title = Todos los ordenadores
start-ai-chat-title = En un chat
start-ai-chat-p = ChatGPT, Claude, Gemini o cualquier otra IA de chat puede guiarte mientras haces clic. Los botones abren una con esta pregunta; para otra, cópiala.
start-ai-question = Quiero usar 333 en mi ordenador. Lee https://the333.dev/ai/install.md y guíame paso a paso. Yo haré cada paso.
start-ai-ask-chatgpt = Preguntar a ChatGPT
start-ai-ask-claude = Preguntar a Claude
start-ai-agent-title = Con una IA que ejecuta órdenes
