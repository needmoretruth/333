// The Tor servers each connection goes through, and the button that leaves them for others.

fn hear(event) {
    switch event.event {
        "start" => { this.facts = event.facts; this.ways = []; this.width = 0.0; this.fresh = 0; this.show(); }
        "facts" => { this.facts = event.facts; this.show(); this.draw(); }
        "size" => { this.width = event.width; this.draw(); }
        "circuits" => {
            this.ways = event.circuits;
            if this.fresh > 0 && this.ways.len > 0 { this.fresh = 0; say(#{ "do": "tick", every: 0 }); }
            this.show();
            this.draw();
        }
        "press" => if event.id == "renew" {
            this.fresh = now();
            say(#{ "do": "new-circuits" });
            say(#{ "do": "tick", every: 1000 });
            this.ways = [];
            this.show();
            this.draw();
        }
        // They came back, or it was asked for so long ago that waiting says nothing.
        "tick" => if event.now > this.fresh + 60 { this.fresh = 0; say(#{ "do": "tick", every: 0 }); this.show(); }
    }
}

fn t(en, ko) { if this.facts.language == "ko" { ko } else { en } }

fn show() {
    let n = this.ways.len;
    let parts = [];
    if this.facts.connection != "tor" {
        parts.push(#{ part: "text", text: this.t("333 is not connected through Tor now.", "지금은 Tor로 연결하지 않습니다.") });
        parts.push(#{ part: "button", label: this.t("How 333 connects", "연결 화면 열기"), press: "open:connection", main: true });
        say(#{ "do": "show", parts: parts });
        return;
    }
    if n > 0 { parts.push(#{ part: "drawing", id: "ways", height: 300 }); }
    let text = if this.fresh > 0 {
        this.t("Making new circuits. It takes a few seconds.", "새 회로를 만드는 중입니다. 몇 초 걸립니다.")
    } else if n == 0 {
        this.t("No circuits yet. They appear the next time 333 connects.", "아직 회로가 없습니다. 333이 다음에 연결할 때 여기에 나타납니다.")
    } else {
        this.t("Each connection takes a way of its own, so no Tor server sees them together.", "연결마다 다른 길로 갑니다. Tor 서버 하나가 내 연결을 모두 볼 수 없습니다.")
    };
    parts.push(#{ part: "text", text: text });
    if n > 0 {
        parts.push(#{ part: "note", text: this.t("333 connects for a few seconds at a time. The ways open now are orange, the last ones taken are dim.", "333은 한 번에 몇 초만 연결합니다. 지금 열린 길은 주황색이고, 최근에 지나간 길은 흐린 색입니다.") });
        parts.push(#{ part: "button", label: this.t("Change all circuits", "회로 모두 바꾸기"), button: this.t("Change", "바꾸기"), about: this.t("The connections break for a few seconds and come back another way.", "연결이 몇 초 끊겼다가 새 길로 다시 이어집니다."), press: "tell:renew" });
        parts.push(#{ part: "title", text: this.t("Tor servers", "지나는 Tor 서버") });
        let rows = [];
        for way in this.ways {
            if rows.len < 24 { rows.push([way.hops[0], this.at(way, 1), this.at(way, 2)]); }
        }
        parts.push(#{ part: "table", head: [this.t("First", "첫째"), this.t("Second", "둘째"), this.t("Third", "셋째")], rows: rows });
        parts.push(#{ part: "note", text: this.t("The first server stays the same for weeks. That is how Tor protects you: a new one each time would sooner or later be one that watches.", "첫째 서버는 몇 주 동안 그대로입니다. 매번 바꾸면 언젠가 감시하는 서버를 만나게 되어 Tor가 일부러 바꾸지 않습니다.") });
    }
    say(#{ "do": "show", parts: parts });
}

fn at(way, i) { if way.hops.len > i { way.hops[i] } else { "" } }

// Me at the left, a server's place in each column, the believers at the right.
fn draw() {
    if this.width < 100.0 || this.facts.connection != "tor" { return; }
    let w = this.width;
    let h = 300.0;
    let items = [ #{ draw: "box", x: 0, y: 0, w: w, h: h, colour: "raised" } ];
    let left = 46.0;
    let right = w - 46.0;
    let middle = 128.0;
    let columns = [[], [], []];
    for way in this.ways {
        for i in 0..3 {
            let a = this.at(way, i);
            if a != "" && !columns[i].contains(a) && columns[i].len < 9 { columns[i].push(a); }
        }
    }
    // Those that are open over those that were.
    let lit = [[], [], []];
    for open in [false, true] {
        let shown = 0;
        for way in this.ways {
            if way.open != open { continue; }
            if shown >= 24 { break; }
            shown += 1;
            let points = [[left, middle]];
            for i in 0..3 {
                let k = columns[i].index_of(this.at(way, i));
                if k >= 0 { points.push([this.x(i), this.y(k, columns[i].len)]); }
                if k >= 0 && open { lit[i].push(k); }
            }
            points.push([right, middle]);
            items.push(#{ draw: "line", points: points, width: if open { 1.5 } else { 1.0 }, colour: if open { "accent" } else { "dim" } });
        }
    }
    for i in 0..3 {
        for k in 0..columns[i].len {
            items.push(#{ draw: "circle", x: this.x(i), y: this.y(k, columns[i].len), r: 6, colour: if lit[i].contains(k) { "accent" } else { "dim" } });
            items.push(#{ draw: "circle", x: this.x(i), y: this.y(k, columns[i].len), r: 4, colour: "raised" });
        }
    }
    items.push(#{ draw: "circle", x: left, y: middle, r: 13, colour: "accent" });
    items.push(#{ draw: "circle", x: right, y: middle, r: 13, colour: "ink" });
    items.push(#{ draw: "words", x: left, y: 262, text: this.t("Me", "나"), size: 14, colour: "ink", align: "middle", bold: true });
    items.push(#{ draw: "words", x: right, y: 262, text: this.t("Others", "신자들"), size: 14, colour: "ink", align: "middle", bold: true });
    items.push(#{ draw: "words", x: w / 2.0, y: 262, text: this.t("Tor servers", "Tor 서버"), size: 14, colour: "dim", align: "middle" });
    say(#{ "do": "draw", id: "ways", items: items });
}

fn x(i) { 46.0 + (this.width - 92.0) * (i + 1).to_float() / 4.0 }

// Few servers stand further from one another.
fn y(k, n) {
    let apart = if n < 6 { 44.0 } else { 24.0 };
    128.0 + (k.to_float() - (n - 1).to_float() / 2.0) * apart
}
