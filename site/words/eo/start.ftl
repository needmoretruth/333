# Take the program: the installers, every file, and the first commands.

start-meta-title = Akiri la programon · 333
start-meta-description = Instali 333 Standard aŭ 333-nano ĉe Windows, macOS aŭ Linukso, aŭ meti nano zero sur ESP32-S3-platon, kaj kontroli ĉiun dosieron kontraŭ la eldono.

start-heading = Akiri la programon
start-lede = 333 estas malgranda programo, kiun vi lasas funkcii en komputilo, kiun vi povas fordoni. Ĝi venas en tri formoj; prenu la taŭgan.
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
start-zero-p = La nodo sur ESP32-S3-plato kun 16 MB da fulmmemoro kaj 8 MB da PSRAM, faranta nenion alian. 333 Standard skribas ĝin sur la platon, kaj ankaŭ 333-nano: <code>333-nano module add esp32</code>, poste <code>333-nano esp32 flash</code>.
start-check-title = Kontroli dosieron
start-check-p = Ĉiu dosiero estas ĉe <a href="https://github.com/needmoretruth/333/releases/latest">la paĝo de eldonoj</a>. <code>sha256sum -c SHA256SUMS --ignore-missing</code> diras <code>OK</code> apud ĉiu dosiero, kiu estas bajto post bajto tiu tie. <code>gh attestation verify FILE --repo needmoretruth/333</code> diras, ke la laborfluoj de ĉi tiu deponejo konstruis ĝin, kaj el kiu enmeto.
