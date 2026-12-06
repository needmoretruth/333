# Take the program: the installers, every file, and the first commands.

start-meta-title = 프로그램 받기 | 333
start-meta-description = Windows, macOS, Linux용 333 Standard를 받거나, 터미널에서 333-nano를 쓰거나, ESP32-S3 보드에 nano zero를 올립니다. 막히면 AI가 한 단계씩 알려 줍니다.

start-heading = 프로그램 받기
start-lede = 333은 남는 컴퓨터에 켜 두는 작은 프로그램입니다. 대부분은 데스크톱 앱인 333 Standard를 받습니다.
start-row-macos-aarch64 = Apple 실리콘 Mac
start-row-macos-x86_64 = Intel 칩 Mac
start-row-windows = Windows
start-rule = 직접 켜기 전에는 아무것도 시작되지 않습니다.
start-rule-detail = 설치 스크립트는 파일 하나를 둘 뿐 아무것도 실행하지 않습니다. 노드는 직접 <code>333-nano start</code>나 <code>333-nano run</code>을 실행하거나 333 Standard에서 연결 방식을 고를 때 처음으로 다른 노드에 연결합니다.
start-row-ubuntu = Ubuntu, Debian
start-row-fedora = Fedora
start-row-arch = Arch Linux
start-nano-title = 333-nano
start-nano-p = 노드만 있는 프로그램입니다. 터미널, 서버, 작은 컴퓨터에 맞습니다. Linux나 Mac이라면 터미널에서:
start-nano-installer = 설치 스크립트는 이 컴퓨터에 맞는 파일을 골라 릴리스의 <code>SHA256SUMS</code>와 대조한 뒤 <code>~/.local/bin/333-nano</code>에 둡니다. 아무것도 실행하지 않고 비밀번호도 묻지 않습니다. 짧으니 <a href="/install.sh">먼저 읽어 보세요</a>.
start-nano-then = 그다음 노드를 만들고 시작합니다:
start-nano-after = <code>enter</code>는 노드를 만들고 네트워크를 스스로 찾아 들어갑니다. 이때 백업 문자열을 한 번만 보여 주니 적어 두세요. <code>start</code>는 노드를 지금 실행하고 컴퓨터를 켤 때마다 다시 실행합니다. <code>333-nano status</code>로 연결됐는지 보고, <code>333-nano stop</code>으로 멈추고, <code>333-nano help</code>로 모든 명령을 봅니다.
start-nano-invite = 초대를 받았다면 <code>enter</code> 대신 그 초대를 씁니다. 이 사이트의 노드도 초대를 줍니다:
start-nano-windows = Windows에서는 WSL2에서 333-nano를 실행하거나, 333-nano가 들어 있는 333 Standard를 받으세요.
start-zero-title = nano zero
start-zero-p = 플래시 16MB, PSRAM 8MB인 ESP32-S3 보드에서 노드만 돌립니다. 333 Standard로 보드에 올리거나 333-nano로 올립니다: <code>333-nano module add esp32</code> 다음에 <code>333-nano esp32 flash</code>.
start-check-p = 파일을 확인하려면 <a href="https://github.com/needmoretruth/333/releases/latest/download/SHA256SUMS">SHA256SUMS</a>를 같은 폴더에 받으세요. <code>sha256sum -c SHA256SUMS --ignore-missing</code>를 실행하면 릴리스의 파일과 똑같은 파일 옆에 <code>OK</code>가 나옵니다. <code>gh attestation verify FILE --repo needmoretruth/333</code>는 이 저장소의 워크플로가 어느 커밋에서 그 파일을 빌드했는지 보여 줍니다.

