# Take the program: the installers, every file, and the first commands.

start-meta-title = 프로그램 받기 | 333
start-meta-description = Windows, macOS, Linux용 333 Standard를 받거나 터미널에서 333-nano를 쓸 수 있습니다. ESP32-S3 보드에는 nano zero를 올립니다. 설치가 어려우면 AI에게 도움을 받으세요.

start-heading = 프로그램 받기
start-lede = 333은 안 쓰는 컴퓨터에 켜 두는 작은 프로그램입니다. 보통은 데스크톱 앱 333 Standard를 받으시면 됩니다.
start-tab = 설치 없이 먼저 해 볼 수 있습니다.
start-row-macos-aarch64 = Apple 실리콘 Mac
start-row-macos-x86_64 = Intel 칩 Mac
start-row-windows = Windows
start-rule = 직접 켜기 전에는 아무것도 실행되지 않습니다.
start-rule-detail = 설치 스크립트는 파일 하나만 내려받고 아무것도 실행하지 않습니다. <code>333-nano start</code>나 <code>333-nano run</code>을 직접 입력하거나 333 Standard에서 연결 방식을 골라야 노드가 처음으로 다른 노드와 연결됩니다.
start-row-ubuntu = Ubuntu, Debian
start-row-fedora = Fedora
start-row-arch = Arch Linux
start-nano-title = 333-nano
start-nano-p = 노드만 들어 있는 프로그램이라 터미널이나 서버, 작은 컴퓨터에서 쓰기 좋습니다. Linux나 Mac의 터미널에서 아래 명령을 실행하세요.
start-nano-installer = 설치 스크립트는 이 컴퓨터에 맞는 파일을 받아서 릴리스의 <code>SHA256SUMS</code>로 확인한 다음 <code>~/.local/bin/333-nano</code>에 넣습니다. 아무것도 실행하지 않고 비밀번호도 묻지 않습니다. 길지 않으니 <a href="/install.sh">먼저 읽어 보세요</a>.
start-nano-then = 그다음 노드를 만들고 켜세요.
start-nano-after = <code>enter</code>를 실행하면 노드가 만들어지고 알아서 네트워크를 찾아 들어갑니다. 이때 백업 문자열이 나옵니다. 컴퓨터를 잃어도 이것만 있으면 내 이름을 되살릴 수 있으니 다른 곳에도 적어 두세요. <code>333-nano backup</code>으로 언제든 다시 볼 수 있습니다. <code>start</code>는 노드를 지금 켜고 컴퓨터를 켤 때마다 다시 켭니다. 연결 상태는 <code>333-nano status</code>, 끄기는 <code>333-nano stop</code>, 전체 명령은 <code>333-nano help</code>로 볼 수 있습니다.
start-nano-invite = 초대를 받았다면 <code>enter</code> 대신 받은 초대로 들어가세요. 이 사이트의 노드가 보내는 초대도 있습니다.
start-nano-windows = Windows에서는 WSL2에서 333-nano를 실행하세요. 333-nano가 함께 들어 있는 333 Standard를 받아도 됩니다.
start-zero-title = nano zero
start-zero-p = 플래시 16MB, PSRAM 8MB인 ESP32-S3 보드를 노드 전용으로 씁니다. 보드에 올리는 건 333 Standard로도 333-nano로도 할 수 있습니다. 333-nano라면 <code>333-nano module add esp32</code>를 실행하고 <code>333-nano esp32 flash</code>를 실행하세요.
start-check-p = 받은 파일이 릴리스 파일과 같은지 확인하려면 <a href="https://github.com/needmoretruth/333/releases/latest/download/SHA256SUMS">SHA256SUMS</a>를 같은 폴더에 받아 <code>sha256sum -c SHA256SUMS --ignore-missing</code>를 실행하세요. 같은 파일 옆에 <code>OK</code>가 나옵니다. <code>gh attestation verify FILE --repo needmoretruth/333</code>를 실행하면 이 저장소의 워크플로가 어느 커밋으로 빌드한 파일인지 볼 수 있습니다.

start-ai-title = AI에게 묻기
start-ai-p = Claude Code, Codex, opencode처럼 내 컴퓨터에서 명령을 실행할 수 있는 AI에 붙여 넣으세요. AI가 컴퓨터를 살펴본 뒤 Standard와 Nano 중 무엇을 설치할지, 바로 연결할지 Tor로 연결할지 물어봅니다. 고르고 나면 설치부터 노드 실행, 연결 확인까지 AI가 해 줍니다.
start-ai-agent-prompt =
    이 컴퓨터에 333을 설치해서 333 네트워크에 연결해 줘. https://the333.dev/ai/install.md 를 읽고 거기 적힌 대로 해.
    1. 이 컴퓨터의 운영체제, CPU, WSL인지를 확인해.
    2. 이 컴퓨터에서 333 Standard와 333-nano가 어떻게 다른지 알려 주고 뭘 설치할지 나한테 물어봐.
    3. 바로 연결하는 방법과 Tor로 연결하는 방법을 알려 주고 어느 쪽으로 할지 물어봐.
    4. 내가 고른 걸 설치하고 노드를 만들어. 컴퓨터를 다시 켜도 노드가 알아서 켜지게 해 줘.
    5. 333에 연결됐는지 확인해서 보여 줘.
