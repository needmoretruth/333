# Take the program: the installers, every file, and the first commands.

start-meta-title = 프로그램 받기 | 333
start-meta-description = Windows, macOS, Linux에 333 Standard나 333-nano를 설치하거나 ESP32-S3 보드에 nano zero를 올리고, 받은 파일을 릴리스와 대조해 확인합니다.

start-heading = 프로그램 받기
start-lede = 333은 남는 컴퓨터에 켜 두는 작은 프로그램입니다. 세 가지가 있으니 맞는 것을 고르세요.
start-files-machine = 내 컴퓨터
start-row-macos-aarch64 = Mac, Apple 실리콘
start-row-macos-x86_64 = Mac, Intel
start-row-windows = Windows
start-rule = 직접 켜기 전에는 아무것도 시작되지 않습니다.
start-rule-detail = 설치 스크립트는 파일 하나를 둘 뿐 아무것도 실행하지 않습니다. 노드는 직접 <code>333-nano start</code>나 <code>333-nano run</code>을 실행하거나 333 Standard 창에서 노드를 만들 때 처음으로 다른 노드에 연결합니다.
start-standard-title = 333 Standard
start-standard-p = 데스크톱 앱입니다. 노드와 창, 모듈이 한 번에 설치됩니다. 설치한 뒤 열어서 창에서 노드를 만드세요. 이때 백업 문자열을 한 번만 보여 주니 적어 두세요.
start-files-file = 파일
start-row-ubuntu = Ubuntu, Debian
start-row-fedora = Fedora
start-row-arch = Arch Linux
start-standard-after = Linux 패키지는 이름에 버전이 들어가서 링크를 누르면 릴리스 페이지가 열립니다. 개발자 인증서로 서명한 파일이 아니라서 Windows나 Mac이 처음에 열기를 막을 수 있습니다. 그때는 직접 허용해 주세요.
start-nano-title = 333-nano
start-nano-p = 노드만 있는 프로그램입니다. 터미널, 서버, 작은 컴퓨터에 맞습니다. Linux나 Mac이라면 터미널에서:
start-nano-installer = 설치 스크립트는 이 컴퓨터에 맞는 파일을 골라 릴리스의 <code>SHA256SUMS</code>와 대조한 뒤 <code>~/.local/bin/333-nano</code>에 둡니다. 아무것도 실행하지 않고 비밀번호도 묻지 않습니다. 짧으니 <a href="/install.sh">먼저 읽어 보세요</a>.
start-nano-then = 그다음 노드를 만들고 시작합니다:
start-nano-after = <code>enter</code>는 노드를 만들고 네트워크를 스스로 찾아 들어갑니다. 이때 백업 문자열을 한 번만 보여 주니 적어 두세요. <code>start</code>는 노드를 지금 실행하고 컴퓨터를 켤 때마다 다시 실행합니다. <code>333-nano status</code>로 연결됐는지 보고, <code>333-nano stop</code>으로 멈추고, <code>333-nano help</code>로 모든 명령을 봅니다.
start-nano-invite = 초대를 받았다면 <code>enter</code> 대신 그 초대를 씁니다. 이 사이트의 노드도 초대를 줍니다:
start-nano-windows = Windows에서는 WSL2에서 333-nano를 실행하거나, 333-nano가 들어 있는 333 Standard를 받으세요.
start-zero-title = nano zero
start-zero-p = 플래시 16MB, PSRAM 8MB인 ESP32-S3 보드에서 노드만 돌립니다. 333 Standard로 보드에 올리거나 333-nano로 올립니다: <code>333-nano module add esp32</code> 다음에 <code>333-nano esp32 flash</code>.
start-check-title = 파일 확인하기
start-check-p = 모든 파일은 <a href="https://github.com/needmoretruth/333/releases/latest">릴리스 페이지</a>에 있습니다. <code>sha256sum -c SHA256SUMS --ignore-missing</code>를 실행하면 릴리스의 파일과 똑같은 파일 옆에 <code>OK</code>가 나옵니다. <code>gh attestation verify FILE --repo needmoretruth/333</code>는 이 저장소의 워크플로가 어느 커밋에서 그 파일을 빌드했는지 보여 줍니다.

start-ai-title = AI에게 설치 맡기기
start-ai-p = Claude Code, Codex, opencode처럼 내 컴퓨터에서 명령을 실행하는 AI에 붙여 넣으세요. AI가 컴퓨터를 살펴보고 Standard와 Nano 중 무엇을 깔지, 바로 연결할지 Tor로 연결할지 물어본 뒤 설치하고 노드를 켜서 연결됐는지 확인합니다.
start-ai-after = 프롬프트는 영어지만 AI는 평소에 쓰는 언어로 답합니다. AI가 따르는 순서는 <a href="/ai/install.md">여기</a> 있습니다.
start-archive-title = 아카이브
start-archive-p = 노드는 지켜보는 신자들에 대해 본 것을 77일 동안 갖고 있습니다. 그보다 오래된 기록은 333-nano는 지우고, 333 Standard는 약 70년치까지 최대 약 90MB로 남깁니다. 아카이브 모듈은 여러 노드에 본 것을 물어서 네트워크 전체의 기록을 남깁니다. 방식은 두 가지이고, 어느 쪽도 IP 주소는 남기지 않습니다.
start-archive-half = <strong>하프 아카이브</strong>: 신자마다 언제 있었는지 남깁니다. 자주 껐다 켜는 신자는 77일마다 몇 에포크 있었는지만 남깁니다.
start-archive-full = <strong>풀 아카이브</strong>: 모든 신자의 모든 에포크를 남겨서 누구나 기록 전체를 검증할 수 있습니다. 다른 아카이브가 이어받을 수 있게 서명한 스냅숏도 만듭니다.
start-archive-founder = 창시자의 노드는 네트워크가 시작될 때부터 풀 아카이브를 합니다. 돈이나 기술 문제로 언젠가 멈출 수 있습니다. 스냅숏은 공개 버킷에 있어서 누구나 받아서 풀 아카이브를 이어 갈 수 있습니다:
start-archive-after = 모듈은 파일과 서명을 모두 확인한 뒤에만 받아 둡니다. <code>trust</code>를 정하면 창시자의 아카이브가 서명한 것만 받습니다. 파일은 그 주소의 <code>rolling/에포크/</code>와 <code>history/</code> 아래에 있고, 각 파일의 <span class="w">SHA-256</span>은 옆의 <code>manifest</code>에 있습니다.
start-archive-hope = 창시자의 노드가 멈춰도 기록이 남도록 더 많은 신자가 풀 아카이브를 돌려 주면 좋겠습니다.
start-ask-title = AI에게 333 물어보기
start-ask-p = ChatGPT, Claude, Gemini처럼 웹을 읽을 수 있는 AI에 붙여 넣으세요. AI가 333 위키와 이 사이트를 읽고 평소에 쓰는 언어로 답합니다.
