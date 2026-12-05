# Take the program: the installers, every file, and the first commands.

start-meta-title = Akiri la programon · 333
start-meta-description = Instali 333 Standard aŭ 333-nano ĉe Windows, macOS aŭ Linukso, aŭ meti nano zero sur ESP32-S3-platon, kaj kontroli ĉiun dosieron kontraŭ la eldono.

start-heading = Akiri la programon
start-lede = 333 estas malgranda programo, kiun vi lasas funkcii en komputilo, kiun vi povas fordoni. Ĝi venas en tri formoj; prenu la taŭgan. Se instali estas malfacile, <a href="#ai">lasu AI fari ĝin</a>.
start-files-machine = Via maŝino
start-row-macos-aarch64 = Mac, Apple Silicon
start-row-macos-x86_64 = Mac, Intel
start-row-windows = Vindozo
start-rule = Nenio komenciĝas, antaŭ ol vi komencas ĝin.
start-rule-detail = La instalilo metas unu dosieron kaj funkciigas nenion. Via nodo unuafoje konektiĝas al iu, kiam vi mem rulas <code>333-nano start</code> aŭ <code>333-nano run</code>, aŭ kreas ĝin en la fenestro de 333 Standard.
start-standard-title = 333 Standard
start-standard-p = La labortabla aplikaĵo: la nodo, ĝia fenestro kaj ĝiaj moduloj en unu instalo. Malfermu ĝin post la instalo kaj kreu vian nodon en ĝia fenestro. La fenestro unufoje montras sekurkopian ĉenon; notu ĝin.
start-files-file = Dosiero
start-row-ubuntu = Ubuntu kaj Debian
start-row-fedora = Fedora
start-row-arch = Arch Linux
start-standard-after = La Linuksaj pakaĵoj portas la version en sia nomo, do tiuj ligiloj malfermas la paĝon de eldonoj. Nenio ĉi tie estas subskribita per programista atestilo, do Windows aŭ Mac eble rifuzos malfermi dosieron, ĝis vi permesos ĝin.
start-nano-title = 333-nano
start-nano-p = La nodo sola, por terminalo, servilo aŭ malgranda maŝino. Ĉe Linukso aŭ Mac, en terminalo:
start-nano-installer = La instalilo elektas la dosieron por la maŝino, en kiu ĝi funkcias, kontrolas ĝin kontraŭ la <code>SHA256SUMS</code> de la eldono kaj metas ĝin ĉe <code>~/.local/bin/333-nano</code>. Ĝi startigas nenion kaj bezonas neniun pasvorton. <a href="/install.sh">Legu ĝin unue</a>; ĝi estas mallonga.
start-nano-then = Poste kreu vian nodon kaj startigu ĝin:
start-nano-after = <code>enter</code> kreas vian nodon kaj mem trovas la reton, kaj unufoje montras sekurkopian ĉenon; notu ĝin. <code>start</code> funkciigas la nodon nun kaj ĉiufoje, kiam la komputilo startas. <code>333-nano status</code> montras, ĉu ĝi estas konektita, <code>333-nano stop</code> haltigas ĝin, kaj <code>333-nano help</code> listigas ĉiujn komandojn.
start-nano-invite = Se iu donis al vi inviton, uzu ĝin anstataŭ <code>enter</code>. La nodo de ĉi tiu retejo havas unu:
start-nano-windows = Ĉe Windows, funkciigu 333-nano en WSL2, aŭ prenu 333 Standard, kiu enhavas ĝin.
start-zero-title = nano zero
start-zero-p = La nodo sur ESP32-S3-plato kun 16 MB da fulmmemoro kaj 8 MB da PSRAM, faranta nenion alian. 333 Standard skribas ĝin sur la platon, kaj ankaŭ 333-nano: <code>333-nano module add esp32</code>, poste <code>333-nano esp32 flash</code>.
start-check-title = Kontroli dosieron
start-check-p = Ĉiu dosiero estas ĉe <a href="https://github.com/needmoretruth/333/releases/latest">la paĝo de eldonoj</a>. <code>sha256sum -c SHA256SUMS --ignore-missing</code> diras <code>OK</code> apud ĉiu dosiero, kiu estas bajto post bajto tiu tie. <code>gh attestation verify FILE --repo needmoretruth/333</code> diras, ke la laborfluoj de ĉi tiu deponejo konstruis ĝin, kaj el kiu enmeto.

start-ai-title = Lasu AI instali ĝin
start-ai-p = Algluu ĉi tion en AI, kiu rulas komandojn en via komputilo, ekzemple Claude Code, Codex aŭ opencode. Ĝi rigardas vian komputilon, petas vin elekti inter Standard kaj Nano kaj inter rekta konekto kaj Tor, poste instalas, startigas la nodon kaj kontrolas, ke ĝi konektiĝis.
start-ai-after = La instrukcio estas angla; la AI respondas en la lingvo, en kiu vi skribas al ĝi, aŭ en tiu, kiun vi petas. Ĝi sekvas <a href="/ai/install.md">ĉi tiujn paŝojn</a>.
start-archive-title = Arkivoj
start-archive-p = Nodo observas parton de la kredantoj kaj tenas, kion ĝi vidis pri ili dum la lastaj 77 tagoj. 333-nano forigas ĉion pli malnovan. 333 Standard tenas ankaŭ la pli malnovan, ĝis ĉirkaŭ 70 jaroj en ne pli ol 90 MB. La arkiva modulo demandas multajn nodojn, kion ili vidis, kaj tenas la registron de la tuta reto, laŭ unu el du manieroj. Neniu el ili tenas ies IP-adreson.
start-archive-half = <strong>Duona</strong>: kiam ĉiu kredanto ĉeestis. Por kredanto, kiu ofte haltas kaj rekomencas, nur kiom longe ĝi ĉeestis en ĉiuj 77 tagoj.
start-archive-full = <strong>Plena</strong>: ĉio pri ĉiu kredanto, kun ĉio necesa por kontroli la tutan registron, kaj subskribita kopio, de kiu aliaj arkivoj povas komenci.
start-archive-founder = La nodo de la fondinto tenas plenan arkivon ekde la komenco de la reto. Ĝi eble haltos iam, pro manko de mono aŭ pro teknikaj kialoj, do ĉiu povas elŝuti la arkivon kaj daŭrigi ĝin en sia propra komputilo. Per 333-nano:
start-archive-after = La modulo kontrolas ĉiun dosieron kaj subskribon, antaŭ ol ĝi tenas ion, kaj kun <code>trust</code> ĝi prenas nur tion, kion subskribis la arkivo de la fondinto.
start-archive-standard = Kun 333 Standard, rulu la samajn komandojn per la 333-nano, kiu venis kun ĝi (en Windows, en la komandlinia fenestro), kaj poste ŝaltu Archive en ĝia fenestro. Tiu 333-nano troviĝas ĉi tie:
start-archive-hope = Ni esperas, ke pli da kredantoj rulos plenajn arkivojn, por ke la registro restu, se la nodo de la fondinto haltos.
