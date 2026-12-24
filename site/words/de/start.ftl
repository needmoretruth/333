# Take the program: the installers, every file, and the first commands.

start-meta-title = Das Programm holen · 333
start-meta-description = Lade 333 Standard für Windows, macOS oder Linux herunter, nutze 333-nano im Terminal oder spiele nano zero auf ein ESP32-S3-Board. Eine KI kann dich Schritt für Schritt begleiten.

start-heading = Das Programm holen
start-lede = 333 ist ein kleines Programm, das du auf einem Rechner laufen lässt, den du entbehren kannst. Die meisten nehmen 333 Standard, die Desktop-App.
start-tab = Du kannst es erst ohne Installation ausprobieren.
start-row-macos-aarch64 = Mac mit Apple Silicon
start-row-macos-x86_64 = Mac mit Intel-Chip
start-row-windows = Windows
start-rule = Nichts startet, bevor du es startest.
start-rule-detail = Das Installationsskript legt eine Datei ab und startet nichts. Dein Knoten verbindet sich erst mit irgendwem, wenn du selbst <code>333-nano start</code> oder <code>333-nano run</code> ausführst oder in 333 Standard wählst, wie er sich verbindet.
start-row-ubuntu = Ubuntu und Debian
start-row-fedora = Fedora
start-row-arch = Arch Linux
start-nano-title = 333-nano
start-nano-p = Der Knoten allein, für ein Terminal, einen Server oder einen kleinen Rechner. Unter Linux oder auf einem Mac, im Terminal:
start-nano-installer = Das Installationsskript wählt die Datei für den Rechner, auf dem es läuft, prüft sie gegen die <code>SHA256SUMS</code> des Releases und legt sie unter <code>~/.local/bin/333-nano</code> ab. Es startet nichts und braucht kein Passwort. <a href="/install.sh">Lies es vorher</a>; es ist kurz.
start-nano-then = Dann deinen Knoten anlegen und starten:
start-nano-after = <code>enter</code> legt deinen Knoten an und findet das Netz von selbst. Dabei wird ein Sicherungscode angezeigt, der deinen Namen zurückbringt, wenn du diesen Rechner verlierst; bewahr ihn auch woanders auf. <code>333-nano backup</code> zeigt ihn wieder. <code>start</code> lässt den Knoten jetzt laufen und bei jedem Start des Rechners. <code>333-nano status</code> zeigt, ob er verbunden ist, <code>333-nano stop</code> hält ihn an, und <code>333-nano help</code> nennt alle Befehle.
start-nano-invite = Wenn dir jemand eine Einladung gegeben hat, nimm sie statt <code>enter</code>. Der Knoten dieser Seite hat eine:
start-nano-windows = Unter Windows läuft 333-nano in WSL2, oder du nimmst 333 Standard, das es mitbringt.
start-zero-title = nano zero
start-zero-p = Der Knoten auf einem ESP32-S3-Board mit 16 MB Flash und 8 MB PSRAM, der sonst nichts tut. 333 Standard schreibt ihn auf das Board, 333-nano ebenso: <code>333-nano module add esp32</code>, dann <code>333-nano esp32 flash</code>.
start-check-p = Um eine Datei zu prüfen, lade <a href="https://github.com/needmoretruth/333/releases/latest/download/SHA256SUMS">SHA256SUMS</a> daneben herunter: <code>sha256sum -c SHA256SUMS --ignore-missing</code> sagt <code>OK</code> neben jeder Datei, die Byte für Byte die veröffentlichte ist. <code>gh attestation verify FILE --repo needmoretruth/333</code> sagt, dass die Workflows dieses Repositorys sie gebaut haben, und aus welchem Commit.

start-ai-title = Eine KI fragen
start-ai-p = Füge das in eine KI ein, die auf deinem Rechner Befehle ausführt, etwa Claude Code, Codex oder opencode. Sie sieht sich deinen Rechner an, lässt dich zwischen Standard und Nano und zwischen direkter Verbindung und Tor wählen, installiert dann, startet den Knoten und prüft, ob er verbunden ist.
start-ai-agent-prompt =
    Installiere 333 auf diesem Rechner und verbinde ihn mit dem 333-Netz. Lies https://the333.dev/ai/install.md und folge der Anleitung.
    1. Sieh dir die Umgebung dieses Rechners an (Betriebssystem, CPU, ob es WSL ist).
    2. Erkläre, wie sich 333 Standard und 333-nano auf diesem Rechner unterscheiden, und frag mich, was du installieren sollst.
    3. Erkläre die direkte Verbindung und die Verbindung über Tor und frag mich, welche ich will.
    4. Installiere, was ich gewählt habe, lege den Knoten an und sorg dafür, dass er nach einem Neustart von selbst wieder läuft.
    5. Prüfe, ob er mit 333 verbunden ist, und zeig es mir.
