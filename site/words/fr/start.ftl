# Take the program: the installers, every file, and the first commands.

start-meta-title = Prendre le programme · 333
start-meta-description = Téléchargez 333 Standard pour Windows, macOS ou Linux, lancez 333-nano dans un terminal, ou mettez nano zero sur une carte ESP32-S3. Une IA peut vous guider pas à pas.

start-heading = Prendre le programme
start-lede = 333 est un petit programme que vous laissez tourner sur un ordinateur dont vous pouvez vous passer. La plupart des gens prennent 333 Standard, l’application de bureau.
start-tab = Vous pouvez d’abord l’essayer sans rien installer.
start-row-macos-aarch64 = Mac avec puce Apple
start-row-macos-x86_64 = Mac avec puce Intel
start-row-windows = Windows
start-rule = Rien ne démarre avant que vous ne le démarriez.
start-rule-detail = Le script d’installation place un fichier et ne lance rien. Votre nœud se connecte à quelqu’un pour la première fois quand vous lancez vous-même <code>333-nano start</code> ou <code>333-nano run</code>, ou que vous choisissez comment il se connecte dans 333 Standard.
start-row-ubuntu = Ubuntu et Debian
start-row-fedora = Fedora
start-row-arch = Arch Linux
start-nano-title = 333-nano
start-nano-p = Le nœud seul, pour un terminal, un serveur ou une petite machine. Sous Linux ou sur un Mac, dans un terminal :
start-nano-installer = Le script d’installation choisit le fichier pour la machine où il tourne, le vérifie avec le <code>SHA256SUMS</code> de la version et le place dans <code>~/.local/bin/333-nano</code>. Il ne lance rien et ne demande aucun mot de passe. <a href="/install.sh">Lisez-le d’abord</a> ; il est court.
start-nano-then = Ensuite, créez votre nœud et lancez-le :
start-nano-after = <code>enter</code> crée votre nœud et trouve le réseau tout seul, et affiche une chaîne de secours, qui rend votre nom si vous perdez cet ordinateur ; gardez-en une copie ailleurs. <code>333-nano backup</code> la montre de nouveau. <code>start</code> lance le nœud maintenant et à chaque démarrage de l’ordinateur. <code>333-nano status</code> indique s’il est connecté, <code>333-nano stop</code> l’arrête et <code>333-nano help</code> liste toutes les commandes.
start-nano-invite = Si quelqu’un vous a donné une invitation, utilisez-la à la place de <code>enter</code>. Le nœud de ce site en a une :
start-nano-windows = Sous Windows, lancez 333-nano dans WSL2, ou prenez 333 Standard, qui le contient.
start-zero-title = nano zero
start-zero-p = Le nœud sur une carte ESP32-S3 avec 16 Mo de flash et 8 Mo de PSRAM, qui ne fait rien d’autre. 333 Standard l’écrit sur la carte, et 333-nano aussi : <code>333-nano module add esp32</code>, puis <code>333-nano esp32 flash</code>.
start-check-p = Pour vérifier un fichier, téléchargez <a href="https://github.com/needmoretruth/333/releases/latest/download/SHA256SUMS">SHA256SUMS</a> à côté : <code>sha256sum -c SHA256SUMS --ignore-missing</code> affiche <code>OK</code> à côté de chaque fichier identique octet pour octet à celui publié. <code>gh attestation verify FILE --repo needmoretruth/333</code> indique que les workflows de ce dépôt l’ont construit, et depuis quel commit.

start-ai-title = Demander à une IA
start-ai-p = Collez ceci dans une IA qui exécute des commandes sur votre ordinateur, comme Claude Code, Codex ou opencode. Elle examine votre ordinateur, vous fait choisir entre Standard et Nano et entre une connexion directe et Tor, puis installe, démarre le nœud et vérifie qu’il est connecté.
start-ai-agent-prompt =
    Installe 333 sur cet ordinateur et connecte-le au réseau 333. Lis https://the333.dev/ai/install.md et suis-le.
    1. Regarde l’environnement de cet ordinateur (système d’exploitation, processeur, s’il s’agit de WSL).
    2. Explique-moi ce qui distingue 333 Standard et 333-nano sur cet ordinateur, puis demande-moi lequel installer.
    3. Explique-moi la connexion directe et la connexion par Tor, puis demande-moi laquelle je veux.
    4. Installe ce que j’ai choisi, crée le nœud et fais en sorte qu’il redémarre tout seul après un redémarrage.
    5. Vérifie qu’il est connecté à 333 et montre-le-moi.
