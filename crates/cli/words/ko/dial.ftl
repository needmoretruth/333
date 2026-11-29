### 주소가 말하는 길로 다른 노드에 닿기.

dial-no-answer = { $seconds }초가 지나도 답이 없음

dial-waking = Tor를 거쳐야 닿는 노드가 있어서 Tor를 켭니다. 처음에는 몇 초에서
    몇 분이 걸리고, 그동안은 아무 노드에도 묻지 않습니다.
    .keyword = 깨움

dial-unwoken = Tor가 켜지지 않았습니다: { $why }
    이번 에포크에는 어니언 주소를 건너뜁니다. 그 노드들이 답하지 않은
    것으로 기록하지 않습니다.
    .keyword = 못깨움

dial-connecting = { $address }에 연결하기
dial-without-tor = 이 클라이언트는 Tor 없이 빌드되어 { $address }에 연결할 수 없습니다
