### `333 serve`: 에포크마다 다른 노드와 주고받고, 뽑힌 상대에게 묻기.

hours-asking-failed-gathering = 이 노드가 건넬 것을 모으는 중: { $why }
    .keyword = 실패

hours-asking-quiet = { $address }: { $why }
    .keyword = 무응답

hours-asking-unended = 주고받기가 { $time } 안에 끝나지 않아 기다리지 않고 넘어갑니다
    .keyword = 미완

hours-asking-reading-address = 상대의 주소를 읽는 중
hours-asking-exchanging-heartbeats = 하트비트를 주고받는 중
hours-asking-trading = 진술을 주고받는 중
hours-asking-putting = 질문을 던지는 중
hours-asking-sealing-presenting = 이 노드가 할 말에 서명하는 중
hours-asking-saying-what-for = 찾아온 이유를 말하는 중
hours-asking-sealing-silence = 답이 없었다는 것에 서명하는 중

hours-asking-no-answer = 답이 없음
hours-asking-did-not-answer = { $address }이(가) 답하지 않음
hours-asking-did-not-finish = { $address }이(가) 하트비트를 마치지 않음
hours-asking-neither = { $address }이(가) 묻지도 끊지도 않음
hours-asking-within = 허용된 { $seconds }초 안에 { $what }
hours-asking-nothing-within = 허용된 { $seconds }초 안에 아무것도 없음

hours-asking-going = 밖에서 이 노드에 연결할 수 없어서, 이번 에포크에 이 노드에게
    묻도록 뽑힌 { $drawn }명을 이 노드가 찾아갑니다. 누가 뽑혔는지는
    에포크와 키로 정해지므로 묻지 않아도 압니다.
    .keyword = 찾아감

hours-asking-unknown-drawn-by = 이 노드에게 묻도록 뽑힌 노드의 주소를 모릅니다
    .keyword = 모름

hours-asking-unasked = 에포크 { $epoch }: { $why }
    .keyword = 미질문

hours-asking-drawn = 에포크 { $epoch }, { $asked }명에게 묻습니다. 고른 사람은 없습니다.
    에포크와 키로 정해지고, 어느 기계에서나 같습니다.
    .keyword = 추첨

hours-asking-unknown-drawn-to-ask = 물을 상대로 뽑힌 노드의 주소를 모릅니다
    .keyword = 모름

hours-asking-unheard = 에포크 { $epoch }: { $why }
    .keyword = 못들음

hours-asking-witness = 에포크 { $epoch }, { $prover }이(가) 답했습니다
    .keyword = 증언

hours-asking-silence = 에포크 { $epoch }: { $why }
    .keyword = 침묵

hours-asking-going-to-plain = 이번 에포크에 이 노드에게 묻도록 뽑힌 { $drawn }명은 일반 주소만 알려져
    있어서 Tor를 안 쓸 수도 있고, 그러면 어니언 주소로 오지 못합니다.
    그래서 이 노드가 찾아갑니다.
    .keyword = 찾아감

hours-asking-waiting-for = 에포크 { $epoch }: 물을 상대가 어니언 주소로만 알려져 있습니다. 이 노드는
    Tor를 쓰지 않으므로 그 노드가 이리로 찾아옵니다.
    .keyword = 기다림

hours-asking-not-trading-unseen = 어니언 주소의 노드와는 주고받지 않습니다. 이 노드는 Tor를 쓰지 않고,
    그 노드들이 이리로 와서 주고받습니다.
    .keyword = 건너뜀
