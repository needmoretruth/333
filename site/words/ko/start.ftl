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
