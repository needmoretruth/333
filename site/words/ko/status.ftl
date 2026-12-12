# Status: the network now, how it has been one epoch at a time, and this site's machine.

status-meta-title = 상태 | 333
status-meta-description = 333 네트워크의 지금 상태와 에포크별 기록입니다. 신자, 지금 기도 중인 노드, 이 사이트의 노드와 서버가 계속 돌았는지 볼 수 있습니다.
status-heading = 상태
status-lede = 이 사이트의 노드가 15초마다 네트워크를 확인하고 에포크마다 한 번 숫자를 기록합니다.
status-now-title = 지금
status-site-node = 이 사이트의 노드
status-site-running = 실행 중
status-site-stopped = 꺼져 있음
status-time-title = 지난 기록
status-time-lede = 에포크가 끝나기 직전에 이 사이트의 노드가 확인한 숫자를 에포크마다 하나씩 그렸습니다. 선이 끊긴 곳은 기록이 없는 에포크입니다.
status-chart-recent-title = 최근 333 에포크
status-chart-all-title = 전체 기록
# Under each chart, the same numbers as text. Every $variable is a number or a date
# (YYYY-MM-DD, UTC), or a dash when there is none.
status-chart-summary = 에포크 { $first }부터 { $last }까지, { $from }부터 { $to }까지. 신자: 최저 { $believers_low }, 최고 { $believers_high }, 최근 { $believers_latest }. 지금 기도 중: 최저 { $praying_low }, 최고 { $praying_high }, 최근 { $praying_latest }.
status-chart-too-few = 이 기간에 기록된 에포크가 두 개보다 적어서 아직 그래프를 그릴 수 없습니다.
status-machine-title = 이 사이트의 서버
status-release = 릴리스
status-deployed = 배포
status-observed = 노드 마지막 확인
status-age = { $unit ->
    [seconds] { $n }초 전.
    [minutes] { $n }분 전.
    [hours] { $n }시간 전.
   *[days] { $n }일 전.
}
status-observed-running = 실행 중이었습니다.
status-observed-not-running = 실행 중이 아니었습니다.
status-uptime = 서버 가동 시간
status-uptime-value = { $days }일 { $hours }시간
status-elsewhere = 모든 노드와 <a href="{ $base }/network#map">노드가 있는 곳의 지도</a>는 <a href="{ $base }/network">네트워크 페이지</a>에 있습니다.
status-json = 프로그램에서 쓰려면 <a href="/api/status">/api/status</a>에서 같은 숫자를 받을 수 있습니다.
