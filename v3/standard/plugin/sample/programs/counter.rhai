// Runs while the window is open. `hear` is called with each event; what must
// last until the next event is kept in `this`.

fn hear(event) {
    switch event.event {
        "start" => {
            this.count = 0;
            this.facts = event.facts;
            say(#{ "do": "read", name: "count.txt" });
            this.draw();
        }
        "facts" => {
            this.facts = event.facts;
            this.draw();
        }
        "file" => {
            if event.text != () {
                this.count = parse_int(event.text);
                this.draw();
            }
        }
        "press" => {
            this.count += 1;
            say(#{ "do": "write", name: "count.txt", text: this.count.to_string() });
            this.draw();
        }
    }
}

fn draw() {
    let ko = this.facts.language == "ko";
    say(#{
        "do": "show",
        parts: [
            #{ part: "text", text: if ko { "지금 신자는 " + this.facts.believers + "명입니다." } else { "There are " + this.facts.believers + " believers now." } },
            #{ part: "value", label: if ko { "누른 횟수" } else { "Pressed" }, value: this.count.to_string() },
            #{ part: "button", label: if ko { "누르기" } else { "Press" }, press: "tell:add", main: true }
        ]
    });
}