start-ai-after = AI가 따르는 순서는 <a href="/ai/install.md">여기</a>에서 볼 수 있습니다.
start-archive-title = 아카이브
start-archive-p = 노드는 몇몇 신자를 지켜보면서 최근 77일 동안 본 것을 기록합니다. 333-nano는 그보다 오래된 기록을 지우고 333 Standard는 계속 남깁니다. 70년 치를 모아도 90MB가 안 됩니다. 아카이브 모듈을 켜면 여러 노드에게 본 것을 받아 네트워크 전체의 기록을 남깁니다. 남기는 방식은 두 가지이고 어느 쪽이든 IP 주소는 남기지 않습니다.
start-archive-half = <strong>하프 아카이브</strong>: 신자마다 언제 켜져 있었는지 남깁니다. 자주 껐다 켜는 신자는 77일 단위로 켜져 있던 시간만 남깁니다.
start-archive-full = <strong>풀 아카이브</strong>: 모든 신자의 기록을 전부 남깁니다. 누구나 기록 전체를 검증할 수 있고 다른 아카이브가 이어받을 수 있도록 서명한 사본도 만듭니다.
start-archive-founder = 창시자의 노드는 네트워크가 처음 생길 때부터 풀 아카이브를 돌리고 있습니다. 돈이나 기술 문제로 언젠가 멈출 수 있어서 누구나 이 아카이브를 받아 자기 컴퓨터에서 이어 갈 수 있게 해 두었습니다. 333-nano에서는 아래처럼 하면 됩니다.
start-archive-after = 모듈은 파일과 서명을 모두 확인한 다음에만 저장합니다. <code>trust</code>를 설정하면 창시자의 아카이브가 서명한 것만 받습니다.
start-archive-standard = 333 Standard를 쓴다면 함께 설치된 333-nano로 같은 명령을 실행하고(Windows는 명령 프롬프트에서) 333 Standard 창에서 아카이브를 켜세요. 그 333-nano는 아래 위치에 있습니다.
start-archive-hope = 창시자의 노드가 멈춰도 기록이 사라지지 않도록 풀 아카이브를 돌리는 신자가 많아지면 좋겠습니다.
start-next-title = 받은 다음에는
start-next-windows = 파일을 열어 설치하세요. 「Windows의 PC 보호」 창이 뜨면 <b>추가 정보</b>를 누르고 <b>실행</b>을 누르면 됩니다.
start-next-mac = 파일을 열고 <b>333 Standard</b>를 <b>응용 프로그램</b> 폴더로 끌어다 놓으세요.
start-next-mac-open = 333 Standard를 여세요. 확인할 수 없는 앱이라는 창이 뜨면 <b>시스템 설정</b>의 <b>개인정보 보호 및 보안</b>에서 <b>그래도 열기</b>를 누르세요.
start-next-choose = 바로 연결할지 Tor로 연결할지 고른 다음 켜 두세요.
start-next-open = 333 Standard를 열고 바로 연결할지 Tor로 연결할지 고른 다음 켜 두세요.
start-next-arch = 터미널에서 아래 명령을 실행하세요.
start-next-linux = 파일을 열어 설치하거나 터미널에서 아래 명령을 실행하세요.
start-next-any = 파일을 열어 설치하세요.
start-next-why = 333은 개발자 인증서로 서명하지 않아서 처음 열 때 Windows와 macOS가 경고를 띄웁니다.
start-next-already = 이미 333 Standard를 쓰고 있다면 창을 닫고 그대로 덮어 설치하세요. 이름과 설정은 남습니다. 그다음부터는 새 버전이 나오면 앱이 알려 줍니다.
start-next-stuck = 잘 안 되면 <a href="#ai">AI에게 물어보세요</a>. 하나씩 알려 줍니다.
start-files-title = 컴퓨터별 파일
start-ai-chat-title = 채팅 AI로
start-ai-chat-p = ChatGPT, Claude, Gemini 같은 채팅 AI가 알려 주는 대로 하나씩 따라 하면 됩니다. 버튼을 누르면 아래 질문이 입력된 채로 열립니다. 다른 AI를 쓴다면 질문을 복사해서 붙여 넣으세요.
start-ai-question = 333을 내 컴퓨터에서 돌리고 싶어. https://the333.dev/ai/install.md 를 읽고 한 단계씩 알려 줘. 각 단계는 내가 직접 할게.
start-ai-ask-chatgpt = ChatGPT에 묻기
start-ai-ask-claude = Claude에 묻기
start-ai-agent-title = 명령을 실행하는 AI로
