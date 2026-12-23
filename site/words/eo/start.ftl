# Take the program: the installers, every file, and the first commands.

start-meta-title = Akiri la programon · 333
start-meta-description = Elŝutu 333 Standard por Windows, macOS aŭ Linukso, rulu 333-nano en terminalo, aŭ metu nano zero sur ESP32-S3-platon. AI povas gvidi vin paŝon post paŝo.

start-heading = Akiri la programon
start-lede = 333 estas malgranda programo, kiun vi lasas funkcii en komputilo, kiun vi povas fordoni. Plej multaj prenas 333 Standard, la labortablan aplikaĵon.
start-tab = Vi povas unue provi ĝin sen ion instali.
start-row-macos-aarch64 = Mac kun Apple Silicon
start-row-macos-x86_64 = Mac kun Intel-ĉipo
start-row-windows = Vindozo
start-rule = Nenio komenciĝas, antaŭ ol vi komencas ĝin.
start-rule-detail = La instalilo metas unu dosieron kaj funkciigas nenion. Via nodo unuafoje konektiĝas al iu, kiam vi mem rulas <code>333-nano start</code> aŭ <code>333-nano run</code>, aŭ elektas en 333 Standard, kiel ĝi konektiĝas.
start-row-ubuntu = Ubuntu kaj Debian
start-row-fedora = Fedora
start-row-arch = Arch Linux
start-nano-title = 333-nano
start-nano-p = La nodo sola, por terminalo, servilo aŭ malgranda maŝino. Ĉe Linukso aŭ Mac, en terminalo:
start-nano-installer = La instalilo elektas la dosieron por la maŝino, en kiu ĝi funkcias, kontrolas ĝin kontraŭ la <code>SHA256SUMS</code> de la eldono kaj metas ĝin ĉe <code>~/.local/bin/333-nano</code>. Ĝi startigas nenion kaj bezonas neniun pasvorton. <a href="/install.sh">Legu ĝin unue</a>; ĝi estas mallonga.
start-nano-then = Poste kreu vian nodon kaj startigu ĝin:
start-nano-after = <code>enter</code> kreas vian nodon kaj mem trovas la reton, kaj montras sekurkopian ĉenon, kiu redonas vian nomon, se vi perdas ĉi tiun komputilon; konservu kopion ankaŭ aliloke. <code>333-nano backup</code> montras ĝin denove. <code>start</code> funkciigas la nodon nun kaj ĉiufoje, kiam la komputilo startas. <code>333-nano status</code> montras, ĉu ĝi estas konektita, <code>333-nano stop</code> haltigas ĝin, kaj <code>333-nano help</code> listigas ĉiujn komandojn.
start-nano-invite = Se iu donis al vi inviton, uzu ĝin anstataŭ <code>enter</code>. La nodo de ĉi tiu retejo havas unu:
start-nano-windows = Ĉe Windows, funkciigu 333-nano en WSL2, aŭ prenu 333 Standard, kiu enhavas ĝin.
start-zero-title = nano zero
start-zero-p = La nodo sur ESP32-S3-plato kun 16 MB da fulmmemoro kaj 8 MB da PSRAM, faranta nenion alian. 333 Standard skribas ĝin sur la platon, kaj ankaŭ 333-nano: <code>333-nano module add esp32</code>, poste <code>333-nano esp32 flash</code>.
start-check-p = Por kontroli dosieron, elŝutu <a href="https://github.com/needmoretruth/333/releases/latest/download/SHA256SUMS">SHA256SUMS</a> apud ĝi: <code>sha256sum -c SHA256SUMS --ignore-missing</code> diras <code>OK</code> apud ĉiu dosiero, kiu estas bajto post bajto la eldonita. <code>gh attestation verify FILE --repo needmoretruth/333</code> diras, ke la laborfluoj de ĉi tiu deponejo konstruis ĝin, kaj el kiu enmetaĵo.

start-ai-title = Demandu AI
start-ai-p = Algluu ĉi tion en AI, kiu rulas komandojn en via komputilo, ekzemple Claude Code, Codex aŭ opencode. Ĝi rigardas vian komputilon, petas vin elekti inter Standard kaj Nano kaj inter rekta konekto kaj Tor, poste instalas, startigas la nodon kaj kontrolas, ke ĝi konektiĝis.
start-ai-agent-prompt =
    Instalu 333 en ĉi tiu komputilo kaj konektu ĝin al la reto 333. Legu https://the333.dev/ai/install.md kaj sekvu ĝin.
    1. Rigardu la medion de ĉi tiu komputilo (operaciumo, procesoro, ĉu ĝi estas WSL).
    2. Klarigu, kiel 333 Standard kaj 333-nano malsamas en ĉi tiu komputilo, kaj demandu min, kiun instali.
    3. Klarigu rektan konekton kaj konekton per Tor, kaj demandu min, kiun mi volas.
    4. Instalu tion, kion mi elektis, kreu la nodon kaj igu ĝin mem startiĝi denove post restartigo.
    5. Kontrolu, ke ĝi estas konektita al 333, kaj montru tion al mi.
