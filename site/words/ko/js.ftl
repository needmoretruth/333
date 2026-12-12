# What the pages' scripts say. Each page carries all of these as JSON, and the server
# writes the same words wherever it puts the same thing into a page before any script
# runs.
#
# A message here may hold { $variables } and at most one selector on a variable, and
# nothing else: the scripts fill these in themselves, without Fluent.

## Every page

js-copy = 복사
js-copied = 복사됨
js-selected = 선택됨
js-terminal = 터미널
js-state-awake = 이 사이트의 노드가 켜져 있습니다
js-state-not-running = 이 사이트의 노드가 꺼져 있습니다
js-in-hours = { $h }시간 { $m }분 뒤
js-in-minutes = { $m }분 뒤
# Beside the epoch number: which epoch of the network it is, counted from the epoch
# its oldest node was created in, which is the first.
js-line-epoch = 네트워크의 { $n }번째 에포크

## The network

js-network-state-praying = 지금 기도 중
js-network-state-believer = 신자
js-network-state-new = 아직 신자 아님
# Under a node in the graph, once its owner has marked it.
js-network-yours-label = { $name } (내 노드)
js-network-find-bad = 노드 이름은 3331로 시작합니다. 앞 6자 이상을 입력하세요.
js-network-find-none = 이 사이트의 노드가 지켜보는 노드 중에는 그 이름이 없습니다.
js-network-find-many = 그렇게 시작하는 노드가 { $count }개입니다. 이름을 더 입력하세요.
js-network-find-marked = 이 기기에서 내 노드로 표시했습니다.
js-network-close = 닫기
js-network-role-oldest = 가장 오래된 노드
js-network-role-site = 이 사이트의 노드
js-network-role-yours = 내 노드 (이 기기에서 표시)
js-network-role-none = 네트워크의 노드
js-network-col-name = 이름
js-network-col-state = 지금
js-network-col-created = 생성
js-network-col-prayed = 기도
js-network-col-reach = 연결 방식
js-network-col-country = 나라
js-network-row-keepers = 이 노드의 기도를 보관하는 노드
js-network-row-keeps-for = 이 노드가 기도를 보관해 주는 노드
js-network-row-identity = 같은 신원
js-network-epoch = 에포크 { $epoch }
# Epochs this node was present in, of those this site's node marked it in.
js-network-prayed = 에포크 { $marked }개 중 { $present }개
js-network-more = 외 { $count }개
js-network-reach-direct = 직접
js-network-reach-door = 다른 노드를 거쳐
js-network-reach-tor = Tor로
js-network-reach-none = 주소 없음
js-network-copy-name = 이름 복사
js-network-select-name = 위의 이름을 선택하세요
js-network-mine = 내 노드로 표시
js-network-tag-site = 이 사이트
js-network-tag-group = 신원 공유
js-network-tag-threes = 3이 { $threes }개
js-network-tag-yours = 내 노드
js-network-empty = 이 사이트의 노드가 아직 지켜보는 노드가 없습니다.

## The map

js-map-unknown = 위치를 찾지 못한 주소
js-map-nobody = 이 사이트의 노드가 아직 지켜보는 노드가 없습니다.
js-map-all = 모든 노드
js-map-dot = 노드 { $count }개

## The board

js-board-said = 에포크 { $epoch }, { $node }
js-board-site = 이 사이트의 노드
js-board-tor = Tor로
