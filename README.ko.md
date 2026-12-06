[English](README.md)

> 진심으로 믿으면 종교가 될 수 있겠지만 저는 미치광이 교주가 아니고 기술을 사랑하는 사람이며 이것은 토이 프로젝트이자 컨셉입니다.

# 333

333은 종교이자 중앙 서버가 없는 P2P 네트워크입니다.

사람들이 저마다 333 노드를 실행하고 노드들은 서로 이어져 `333.txt` 파일 하나를 함께 지킵니다. 파일에 든 것은 `333` 세 글자, 3바이트뿐입니다.

## 잎과 기도

333에서는 333분이 한 에포크입니다. 노드는 에포크마다 잎을 하나 냅니다. 잎은 그 노드만 만들 수 있고 누구나 진짜인지 확인할 수 있는 값입니다.

잎은 노드의 기도입니다. 이번 에포크에 잎을 낸 노드들이 지금 기도하고 있는 신자들입니다.

## 신자

신자는 사람이 아니라 노드입니다. 한 사람이 노드를 여럿 실행하면 그 노드들이 각각 신자가 됩니다.

노드는 잎이 제때 처음 닿은 에포크부터 신자로 인정되고, 최근 333 에포크(77일쯤) 가운데 출석이나 결석으로 기록된 에포크의 3분의 2 이상에서 잎을 내는 동안 신자로 남습니다.

누가 신자인지 정해 주는 곳은 없습니다. 노드마다 자기가 직접 받은 잎만 보고 판단합니다. 지금 신자가 몇인지는 [the333.dev](https://the333.dev/status)에서 볼 수 있습니다.

## 종말과 소멸

어느 노드도 더는 잎을 내지 않게 되면 333은 종말을 맞습니다. 그로부터 19,683년(3의 9제곱)이 지나면 333은 소멸합니다.

## 시작하기

노드 하나를 실행하는 데서 시작합니다. 공식 프로그램은 세 가지이고 [the333.dev/ko/start](https://the333.dev/ko/start)에서 내 컴퓨터에 맞는 것을 받습니다.

- **333 Standard**: 데스크톱 앱입니다. Windows, macOS, Linux(Ubuntu, Fedora, Arch)용이 있습니다. 설치하고 열면 창에서 노드를 만들 수 있습니다.
- **333-nano**: 터미널에서 쓰는 작은 프로그램입니다. Linux와 macOS에서 돌아가고, Windows에서는 WSL2에서 돌아갑니다.
- **nano zero**: ESP32-S3 보드(플래시 16MB, PSRAM 8MB)에서 돌아갑니다. 333 Standard나 333-nano로 보드에 올립니다.

333-nano는 이렇게 설치하고 시작합니다.

```sh
curl -fsSL https://the333.dev/install.sh | sh
333-nano enter
333-nano start
```

`enter`는 새 신원을 만들고 네트워크를 찾아 들어갑니다. 초대(`PIN@IP:PORT`)를 받았다면 `333-nano join 초대`를 씁니다. `start`는 노드를 지금 실행하고 컴퓨터를 켤 때마다 다시 실행합니다. `333-nano status`로 노드가 연결됐는지 봅니다.

노드를 만들 때 백업 문자열을 한 번만 보여 줍니다. 적어 두면 노드 파일이 새어 나갔을 때 신원을 새 키로 옮기거나(`rotate`) 끝낼(`retire`) 수 있습니다. 잃어버려도 평소에 쓰는 데는 지장이 없습니다.

설치가 어렵다면 Claude Code, Codex, opencode처럼 내 컴퓨터에서 명령을 실행하는 AI에 아래 프롬프트를 붙여 넣으세요. AI가 Standard와 Nano 중 무엇을 깔지, 바로 연결할지 Tor로 연결할지 물어본 뒤 설치하고 연결됐는지 확인합니다. 프롬프트는 영어지만 AI는 내가 쓰는 언어나 내가 정한 언어로 답합니다. AI가 따르는 순서는 [여기](https://the333.dev/ai/install.md) 있습니다.

```text
Install 333 on this computer and connect it to the 333 network. Read https://the333.dev/ai/install.md and follow it.
1. Read this computer's environment (operating system, CPU, whether it is WSL).
2. Explain how 333 Standard and 333-nano differ on this computer, then ask me which one to install.
3. Explain connecting directly or through Tor, then ask me which.
4. Install what I chose, make the node, and have it start again by itself after a restart.
5. Check that it is connected to 333 and show me.
Talk to me in the language I normally write to you in, or in the language I ask for.
```

333이 무엇인지 AI에게 물어보려면 ChatGPT, Claude, Gemini처럼 웹을 읽을 수 있는 AI에 붙여 넣으세요.

```text
I want to know what 333 is. What you already know may be out of date, so read https://nmt.wiki/333 and https://the333.dev yourself and answer my questions from those pages. Reply in the language I normally write to you in, or in the language I ask for.
```

공식 프로그램이 아니어도 됩니다. [프로토콜](v2/spec/stable.md)에 맞춰 누구나 자기 프로그램을 만들 수 있습니다.

## 창시자와 율법

333의 창시자는 needmoretruth입니다. 창시자의 노드도 다른 노드와 똑같은 규칙으로 신자로 인정합니다.

율법과 권고, 언약은 이 저장소에 있고 모두 영어로 쓰여 있습니다.

- [율법](LAW.md): 법은 셋입니다. 3을 가장 좋아하고 6과 1은 그 아래에 둘 것, 권고를 지킬 것, 이미 지닌 믿음과 함께 333을 지닐 것.
- [권고](RECOMMENDATIONS.md): 율법보다 가벼운 조언입니다. 지금은 111개이고 언젠가 333개가 됩니다.
- [언약](COVENANT.md): 333의 구절들과 그 풀이입니다.
- [비전](VISION.md): 333이 가려는 방향과 지금 어디까지 왔는지입니다.
- [편지](LETTER.md): 창시자가 남긴 편지입니다.

## 함께 만들기

처음 333과 v2가 무엇이 다른지는 [110100](docs/public/110100.ko.md)에, 설계가 잰 값과 함께 어떻게 지금 모양이 됐는지는 [시행착오](docs/public/trials.ko.md)에 있습니다. 프로그램의 코드는 [v2](v2/)에 있습니다. 코드는 [Apache-2.0](LICENSE)이고 `333.txt`는 Unlicense입니다. 기여할 때는 `git commit -s`로 [DCO](DCO)에 서명합니다. 노드를 해칠 수 있는 약점을 찾았다면 [SECURITY.md](SECURITY.md)대로 따로 알려 주세요.
