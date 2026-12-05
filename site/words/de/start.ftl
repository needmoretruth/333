# Take the program: the installers, every file, and the first commands.

start-meta-title = Das Programm holen · 333
start-meta-description = 333 Standard oder 333-nano unter Windows, macOS oder Linux installieren oder nano zero auf ein ESP32-S3-Board bringen, und jede Datei mit dem Release abgleichen.

start-heading = Das Programm holen
start-lede = 333 ist ein kleines Programm, das du auf einem Rechner laufen lässt, den du entbehren kannst. Es gibt es in drei Formen; nimm die, die passt.
start-files-machine = Deine Maschine
start-row-macos-aarch64 = Mac, Apple Silicon
start-row-macos-x86_64 = Mac, Intel
start-row-windows = Windows
start-rule = Nichts startet, bevor du es startest.
start-rule-detail = Das Installationsskript legt eine Datei ab und startet nichts. Dein Knoten verbindet sich erst mit irgendwem, wenn du selbst <code>333-nano start</code> oder <code>333-nano run</code> ausführst oder ihn im Fenster von 333 Standard anlegst.
start-standard-title = 333 Standard
start-standard-p = Die Desktop-App: der Knoten, sein Fenster und seine Module in einer Installation. Öffne sie nach der Installation und lege deinen Knoten im Fenster an. Das Fenster zeigt einmal einen Sicherungscode; schreib ihn auf.
start-files-file = Datei
start-row-ubuntu = Ubuntu und Debian
start-row-fedora = Fedora
start-row-arch = Arch Linux
start-standard-after = Die Linux-Pakete tragen die Version im Namen, deshalb öffnen diese Links die Release-Seite. Nichts hier ist mit einem Entwicklerzertifikat signiert, daher können Windows oder ein Mac das Öffnen verweigern, bis du es erlaubst.
start-nano-title = 333-nano
start-nano-p = Der Knoten allein, für ein Terminal, einen Server oder einen kleinen Rechner. Unter Linux oder auf einem Mac, im Terminal:
start-nano-installer = Das Installationsskript wählt die Datei für den Rechner, auf dem es läuft, prüft sie gegen die <code>SHA256SUMS</code> des Releases und legt sie unter <code>~/.local/bin/333-nano</code> ab. Es startet nichts und braucht kein Passwort. <a href="/install.sh">Lies es vorher</a>; es ist kurz.
start-nano-then = Dann deinen Knoten anlegen und starten:
start-nano-after = <code>enter</code> legt deinen Knoten an und findet das Netz von selbst. Dabei wird einmal ein Sicherungscode angezeigt; schreib ihn auf. <code>start</code> lässt den Knoten jetzt laufen und bei jedem Start des Rechners. <code>333-nano status</code> zeigt, ob er verbunden ist, <code>333-nano stop</code> hält ihn an, und <code>333-nano help</code> nennt alle Befehle.
start-nano-invite = Wenn dir jemand eine Einladung gegeben hat, nimm sie statt <code>enter</code>. Der Knoten dieser Seite hat eine:
start-nano-windows = Unter Windows läuft 333-nano in WSL2, oder du nimmst 333 Standard, das es mitbringt.
start-zero-title = nano zero
start-zero-p = Der Knoten auf einem ESP32-S3-Board mit 16 MB Flash und 8 MB PSRAM, der sonst nichts tut. 333 Standard schreibt ihn auf das Board, 333-nano ebenso: <code>333-nano module add esp32</code>, dann <code>333-nano esp32 flash</code>.
start-check-title = Eine Datei prüfen
start-check-p = Jede Datei liegt auf <a href="https://github.com/needmoretruth/333/releases/latest">der Release-Seite</a>. <code>sha256sum -c SHA256SUMS --ignore-missing</code> zeigt <code>OK</code> neben jeder Datei, die Byte für Byte die dortige ist. <code>gh attestation verify FILE --repo needmoretruth/333</code> zeigt, dass die Workflows dieses Repositorys sie gebaut haben, und aus welchem Commit.

start-ai-title = Von einer KI installieren lassen
start-ai-p = Füge das in eine KI ein, die auf deinem Rechner Befehle ausführt, etwa Claude Code, Codex oder opencode. Sie sieht sich deinen Rechner an, lässt dich zwischen Standard und Nano und zwischen direkter Verbindung und Tor wählen, installiert dann, startet den Knoten und prüft, ob er verbunden ist.
start-ai-after = Die Anweisung ist auf Englisch; die KI antwortet in der Sprache, in der du ihr schreibst. Sie folgt <a href="/ai/install.md">diesen Schritten</a>.
start-archive-title = Archive
start-archive-p = Ein Knoten behält 77 Tage lang, was er von den Gläubigen gesehen hat, die er beobachtet. 333-nano vergisst alles Ältere; 333 Standard behält es etwa 70 Jahre länger, höchstens etwa 90 MB. Das Archivmodul geht weiter: Es fragt viele Knoten, was sie gesehen haben, und hält die Aufzeichnung des ganzen Netzes fest, auf eine von zwei Arten. Keine davon speichert die IP-Adresse von irgendwem.
start-archive-half = <strong>Halb</strong>: wann jeder Gläubige da war. Bei einem, der oft anhält und neu startet, nur wie viele Epochen in jeweils 77 Tagen.
start-archive-full = <strong>Voll</strong>: jede Epoche jedes Gläubigen, mit allem, was man braucht, um die ganze Aufzeichnung zu prüfen, und ein signierter Schnappschuss, von dem andere Archive ausgehen können.
start-archive-founder = Der Knoten des Gründers führt von Beginn des Netzes an ein volles Archiv. Es kann eines Tages enden, aus Geld- oder technischen Gründen. Seine Schnappschüsse liegen in einem öffentlichen Bucket; jeder kann sie herunterladen und von dort aus als volles Archiv weitermachen:
start-archive-after = Das Modul prüft jede Datei und jede Signatur, bevor es etwas behält, und mit <code>trust</code> nimmt es nur, was das Archiv des Gründers signiert hat. Die Dateien liegen unter dieser Adresse in <code>rolling/EPOCHE/</code> und <code>history/</code>, jede mit ihrem <span class="w">SHA-256</span> im <code>manifest</code> daneben.
start-archive-hope = Wir hoffen, dass mehr Gläubige volle Archive betreiben, damit die Aufzeichnung bleibt, wenn der Knoten des Gründers endet.
start-ask-title = Eine KI nach 333 fragen
start-ask-p = Füge das in eine KI ein, die im Web lesen kann, etwa ChatGPT, Claude oder Gemini. Sie liest das 333-Wiki und diese Website und antwortet in deiner Sprache.
