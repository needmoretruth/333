# 모듈 만들기

모듈은 333 노드가 함께 켜고 끄는 여러분의 프로그램입니다. 무언가를 보여 주거나, 나눠 주거나, 노드를 새로운 길로 연결할 수 있습니다. 333의 업데이트, 역사 보관, Tor, 편지, ESP32 보드도 모두 모듈이고 여러분이 만든 모듈도 똑같은 자격으로 돕니다. 허락을 받을 필요도, 이 저장소에 코드를 올릴 필요도 없습니다.

333 Standard의 모습이나 글, 들어 있는 기능만 바꾸고 싶다면 [플러그인](../../v3/standard/plugin/sample/GUIDE.md)(영어)이 더 쉽습니다. 프로그래밍을 몰라도 시작할 수 있습니다.

- [모듈 하나 전체](#모듈-하나-전체)
- [돌려 보기](#돌려-보기)
- [다른 사람에게 주기](#다른-사람에게-주기)
- [쓰는 사람이 맡기는 것](#쓰는-사람이-맡기는-것)
- [더 읽기](#더-읽기)

## 모듈 하나 전체

모듈은 이름이 `333-mod-이름`인 실행 파일 하나입니다. 어떤 언어로 만들어도 됩니다. 노드와는 표준 입력과 표준 출력으로 작은 프레임을 주고받습니다. 프레임은 길이(4바이트, 빅 엔디언), 종류(2바이트), 그리고 `키 값` 꼴의 줄들입니다. 종류는 다섯입니다. 모듈이 Hello(1)로 인사하면 노드가 Setup(2)으로 답하고, 모듈은 상태가 바뀔 때마다 State(3)를 보냅니다. 노드는 Ask(4)로 상태를 묻고 Stop(5)으로 끝내라고 합니다.

아래 모듈은 지금 신자가 몇 명인지 알려 주는 페이지를 내 컴퓨터에 엽니다.

```python
#!/usr/bin/env python3
"""A page on this computer that says how many believers there are."""
import http.server, os, socket, struct, sys, threading


def send(kind, **lines):
    body = "".join(f"{key} {value}\n" for key, value in lines.items()).encode()
    sys.stdout.buffer.write(struct.pack(">IH", len(body) + 2, kind) + body)
    sys.stdout.buffer.flush()


def receive():
    head = sys.stdin.buffer.read(6)
    if len(head) < 6:
        os._exit(0)  # the node closed the pipe: it is over
    length, kind = struct.unpack(">IH", head)
    body = sys.stdin.buffer.read(length - 2).decode()
    return kind, dict(line.partition(" ")[::2] for line in body.splitlines())


def ask_node(home, question):
    with socket.socket(socket.AF_UNIX) as s:
        s.connect(os.path.join(home, "control.sock"))
        s.sendall(question.encode() + b"\n")
        return s.makefile().read()


send(1, module="page", version="1.0", protocol=1)
kind, setup = receive()  # Setup: where the node is, and what its user set
port = int(setup.get("port", "3380"))


class Page(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        lines = ask_node(setup["node-home"], "status").splitlines()
        count = next((l.split()[1] for l in lines if l.startswith("believers ")), "?")
        self.send_response(200)
        self.end_headers()
        self.wfile.write(f"{count} believers\n".encode())

    def log_message(self, *_):
        pass


state = {"ready": 1, "notice": f"the page is at http://127.0.0.1:{port}"}
try:
    page = http.server.ThreadingHTTPServer(("127.0.0.1", port), Page)
    threading.Thread(target=page.serve_forever, daemon=True).start()
except OSError as e:
    state = {"ready": 0, "problem": f"port {port}: {e.strerror}"}
send(3, **state)
while True:
    kind, _ = receive()
    if kind == 4:  # Ask
        send(3, **state)
    elif kind == 5:  # Stop
        os._exit(0)
```

눈여겨볼 것이 둘 있습니다. 노드에게 물을 때는 노드 폴더의 `control.sock`에 한 줄을 보냅니다. 물을 수 있는 것은 [명세 10절](../../v3/spec/stable.md)(영어)에 모두 있습니다. 그리고 표준 출력에는 프레임만 씁니다. 기록에 남길 글은 표준 오류로 보내면 노드가 `modules/이름.log`에 적습니다.

윈도우에서는 모듈이 `.exe` 파일이고 노드는 소켓 대신 이름 있는 파이프로 답합니다.

## 돌려 보기

노드는 서명된 모듈만 설치하니 키부터 만듭니다. 도구는 이 저장소에 있습니다.

```sh
git clone https://github.com/needmoretruth/333 && cd 333/v3
cargo build --release -p n333-sign
target/release/n333-sign keygen my-key      # 333key:1:... 이 나옵니다. 다른 사람에게 알려 줄 공개 키입니다
```

`my-key`는 비밀입니다. 이 파일을 가진 사람은 여러분의 모듈을 쓰는 모든 사람의 컴퓨터에 프로그램을 넣을 수 있습니다.

폴더를 하나 만들어 모듈을 넣습니다. 파일 이름에 버전과 컴퓨터 종류를 붙이고 폴더에 서명합니다.

```sh
mkdir source
cp 333-mod-page source/333-mod-page-1.0-x86_64-linux
target/release/n333-sign manifest my-key source
```

노드에게 그 폴더를 알려 주고 모듈을 추가합니다.

```sh
cd source && python3 -m http.server 8080 --bind 127.0.0.1 &
333-nano module source add http://127.0.0.1:8080 333key:1:...
333-nano module add page
333-nano module list
```

이제 `curl http://127.0.0.1:3380`을 실행하면 `4 believers`처럼 내 노드가 아는 신자 수가 나옵니다. `333-nano module set page port 3390`은 모듈에 설정을 하나 건네고, 모듈은 그 설정으로 다시 켜집니다.

## 다른 사람에게 주기

**웹 주소로.** `source` 폴더의 파일을 HTTPS로 받을 수 있는 곳에 올립니다. 개인 홈페이지도 되고 GitHub 릴리스도 됩니다. 다른 사람은 여러분의 소스를 키와 함께 한 번 추가하면 그다음부터 `333-nano module add page`로 설치할 수 있습니다. 333 Standard에서는 설정에서 전문가 모드를 켜고 「모든 명령」의 「소스 추가」를 씁니다.

**파일로.** 폴더를 USB 메모리에 복사해 건넵니다. 받은 사람이 여러분의 키를 소스에 추가해 두었다면 인터넷 없이 `333-nano module add ./333-mod-page-1.0-x86_64-linux`로 설치할 수 있습니다. 333 Standard에서는 「다른 모듈 추가」를 씁니다.

**새 버전.** 파일 이름의 버전을 올리고 폴더에 다시 서명한 뒤 옛것 대신 올립니다. 남의 컴퓨터에 있는 모듈이 저절로 바뀌지는 않습니다. 쓰는 사람이 `333-nano module update page`로 올리고 `333-nano module rollback page`로 되돌립니다.

서명한 뒤에 바뀐 파일은 설치되지 않습니다. 옛 목록을 다시 내미는 것도 거절됩니다.

## 쓰는 사람이 맡기는 것

모듈은 설치한 사람과 똑같은 권한으로 실행됩니다. 그 사람의 파일을 읽고 네트워크를 쓸 수 있으며 노드가 막아 주지 못합니다. 무엇을 하는 모듈인지 쉬운 말로 밝히고 소스를 공개하세요.

노드가 Tor나 VPN으로 연결한다면 쓰는 사람이 주소를 감추기로 한 것입니다. 이때 모듈이 직접 인터넷에 연결하면 그 주소가 드러납니다. 어디로 보내야 하는지는 노드가 알려 줍니다. Setup의 `vpn-proxy IP:PORT` 줄과, `status`의 `transport`와 `way-now` 줄에 있는 `socks=IP:PORT`입니다. 둘 다 SOCKS5 프록시이고 이름 풀기도 그쪽에 맡겨야 합니다. Tor나 VPN이 끊긴 동안에는 아무것도 보내지 마세요. 자세한 규칙은 [modules.md 4절](../../v3/spec/modules.md)(영어)에 있습니다. 가장 쉬운 방법은 위의 예제처럼 밖으로 아예 연결하지 않는 것입니다.

## 더 읽기

- 정확한 규칙은 [modules.md](../../v3/spec/modules.md)(영어)에, 시험용 자료는 `v3/spec/vectors/modules.txt`에 있습니다.
- 333이 쓰는 모듈의 코드는 [v3/modules](../../v3/modules)에 있습니다. 러스트로 만들었고 `n333-modkit`이 프레임, 설정, 폴더를 다뤄 줍니다.
- Tor처럼 노드끼리 만나는 새로운 길을 내는 모듈도 만들 수 있습니다. [333에 붙는 다른 방법](other-ways.ko.md)에 적었습니다.

이 글의 내용은 리눅스에서 공개된 333-nano 0.333.6으로 적힌 그대로 해 본 것입니다. 추가, 설정, 1.1로 업데이트, 되돌리기, 폴더에서 설치, 바뀐 파일의 거절까지 모두 확인했습니다.
