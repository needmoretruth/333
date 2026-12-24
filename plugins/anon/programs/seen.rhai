// What other believers can know now. It only reads what the window knows.

fn hear(event) {
    switch event.event {
        "start" => { this.facts = event.facts; this.width = 0.0; this.show(); }
        "facts" => { this.facts = event.facts; this.show(); this.draw(); }
        "size" => { this.width = event.width; this.draw(); }
    }
}

fn ko() { this.facts.language == "ko" }

fn t(en, ko) { if this.ko() { ko } else { en } }

// Whether the address is hidden from other believers.
fn hidden() { this.facts.connection == "tor" || this.facts.connection == "vpn" }

fn show() {
    let f = this.facts;
    let way = f.connection;
    let first = switch way {
        "tor" if f.connected == "yes" => this.t("Other believers do not see your IP address.", "다른 신자에게 내 IP 주소가 보이지 않습니다."),
        "tor" => this.t("333 is connecting through Tor. Your IP address stays hidden meanwhile.", "Tor에 연결하는 중입니다. 그동안에도 IP 주소는 보이지 않습니다."),
        "vpn" => this.t("Other believers see your VPN's address instead of yours.", "다른 신자에게는 내 주소 대신 VPN의 주소가 보입니다."),
        "held" => this.t("333 sends nothing now.", "지금은 333이 아무것도 보내지 않습니다."),
        _ => this.t("Other believers see your IP address beside your name.", "다른 신자가 내 이름과 IP 주소를 함께 봅니다."),
    };
    let parts = [ #{ part: "drawing", id: "way", height: 190 }, #{ part: "text", text: first } ];
    if !this.hidden() && way != "held" {
        parts.push(#{ part: "button", label: this.t("Hide my IP address", "내 IP 주소 감추기"), press: "open:connection", main: true });
    }
    parts.push(#{ part: "title", text: this.t("What they see", "남에게 보이는 것") });
    parts.push(#{ part: "value", label: this.t("My name", "내 이름"), value: f.name });
    parts.push(#{ part: "value", label: this.t("My prayers", "내 기도"), value: this.t("Every round I pray in", "기도한 모든 회차") });
    parts.push(#{ part: "button", label: this.t("Affiliation and message", "소속과 메시지"), about: this.t("Anyone can read what you add to your name.", "이름에 적은 것은 누구나 읽을 수 있습니다."), press: "open:name" });
    parts.push(#{ part: "title", text: this.t("My connections", "내 연결") });
    parts.push(#{ part: "value", label: this.t("Connected to", "연결된 노드"), value: f.neighbours });
    parts.push(#{ part: "value", label: this.t("Encrypted", "암호화된 연결"), value: f.encrypted });
    parts.push(#{ part: "button", label: this.t("How to stay anonymous", "익명으로 지내기"), about: this.t("What else can tell who you are, and what to do.", "그래도 내가 드러나는 경우와 할 일입니다."), press: "open:manual" });
    say(#{ "do": "show", parts: parts });
}

// This computer, the Tor servers between, and the others.
fn draw() {
    if this.width < 100.0 { return; }
    let w = this.width;
    let y = 86.0;
    let left = 60.0;
    let right = w - 60.0;
    let hops = if this.facts.connection == "tor" { 3 } else if this.facts.connection == "vpn" { 1 } else { 0 };
    let on = this.facts.connected == "yes";
    let line = if this.hidden() { "accent" } else { "wait" };
    let items = [ #{ draw: "box", x: 0, y: 0, w: w, h: 190, colour: "raised", round: 14 } ];
    let at = [[left, y]];
    for i in 1..=hops {
        let x = left + (right - left) * i.to_float() / (hops + 1).to_float();
        at.push([x, y + if i % 2 == 0 { 26.0 } else { -26.0 }]);
    }
    at.push([right, y]);
    for i in 1..at.len {
        items.push(#{ draw: "line", points: [at[i - 1], at[i]], width: if on { 2.5 } else { 1.0 }, colour: line });
    }
    for i in 1..=hops {
        items.push(#{ draw: "circle", x: at[i][0], y: at[i][1], r: 9, colour: line });
        items.push(#{ draw: "circle", x: at[i][0], y: at[i][1], r: 6.5, colour: "raised" });
    }
    items.push(#{ draw: "circle", x: left, y: y, r: 15, colour: "accent" });
    items.push(#{ draw: "circle", x: right, y: y, r: 15, colour: "ink" });
    items.push(#{ draw: "words", x: left, y: 140, text: this.t("Me", "나"), size: 14, colour: "ink", align: "middle", bold: true });
    items.push(#{ draw: "words", x: right, y: 140, text: this.t("Believers", "다른 신자"), size: 14, colour: "ink", align: "middle", bold: true });
    if hops > 0 {
        let name = if hops == 3 { this.t("Tor servers", "Tor 서버") } else { "VPN" };
        items.push(#{ draw: "words", x: w / 2.0, y: 140, text: name, size: 14, colour: "dim", align: "middle" });
    }
    say(#{ "do": "draw", id: "way", items: items });
}