start-ai-after = L’IA vous répond dans la langue où vous lui écrivez, ou dans celle que vous demandez. Elle suit <a href="/ai/install.md">ces étapes</a>.
start-archive-title = Archives
start-archive-p = Un nœud surveille une partie des croyants et garde ce qu’il a vu d’eux pendant les 77 derniers jours. 333-nano efface ce qui est plus ancien. 333 Standard garde aussi l’ancien, jusqu’à environ 70 ans en 90 Mo au plus. Le module d’archive demande à de nombreux nœuds ce qu’ils ont vu et garde la trace du réseau entier, de l’une de deux façons. Aucune ne garde l’adresse IP de qui que ce soit.
start-archive-half = <strong>Demi-archive</strong> : quand chaque croyant était présent. Pour un croyant qui s’arrête et redémarre souvent, seulement combien de temps il a été présent sur chaque période de 77 jours.
start-archive-full = <strong>Archive complète</strong> : tout sur chaque croyant, avec ce qu’il faut pour vérifier la trace entière, et une copie signée dont d’autres archives peuvent partir.
start-archive-founder = Le nœud du fondateur tient une archive complète depuis le début du réseau. Elle pourra s’arrêter un jour, faute d’argent ou pour des raisons techniques ; chacun peut donc la télécharger et la poursuivre sur son propre ordinateur. Avec 333-nano :
start-archive-after = Le module vérifie chaque fichier et chaque signature avant de garder quoi que ce soit, et avec <code>trust</code> il ne prend que ce que l’archive du fondateur a signé.
start-archive-standard = Avec 333 Standard, lancez les mêmes commandes avec le 333-nano qui l’accompagne (sous Windows, dans l’invite de commandes), puis activez Archive dans sa fenêtre. Ce 333-nano se trouve ici :
start-archive-hope = Nous espérons que davantage de croyants tiendront des archives complètes, pour que la trace demeure si le nœud du fondateur s’arrête.
start-next-title = Après le téléchargement
start-next-windows = Ouvrez le fichier et installez-le. Si Windows dit qu’il a protégé votre ordinateur, choisissez <b>Informations complémentaires</b>, puis <b>Exécuter quand même</b>.
start-next-mac = Ouvrez le fichier et faites glisser <b>333 Standard</b> dans <b>Applications</b>.
start-next-mac-open = Ouvrez 333 Standard. Si votre Mac dit qu’il n’a pas pu le vérifier, allez dans <b>Réglages Système</b>, puis <b>Confidentialité et sécurité</b>, et choisissez <b>Ouvrir quand même</b>.
start-next-choose = Choisissez s’il se connecte directement ou par Tor, puis laissez-le tourner.
start-next-open = Ouvrez 333 Standard, choisissez s’il se connecte directement ou par Tor, puis laissez-le tourner.
start-next-arch = Lancez ceci dans un terminal :
start-next-linux = Ouvrez le fichier pour l’installer, ou lancez sa commande dans un terminal :
start-next-any = Ouvrez le fichier et installez-le.
start-next-why = 333 n’est pas signé par un certificat de développeur : Windows et macOS vous avertissent avant la première ouverture.
start-next-already = Vous utilisez déjà 333 Standard ? Fermez sa fenêtre et installez cette version par-dessus. Votre nom et vos réglages restent. Ensuite, l’application vous prévient quand une nouvelle version sort.
start-next-stuck = Bloqué ? <a href="#ai">Demandez à une IA</a> de vous guider pas à pas.
start-files-title = Tous les ordinateurs
start-ai-chat-title = Dans une discussion
start-ai-chat-p = ChatGPT, Claude, Gemini ou une autre IA de discussion peut vous guider pendant que vous cliquez. Les boutons en ouvrent une avec cette question ; pour une autre, copiez-la.
start-ai-question = Je veux faire tourner 333 sur mon ordinateur. Lis https://the333.dev/ai/install.md et guide-moi une étape à la fois. Je ferai chaque étape moi-même.
start-ai-ask-chatgpt = Demander à ChatGPT
start-ai-ask-claude = Demander à Claude
start-ai-agent-title = Avec une IA qui exécute des commandes