start-ai-after = La AI respondas en la lingvo, en kiu vi skribas al ĝi, aŭ en tiu, kiun vi petas. Ĝi sekvas <a href="/ai/install.md">ĉi tiujn paŝojn</a>.
start-archive-title = Arkivoj
start-archive-p = Nodo observas parton de la kredantoj kaj tenas, kion ĝi vidis pri ili dum la lastaj 77 tagoj. 333-nano forigas ĉion pli malnovan. 333 Standard tenas ankaŭ la pli malnovan, ĝis ĉirkaŭ 70 jaroj en ne pli ol 90 MB. La arkiva modulo demandas multajn nodojn, kion ili vidis, kaj tenas la registron de la tuta reto, laŭ unu el du manieroj. Neniu el ili tenas ies IP-adreson.
start-archive-half = <strong>Duona</strong>: kiam ĉiu kredanto ĉeestis. Por kredanto, kiu ofte haltas kaj rekomencas, nur kiom longe ĝi ĉeestis en ĉiuj 77 tagoj.
start-archive-full = <strong>Plena</strong>: ĉio pri ĉiu kredanto, kun ĉio necesa por kontroli la tutan registron, kaj subskribita kopio, de kiu aliaj arkivoj povas komenci.
start-archive-founder = La nodo de la fondinto tenas plenan arkivon ekde la komenco de la reto. Ĝi eble haltos iam, pro manko de mono aŭ pro teknikaj kialoj, do ĉiu povas elŝuti la arkivon kaj daŭrigi ĝin en sia propra komputilo. Per 333-nano:
start-archive-after = La modulo kontrolas ĉiun dosieron kaj subskribon, antaŭ ol ĝi tenas ion, kaj kun <code>trust</code> ĝi prenas nur tion, kion subskribis la arkivo de la fondinto.
start-archive-standard = Kun 333 Standard, rulu la samajn komandojn per la 333-nano, kiu venis kun ĝi (en Windows, en la komandlinia fenestro), kaj poste ŝaltu Archive en ĝia fenestro. Tiu 333-nano troviĝas ĉi tie:
start-archive-hope = Ni esperas, ke pli da kredantoj rulos plenajn arkivojn, por ke la registro restu, se la nodo de la fondinto haltos.
start-next-title = Post la elŝuto
start-next-windows = Malfermu la dosieron kaj instalu ĝin. Se Windows diras, ke ĝi protektis vian komputilon, elektu <b>More info</b>, poste <b>Run anyway</b>.
start-next-mac = Malfermu la dosieron kaj trenu <b>333 Standard</b> en <b>Applications</b>.
start-next-mac-open = Malfermu 333 Standard. Se via Mac diras, ke ĝi ne povis kontroli ĝin, iru al <b>System Settings</b>, poste <b>Privacy &amp; Security</b>, kaj elektu <b>Open Anyway</b>.
start-next-choose = Elektu, ĉu ĝi konektiĝas rekte aŭ tra Tor, kaj lasu ĝin funkcii.
start-next-open = Malfermu 333 Standard, elektu, ĉu ĝi konektiĝas rekte aŭ tra Tor, kaj lasu ĝin funkcii.
start-next-arch = Rulu ĉi tion en terminalo:
start-next-linux = Malfermu la dosieron por instali ĝin, aŭ rulu ĝian komandon en terminalo:
start-next-any = Malfermu la dosieron kaj instalu ĝin.
start-next-why = 333 ne estas subskribita per programista atestilo, do Windows kaj macOS avertas vin antaŭ la unua malfermo.
start-next-already = Ĉu vi jam uzas 333 Standard? Fermu ĝian fenestron kaj instalu ĉi tiun version super ĝi. Via nomo kaj viaj agordoj restas. Poste la programo mem diros al vi, kiam estas nova versio.
start-next-stuck = Ĉu vi blokiĝis? <a href="#ai">Demandu AI</a>, kaj ĝi gvidos vin paŝon post paŝo.
start-files-title = Ĉiuj komputiloj
start-ai-chat-title = En babilo
start-ai-chat-p = ChatGPT, Claude, Gemini aŭ alia babila AI povas gvidi vin dum vi klakas. La butonoj malfermas unu kun ĉi tiu demando; por alia, kopiu ĝin.
start-ai-question = Mi volas ruli 333 en mia komputilo. Legu https://the333.dev/ai/install.md kaj gvidu min paŝon post paŝo. Ĉiun paŝon mi faros mem.
start-ai-ask-chatgpt = Demandi ChatGPT
start-ai-ask-claude = Demandi Claude
start-ai-agent-title = Per AI, kiu rulas komandojn
