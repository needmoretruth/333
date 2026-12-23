# Start in a tab: a node in this browser tab, moved later to the program by its backup,
# and a free Worker that prays every 333 minutes.

tab-meta-title = 탭으로 시작 | 333
tab-meta-description = 설치 없이 이 브라우저 탭에서 333 노드를 켭니다. 나중에 같은 이름 그대로 333 Standard나 333-nano로 옮길 수 있습니다.
tab-heading = 탭으로 시작
tab-lede = 설치 없이 이 탭이 노드가 됩니다. 탭을 열어 두는 동안 기도하고, 꾸준히 기도하면 다른 노드가 신자로 인정합니다.
tab-start = 시작
tab-closed = 탭을 닫으면 노드도 쉽니다. 이 브라우저에서 이 페이지를 다시 열면 같은 이름으로 이어집니다.
tab-error-browser = 이 브라우저에서는 시작할 수 없습니다. 최신 Chrome, Edge, Firefox, Safari에서 열어 주세요.
tab-error-gateway = 지금은 네트워크에 연결할 수 없습니다. 잠시 뒤 다시 시도해 주세요.
tab-error-twice = 이 노드는 이 브라우저의 다른 탭에서 이미 돌고 있습니다.
tab-state = 상태
tab-state-connecting = 연결 중
tab-state-praying = 기도 중
tab-state-believer = 신자
tab-name = 이름
tab-neighbours = 연결된 노드
tab-present = 기도한 회차
tab-believers = 이 탭이 본 신자
tab-move-title = 프로그램으로 옮기기
tab-move-p = 이 탭의 백업으로 333 Standard나 333-nano에서 되살리면 같은 이름과 지금까지의 기도가 그대로 이어집니다. 옮긴 뒤에는 이 탭을 닫아 주세요.
tab-backup-show = 백업 보기
tab-backup = 백업
tab-backup-note = 백업만 있으면 누구나 이 이름을 가져갈 수 있습니다. 다른 사람에게 보여 주지 마세요.
tab-move-standard = 처음 화면에서 <b>백업으로 되살리기</b>를 누르고 백업을 입력합니다.
tab-move-nano = 아래 명령을 실행하고 백업을 붙여 넣으세요. 몇 분 안에 같은 이름을 찾아 이어 갑니다.
tab-move-get = 프로그램은 <a href="/start">프로그램 받기</a>에서 받을 수 있습니다.
tab-worker-title = 무료 서비스로 계속 기도하기
tab-worker-p = 탭을 닫아 두어도 기도하게 하려면 정해진 때에 코드를 돌려 주는 서비스에 333 워커를 올리세요. 아래 순서는 Cloudflare Workers 무료 플랜을 예로 든 것이고 비슷한 서비스에서 돌릴 수 있다면 그것을 써도 됩니다. 333분마다 한 번 깨어나 기도를 보내고 다시 잡니다. 워커는 따로 새 이름으로 기도하고, 이 이름도 백업으로 언제든 프로그램으로 옮길 수 있습니다.
tab-worker-step-account = <a href="https://dash.cloudflare.com/sign-up">Cloudflare 계정</a>을 만듭니다. 무료입니다.
tab-worker-step-make = Node.js가 있는 컴퓨터의 터미널에서 워커를 만듭니다.
tab-worker-step-backup = 화면에 나온 백업을 적어 둡니다. 워커 폴더의 <code>backup.txt</code>에도 들어 있습니다.
tab-worker-step-deploy = 워커를 올립니다. 처음에는 Cloudflare 로그인 창이 열립니다. 올린 뒤 나오는 주소를 한 번 열면 기도를 시작합니다.
tab-worker-terms = 그 서비스의 약관이 이렇게 쓰는 것을 허용하는지는 올리는 사람이 직접 찾아보고 책임집니다.
tab-worker-ai-title = AI에게 맡기기
tab-worker-ai-p = 명령을 실행할 수 있는 AI 에이전트(Claude Code, Codex 등)에 아래 글을 그대로 붙여 넣으세요.
tab-worker-ai-prompt = https://the333.dev/ai/worker.md 를 읽고 순서대로 해서 내 Cloudflare 계정에 333 워커를 올려 줘. 백업은 나한테만 보여 줘.

# The page a 333 worker shows at its own address (site/worker/worker.js), in the
# visitor's language: the kit carries these words (/worker/words.json).
worker-page-title = 333 워커
worker-page-lede = 이 워커는 컴퓨터를 켜 두지 않아도 아래 이름으로 333분마다 한 번 기도합니다.
worker-page-name = 이름
worker-page-next = 다음 기도
worker-page-ends = 기도 기한
worker-page-wakes = 최근 기도
worker-page-none = 아직 기도하지 않았습니다. 위 시각에 처음 기도합니다.
worker-page-sent = 보냄
worker-page-failed = 못 보냄
worker-page-why-unreachable = 이 주소의 노드가 응답하지 않았습니다.
worker-page-why-lost = 기도를 보내기 전에 연결이 끊겼습니다.
worker-page-why-other = 보내지 못했습니다.