start-ai-title = AI에게 묻기
start-ai-p = Claude Code, Codex, opencode처럼 내 컴퓨터에서 명령을 실행하는 AI에 붙여 넣으세요. AI가 컴퓨터를 살펴보고 Standard와 Nano 중 무엇을 깔지, 바로 연결할지 Tor로 연결할지 물어본 뒤 설치하고 노드를 켜서 연결됐는지 확인합니다.
start-ai-after = 프롬프트는 영어지만 AI는 내가 쓰는 언어나 내가 정한 언어로 답합니다. AI가 따르는 순서는 <a href="/ai/install.md">여기</a> 있습니다.
start-archive-title = 아카이브
start-archive-p = 노드는 신자 일부를 지켜보며 최근 77일 동안 본 것을 기록해 둡니다. 333-nano는 그보다 오래된 기록을 지웁니다. 333 Standard는 오래된 기록도 남기는데, 70년쯤 쌓여도 90MB를 넘지 않습니다. 아카이브 모듈은 여러 노드에게서 그동안 본 것을 받아 네트워크 전체의 기록을 남깁니다. 방식은 두 가지이고, 어느 쪽도 IP 주소는 남기지 않습니다.
start-archive-half = <strong>하프 아카이브</strong>: 신자가 언제 켜져 있었는지 남깁니다. 자주 껐다 켜는 신자는 77일마다 켜져 있던 시간만 남깁니다.
start-archive-full = <strong>풀 아카이브</strong>: 모든 신자의 기록을 빠짐없이 남겨서 누구나 전체를 검증할 수 있습니다. 다른 아카이브가 이어받을 수 있게 서명한 사본도 만듭니다.
start-archive-founder = 창시자의 노드는 네트워크가 시작될 때부터 풀 아카이브를 해 왔습니다. 돈이나 기술 문제로 언젠가 멈출 수 있어서, 누구나 받아서 자기 컴퓨터로 이어 갈 수 있게 공개해 두었습니다. 333-nano에서는 이렇게 합니다.
start-archive-after = 모듈은 파일과 서명을 모두 확인한 뒤에만 받아 둡니다. <code>trust</code>를 정하면 창시자의 아카이브가 서명한 것만 받습니다.
start-archive-standard = 333 Standard에서는 함께 설치된 333-nano로 같은 명령을 실행한 뒤(Windows는 명령 프롬프트에서) 창에서 아카이브를 켜세요. 그 333-nano는 아래 위치에 있습니다.
start-archive-hope = 창시자의 노드가 멈춰도 기록이 남도록 더 많은 신자가 풀 아카이브를 돌려 주면 좋겠습니다.
start-next-title = 받은 다음에는
start-next-windows = 파일을 열어 설치하세요. 「Windows의 PC 보호」 창이 뜨면 <b>추가 정보</b>를 누르고 <b>실행</b>을 누르세요.
start-next-mac = 파일을 열고 <b>333 Standard</b>를 <b>응용 프로그램</b> 폴더로 끌어다 놓으세요.
start-next-mac-open = 333 Standard를 여세요. Mac이 확인할 수 없다고 하면 <b>시스템 설정</b>의 <b>개인정보 보호 및 보안</b>에서 <b>그래도 열기</b>를 누르세요.
start-next-choose = 바로 연결할지 Tor로 연결할지 고르고 그대로 켜 두세요.
start-next-open = 333 Standard를 열고 바로 연결할지 Tor로 연결할지 고른 뒤 그대로 켜 두세요.
start-next-arch = 터미널에서 아래 명령을 실행하세요.
start-next-linux = 파일을 열어 설치하거나 터미널에서 아래 명령을 실행하세요.
start-next-any = 파일을 열어 설치하세요.
start-next-why = 333은 개발자 인증서로 서명하지 않아서 Windows와 macOS가 처음 열 때 경고합니다.
start-next-stuck = 막히면 <a href="#ai">AI에게 물어보세요</a>. 한 단계씩 알려 줍니다.
start-files-title = 모든 컴퓨터
start-ai-chat-title = 채팅 AI로
start-ai-chat-p = ChatGPT, Claude, Gemini 같은 채팅 AI가 한 단계씩 알려 주면 따라 누르기만 하면 됩니다. 버튼을 누르면 이 질문이 들어간 채로 열립니다. 다른 AI라면 질문을 복사해 붙여 넣으세요.
start-ai-question = 333을 내 컴퓨터에서 돌리고 싶어. https://the333.dev/ai/install.md 를 읽고 한 단계씩 알려 줘. 각 단계는 내가 직접 할게.
start-ai-ask-chatgpt = ChatGPT에 묻기
start-ai-ask-claude = Claude에 묻기
start-ai-agent-title = 명령을 실행하는 AI로