start-ai-after = Die KI antwortet in der Sprache, in der du ihr schreibst, oder in der, die du dir wünschst. Sie folgt <a href="/ai/install.md">diesen Schritten</a>.
start-archive-title = Archive
start-archive-p = Ein Knoten beobachtet einen Teil der Gläubigen und hält fest, was er in den letzten 77 Tagen von ihnen gesehen hat. 333-nano löscht alles Ältere. 333 Standard behält auch Älteres, bis zu etwa 70 Jahre in höchstens 90 MB. Das Archivmodul fragt viele Knoten, was sie gesehen haben, und hält die Aufzeichnung des ganzen Netzes fest, auf eine von zwei Arten. Keine davon speichert die IP-Adresse von irgendwem.
start-archive-half = <strong>Halb</strong>: wann jeder Gläubige da war. Bei einem, der oft anhält und neu startet, nur wie lange er in jeweils 77 Tagen da war.
start-archive-full = <strong>Voll</strong>: alles über jeden Gläubigen, mit allem, was man braucht, um die ganze Aufzeichnung zu prüfen, und eine signierte Kopie, von der andere Archive ausgehen können.
start-archive-founder = Der Knoten des Gründers führt seit Beginn des Netzes ein volles Archiv. Es kann eines Tages enden, aus Geldmangel oder aus technischen Gründen; deshalb kann jeder das Archiv herunterladen und auf seinem eigenen Rechner weiterführen. Mit 333-nano:
start-archive-after = Das Modul prüft jede Datei und jede Signatur, bevor es etwas behält, und mit <code>trust</code> nimmt es nur, was das Archiv des Gründers signiert hat.
start-archive-standard = Mit 333 Standard führst du dieselben Befehle mit dem 333-nano aus, das dabei ist (unter Windows in der Eingabeaufforderung), und schaltest dann im Fenster Archive ein. Dieses 333-nano liegt hier:
start-archive-hope = Wir hoffen, dass mehr Gläubige volle Archive betreiben, damit die Aufzeichnung bleibt, wenn der Knoten des Gründers endet.
start-next-title = Nach dem Download
start-next-windows = Öffne die Datei und installiere sie. Wenn Windows sagt, es habe den PC geschützt, wähle <b>Weitere Informationen</b> und dann <b>Trotzdem ausführen</b>.
start-next-mac = Öffne die Datei und zieh <b>333 Standard</b> in <b>Programme</b>.
start-next-mac-open = Öffne 333 Standard. Wenn dein Mac sagt, er könne es nicht überprüfen, geh zu <b>Systemeinstellungen</b>, dann <b>Datenschutz &amp; Sicherheit</b>, und wähle <b>Dennoch öffnen</b>.
start-next-choose = Wähle, ob es sich direkt oder über Tor verbindet, und lass es laufen.
start-next-open = Öffne 333 Standard, wähle, ob es sich direkt oder über Tor verbindet, und lass es laufen.
start-next-arch = Führe das im Terminal aus:
start-next-linux = Öffne die Datei, um sie zu installieren, oder führe ihren Befehl im Terminal aus:
start-next-any = Öffne die Datei und installiere sie.
start-next-why = 333 ist nicht mit einem Entwicklerzertifikat signiert, deshalb warnen Windows und macOS dich vor dem ersten Öffnen.
start-next-already = Nutzt du 333 Standard schon? Schließ das Fenster und installiere diese Version darüber. Dein Name und deine Einstellungen bleiben. Danach sagt dir die App selbst, wenn es eine neue Version gibt.
start-next-stuck = Kommst du nicht weiter? <a href="#ai">Frag eine KI</a>, sie führt dich Schritt für Schritt.
start-files-title = Alle Rechner
start-ai-chat-title = Im Chat
start-ai-chat-p = ChatGPT, Claude, Gemini oder eine andere Chat-KI kann dich begleiten, während du klickst. Die Knöpfe öffnen eine mit dieser Frage; für eine andere kopiere sie.
start-ai-question = Ich möchte 333 auf meinem Rechner laufen lassen. Lies https://the333.dev/ai/install.md und führe mich Schritt für Schritt hindurch. Jeden Schritt mache ich selbst.
start-ai-ask-chatgpt = ChatGPT fragen
start-ai-ask-claude = Claude fragen
start-ai-agent-title = Mit einer KI, die Befehle ausführt
