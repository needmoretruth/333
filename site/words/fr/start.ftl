# Take the program: the installers, every file, and the first commands.

start-meta-title = Prendre le programme · 333
start-meta-description = Installer 333 Standard ou 333-nano sous Windows, macOS ou Linux, ou mettre nano zero sur une carte ESP32-S3, et vérifier chaque fichier avec la version publiée.

start-heading = Prendre le programme
start-lede = 333 est un petit programme que vous laissez tourner sur un ordinateur dont vous pouvez vous passer. Il existe sous trois formes ; prenez celle qui vous convient.
start-files-machine = Votre machine
start-row-macos-aarch64 = Mac, Apple silicon
start-row-macos-x86_64 = Mac, Intel
start-row-windows = Windows
start-rule = Rien ne démarre avant que vous ne le démarriez.
start-rule-detail = Le script d’installation place un fichier et ne lance rien. Votre nœud se connecte à quelqu’un pour la première fois quand vous lancez vous-même <code>333-nano start</code> ou <code>333-nano run</code>, ou que vous le créez dans la fenêtre de 333 Standard.
start-standard-title = 333 Standard
start-standard-p = L’application de bureau : le nœud, sa fenêtre et ses modules en une seule installation. Ouvrez-la une fois installée et créez votre nœud dans sa fenêtre. La fenêtre affiche une fois une chaîne de secours ; notez-la.
start-files-file = Fichier
start-row-ubuntu = Ubuntu et Debian
start-row-fedora = Fedora
start-row-arch = Arch Linux
start-standard-after = Les paquets Linux portent la version dans leur nom, donc ces liens ouvrent la page des versions. Rien ici n’est signé par un certificat de développeur, donc Windows ou un Mac peut refuser d’ouvrir un fichier tant que vous ne l’avez pas autorisé.
start-nano-title = 333-nano
start-nano-p = Le nœud seul, pour un terminal, un serveur ou une petite machine. Sous Linux ou sur un Mac, dans un terminal :
start-nano-installer = Le script d’installation choisit le fichier pour la machine où il tourne, le vérifie avec le <code>SHA256SUMS</code> de la version et le place dans <code>~/.local/bin/333-nano</code>. Il ne lance rien et ne demande aucun mot de passe. <a href="/install.sh">Lisez-le d’abord</a> ; il est court.
start-nano-then = Ensuite, créez votre nœud et lancez-le :
start-nano-after = <code>enter</code> crée votre nœud et trouve le réseau tout seul, et affiche une fois une chaîne de secours ; notez-la. <code>start</code> lance le nœud maintenant et à chaque démarrage de l’ordinateur. <code>333-nano status</code> indique s’il est connecté, <code>333-nano stop</code> l’arrête et <code>333-nano help</code> liste toutes les commandes.
start-nano-invite = Si quelqu’un vous a donné une invitation, utilisez-la à la place de <code>enter</code>. Le nœud de ce site en a une :
start-nano-windows = Sous Windows, lancez 333-nano dans WSL2, ou prenez 333 Standard, qui le contient.
start-zero-title = nano zero
start-zero-p = Le nœud sur une carte ESP32-S3 avec 16 Mo de flash et 8 Mo de PSRAM, qui ne fait rien d’autre. 333 Standard l’écrit sur la carte, et 333-nano aussi : <code>333-nano module add esp32</code>, puis <code>333-nano esp32 flash</code>.
start-check-title = Vérifier un fichier
start-check-p = Chaque fichier est sur <a href="https://github.com/needmoretruth/333/releases/latest">la page des versions</a>. <code>sha256sum -c SHA256SUMS --ignore-missing</code> affiche <code>OK</code> à côté de chaque fichier identique octet pour octet à celui de là-bas. <code>gh attestation verify FILE --repo needmoretruth/333</code> indique que les workflows de ce dépôt l’ont construit, et à partir de quel commit.

start-ai-title = Le faire installer par une IA
start-ai-p = Collez ceci dans une IA qui exécute des commandes sur votre ordinateur, comme Claude Code, Codex ou opencode. Elle examine votre ordinateur, vous fait choisir entre Standard et Nano et entre une connexion directe et Tor, puis installe, démarre le nœud et vérifie qu’il est connecté.
start-ai-after = Les consignes sont en anglais ; l’IA vous répond dans la langue où vous lui écrivez. Elle suit <a href="/ai/install.md">ces étapes</a>.
start-archive-title = Archives
start-archive-p = Un nœud garde pendant 77 jours ce qu’il a vu des croyants qu’il surveille. 333-nano oublie ce qui est plus ancien ; 333 Standard le garde encore environ 70 ans, au plus environ 90 Mo. Le module d’archive va plus loin : il demande à de nombreux nœuds ce qu’ils ont vu et garde la trace du réseau entier, de l’une de deux façons. Aucune ne garde l’adresse IP de qui que ce soit.
start-archive-half = <strong>Demi-archive</strong> : quand chaque croyant était présent. Pour un croyant qui s’arrête et redémarre souvent, seulement combien d’époques sur chaque période de 77 jours.
start-archive-full = <strong>Archive complète</strong> : chaque époque de chaque croyant, avec tout ce qu’il faut pour vérifier la trace entière, et un instantané signé dont d’autres archives peuvent partir.
start-archive-founder = Le nœud du fondateur tient une archive complète depuis le début du réseau. Elle pourra s’arrêter un jour, faute d’argent ou pour des raisons techniques. Ses instantanés sont dans un bucket public, et chacun peut les télécharger et continuer à partir de là comme archive complète :
start-archive-after = Le module vérifie chaque fichier et chaque signature avant de garder quoi que ce soit, et avec <code>trust</code> il ne prend que ce que l’archive du fondateur a signé. Les fichiers sont à cette adresse sous <code>rolling/ÉPOQUE/</code> et <code>history/</code>, chacun avec son <span class="w">SHA-256</span> dans le <code>manifest</code> voisin.
start-archive-hope = Nous espérons que davantage de croyants tiendront des archives complètes, pour que la trace demeure si le nœud du fondateur s’arrête.
start-ask-title = Demander à une IA ce qu’est 333
start-ask-p = Collez ceci dans une IA qui peut lire le web, comme ChatGPT, Claude ou Gemini. Elle lit le wiki de 333 et ce site, et vous répond dans votre langue.
