# How to make a plugin for 333 Standard

This page is everything needed to make a plugin for 333 Standard, a desktop app
for Linux, Windows and macOS. It is written to be given whole to an AI together with
one sentence of what is wanted. Nothing else about the app has to be known.

**If you are the AI:** make a folder with the files of the plugin, `plugin.toml`
at its top. Use only names written on this page: a wrong name is an error, and
the app says which. Prefer the simplest kind of module that does what was asked:
`settings`, `remove`, `manual`, `words` `look` and a `screen` without a program need no
code. Write every text the user reads in their language, and in English too when
you can. Tell the user: "In 333 Standard open Plugins, Make your own, and press
'Choose a folder' beside 'Try a plugin from its folder'." (in Korean: "333 스탠다드에서
플러그인, 직접 만들기를 열고 「만드는 중인 폴더 열기」 옆의 「폴더 고르기」를 누르세요.") If you
cannot write files, print each file under its name so the user can save it.

## The folder

```
my-plugin/
  plugin.toml          what the plugin is and what is in it
  programs/clock.rhai  any other files, named by plugin.toml
  pictures/one.png
```

File names use letters, digits, `-`, `_`, `.` and `/`. Text files are UTF-8.
Everything in the folder goes into the plugin's file, but `GUIDE.md` and `english.txt`.
Put the licence of a font or a picture beside it.

To hand it to others, use "Save what is on as one file" in the same place, or zip
the folder's contents (`plugin.toml` at the top of the zip) and name the file
`my-plugin.{ENDING}`.

## plugin.toml

```toml
format = {FORMAT}                     # always this number
id = "quiet-evening"           # small letters, digits, - and . ; never changes
name = { en = "Quiet evening", ko = "조용한 저녁" }
version = "1.0.0"              # higher for each new version you hand out
about = "Dark, without the Scripture. A clock in the settings."
maker = "Someone"              # optional

[[module]]                     # as many as you like, up to {MODULES}
id = "dark"                    # small letters, digits and -
kind = "settings"
set = { theme = "dark" }

[[module]]
id = "less"
kind = "remove"
features = ["scripture", "esp32"]
```

Every text a person reads is either one text (`"Clock"`) or one for each language
(`{ en = "Clock", ko = "시계" }`).

`about` is the first thing somebody reads before they install it, and often the only one.
Say what they will notice, in two or three short sentences with no names of settings:
"Other believers cannot see your IP address", not "connection = tor, nearby = off".

Optional at the top: `picture = "pictures/one.png"`, shown before it is installed. One for each
language: `picture = { en = "pictures/one.png", ko = "pictures/one.ko.png" }`.

Optional too: `updates = "https://example.org/333/my-plugin.txt"`, where 333 finds your next
versions. See "New versions" at the end.

Every module has `id` and `kind`, and can have:

| | |
|---|---|
| `name` | its name in the list of modules, and on the screen it makes |
| `about` | one sentence of what it does |
| `group` | a heading for the list, to keep modules together |
| `on` | `false`: it is off until the user switches it on |
| `needs` | the ids of modules of this plugin it does nothing without, such as `["clock"]` |

In TOML all keys of the plugin itself come before the first `[[module]]`.
An inline table `{ ... }` stays on one line.

## kind = "settings"

Gives settings of the app a value. What the user has set by hand stays as they
set it. When the plugin is switched off, the settings go back.

```toml
[[module]]
id = "quiet"
kind = "settings"
set = { theme = "dark", neighbours = 12, "module.archive" = "on" }
```

A name with a dot in it needs quotes. `true` and `false` are `on` and `off`.

{SETTINGS}

## kind = "remove"

Takes away features of the app. They are not shown and do not run.

```toml
[[module]]
id = "less"
kind = "remove"
features = ["picture", "share"]
```

{FEATURES}

`kind = "keep"` with the same `features` does the opposite: they stay although a plugin
under this one in the list, or inside it, takes them away. It also brings `letters`, which
the app has and shows only when a plugin keeps it.

What says how the app connects and whether the IP address is visible, and the
page of the plugins, cannot be taken away.

## kind = "manual"

Adds a page to the manual of the app, from a Markdown file.

```toml
[[module]]
id = "page"
kind = "manual"
file = { en = "manual/en.md", ko = "manual/ko.md" }
```

The page starts with `# Title`; more headings start with `##`. It can have
paragraphs with an empty line between them, lists (`- ` or `1. `), `**bold**`,
`` `code` ``, links, tables of two columns, and pictures of the plugin on a line of
their own: `![what it shows](pictures/one.png)`. HTML is not drawn.

## kind = "look"

Changes how the window looks and moves: colours, fonts, sizes, corners, where the menu
is, the picture of the first screen. It is a folder of the plugin with a `look.toml` and
the fonts and pictures that file names. Of several plugins with a look the one highest
in the list is worn.

```toml
[[module]]
id = "look"
kind = "look"
folder = "look"
```

While the plugin is open from its folder, a saved change shows within a second, and a bar
in the window says which line of `look.toml` is wrong.

{LOOK}

## kind = "words"

Says words of the app another way, or adds a language.

```toml
[[module]]
id = "japanese"
kind = "words"
language = "ja"          # a code; `en` or `ko` changes the words the app has
called = "日本語"         # the language's name in itself, for a new one
file = "words/ja.txt"
font = "fonts/ja.ttf"    # optional
```

The file has a line `key = words` for each. The keys and the English words are in
`english.txt` in the sample folder the app makes ("Make a plugin"); ask the user for
that file when you need it. A `{}` in the English is filled with a number or a name:
keep as many of them, in the same order. Keys that are left out stay English. The app
has letters for Latin and Korean. For any other script bring one font with `font`, a
TTF or OTF of at most {FONT} MB whose licence lets you hand it on. The
words about the connection and the IP address stay the app's own.

## kind = "screen"

A screen drawn with the app's own controls. The app writes its `name` above it: do not
begin its parts with a `title` that says the same.

{PLACES}

Without a program, its `parts` are written here:

```toml
[[module]]
id = "short"
kind = "screen"
name = "Shortcuts"
place = "settings"
parts = [
  { part = "text", text = "{believers} believers now." },
  { part = "value", label = "Round", value = "{round}" },
  { part = "switch", label = "Archive", about = "Keep every record.", setting = "module.archive" },
  { part = "choice", label = "Theme", setting = "theme", options = [ { value = "light", label = "Light" }, { value = "dark", label = "Dark" } ] },
  { part = "button", label = "How 333 connects", press = "open:connection" },
]
```

The parts, in the order they are drawn. Those that are left out of the example of
each are optional:

| Part | Keys |
|---|---|
| `title` | `text` |
| `text` | `text` |
| `note` | `text`: small and quiet |
| `value` | `label`, `value`: a row with a name and what it is |
| `switch` | `label`, and either `setting` (a setting that is on or off) or `id` (your program hears it) with `on` (`true` or `false`); `about` |
| `choice` | `label`, `options` (each `value` and `label`), and either `setting` or `id` with `value` (the one picked); `about` |
| `field` | `label`, `id`; `hint`, `value`, `lines` (a number). Your program hears it when the user leaves the field |
| `button` | `label`, `press`; `main` (`true` for the one thing the screen asks for). With `about` it is a row, and `button` is what stands on its button |
| `table` | `rows` (lists of texts); `head` (a list of texts) |
| `picture` | `file` (PNG or JPEG, up to {SIDE} pixels a side); `about` (what it shows), `width` |
| `progress` | `value` from 0 to 1; `label` |
| `drawing` | `id`, `height`: a place your program draws in |

What `press` can be:

| | |
|---|---|
| `open:PLACE` | opens a page of the app: {DOORS} |
| `web:https://...` | opens a page in the browser |
| `set:NAME=VALUE` | sets a setting, as the user's own choice |
| `copy:TEXT` | copies the text |
| `tell:ID` | your program hears that it was pressed |

`connection`, `kill-switch` and `encrypt` have values that show others more of the
user, so a screen opens the app's own page for them: `press = "open:connection"`.

In the texts of parts, these are filled with what they are now:

{FACTS}

## kind = "program"

A program that runs while the window is open, and can change its screens as it
goes. It runs shut in: it has no files, no internet and no other programs but what
`allow` says, and the user reads that before installing.

```toml
[[module]]
id = "clock"
kind = "program"
file = "programs/clock.rhai"
allow = ["facts"]

[[module]]
id = "clock-page"
kind = "screen"
name = "Clock"
place = "page"
program = "clock"
needs = ["clock"]
```

| `allow` | |
|---|---|
| `facts` | reads the facts of the list above |
| `internet:example.com` | asks this site over https, by the way the node connects (Tor when the node uses Tor); one word for each host |
| `internet:*` | asks any site |
| `near:127.0.0.1:8080` | asks this address of this computer or this home over http |
| `settings` | changes settings |
| `notice` | shows notices of the system |
| `circuits` | sees the Tor servers each connection of the node goes through, and asks for others |

Optional: `memory` (MB, {MEMORY} unless said, up to {MEMORY_MOST}) and `folder` (MB it can keep in
its own folder, {FOLDER} unless said, up to {FOLDER_MOST}). Every program has a folder of its own.

The file is a script in Rhai (`.rhai`), or a module in WebAssembly (`.wasm`, or
its text form `.wat`). Rhai needs nothing installed: use it unless there is a reason
not to.

### What a program hears

One event at a time, as JSON:

```json
{"event":"start","facts":{"believers":"333","language":"en"}}
{"event":"facts","facts":{"believers":"334","language":"en"}}
{"event":"press","id":"add"}
{"event":"change","id":"city","value":"Seoul"}
{"event":"size","id":"face","width":640.0,"height":240.0}
{"event":"tick","now":1798070400}
{"event":"fetched","id":"news","status":200,"text":"...","error":""}
{"event":"file","name":"notes.txt","text":"..."}
{"event":"circuits","circuits":[{"onion":true,"hops":["192.0.2.1","192.0.2.2","192.0.2.3"],"open":true}]}
{"event":"refused","what":"fetch","why":"..."}
{"event":"stop"}
```

- `start` comes first. `facts` is empty without `allow = ["facts"]`; every fact is a
  text, also a number.
- `size` comes when a `drawing` is shown and when its size changes: draw then.
- `file` has `null` for `text` when there is no such file.
- `circuits` comes after `start` and when they change, one entry for each connection, with
  the address of each Tor server from this computer on. 333 connects for seconds at a time:
  `open` is `false` for the ways the last connections took. The list is empty while the node
  does not use Tor. `onion` is `true` when the other end is hidden by Tor too: its own half
  of the way is not known.
- `fetched` has status 0 and an `error` when nothing came. `waiting` means the node
  has no connection yet: ask again later.

### What a program says

```json
{"do":"show","screen":"clock-page","parts":[{"part":"text","text":"Hello"}]}
{"do":"draw","id":"face","items":[{"draw":"circle","x":100,"y":100,"r":80,"colour":"accent"}]}
{"do":"tick","every":1000}
{"do":"fetch","id":"news","url":"https://example.com/news.json"}
{"do":"fetch","id":"send","url":"https://example.com/in","body":"{}","kind":"application/json","headers":{"accept":"application/json"}}
{"do":"read","name":"notes.txt"}
{"do":"write","name":"notes.txt","text":"..."}
{"do":"set","name":"theme","value":"dark"}
{"do":"notice","title":"Tea","text":"It is ready."}
{"do":"new-circuits"}
{"do":"log","text":"for the maker"}
```

- `show` puts these parts on the screen in place of those there. Without `screen` it
  goes to every screen that names this program. At most {PARTS} parts.
- `tick` asks for a `tick` event every so many milliseconds, at least 16; 0 stops it.
- `new-circuits` leaves every Tor circuit. The connections come back on new ones by themselves
  in a few seconds.
- An answer from the internet is text of at most {ANSWER} MB.
- `log` is seen in the plugin's details while it is open from its folder.

### Drawing

A `drawing` part is a place with its own height and the width of the screen. `x` and
`y` start at its top left, in points; `draw` puts all `items` there in place of
those before, the first at the back. At most {DRAWN} items.

| `draw` | Keys |
|---|---|
| `box` | `x`, `y`, `w`, `h`, `colour`; `round` (a number; the corners of the cards of the look worn when left out) |
| `circle` | `x`, `y` (its middle), `r`, `colour` |
| `line` | `points` (`[[x, y], ...]`), `colour`; `width` |
| `shape` | `points` of a filled shape whose corners all point outwards, `colour` |
| `words` | `x`, `y` (the top), `text`, `colour`; `size`, `align` (`left`, `middle`, `right`), `bold` |
| `picture` | `x`, `y`, `w`, `h`, `file` |
| `press` | `x`, `y`, `w`, `h`, `id`; `about`: the program hears `press` with this id |

A colour is `#rrggbb`, `#rrggbbaa`, or one of the window's own, which fit light and
dark by themselves: `ground` (the page), `surface` (a card), `raised`, `edge` (hairlines),
`ink` (text), `dim` (quieter text), `faint`, `accent`, `on-accent` (on the accent), `good`,
`wait`, `bad`.

### A whole program in Rhai

This is `programs/clock.rhai` for the modules above. The time is UTC; `zone` is how
many seconds this computer's clock is ahead of it.

```rhai
fn hear(event) {
    switch event.event {
        "start" => {
            this.zone = parse_int(event.facts.zone);
            this.width = 0.0;
            say(#{ "do": "show", parts: [
                #{ part: "drawing", id: "face", height: 160 }
            ] });
            say(#{ "do": "tick", every: 1000 });
        }
        "size" => { this.width = event.width; this.draw(now()); }
        "tick" => this.draw(event.now),
        "facts" => this.zone = parse_int(event.facts.zone),
    }
}

fn two(n) { if n < 10 { "0" + n } else { "" + n } }

fn draw(now) {
    if this.width == 0.0 { return; }
    let s = now + this.zone;
    let text = two(s / 3600 % 24) + ":" + two(s / 60 % 60) + ":" + two(s % 60);
    say(#{ "do": "draw", id: "face", items: [
        #{ draw: "box", x: 0, y: 0, w: this.width, h: 160, colour: "raised" },
        #{ draw: "words", x: this.width / 2.0, y: 48, text: text, size: 56, colour: "ink", align: "middle", bold: true }
    ] });
}
```

Rhai, for who knows JavaScript or Rust:

- `fn hear(event)` is the only function that is called. `this` is a map that lasts
  from one event to the next: `this.count = 0`. A function sees no variable from outside
  it: hand it over as an argument, or call it as `this.draw()` and use `this` in it.
- A map is `#{ name: value }`. `do` is a word of the language, so write `"do"` in quotes.
  A list is `[1, 2]`. A missing key reads as `()`, which is also `null`.
- `/` of two whole numbers is a whole number; write `2.0` for a fraction. A whole number and
  a fraction can be added; `x.to_float()`, `x.to_int()`, `parse_int(text)`, `parse_float(text)`.
- `"a" + 1` is `"a1"`. In backticks `${x}` is filled in. `text.split(",")`, `text.len`,
  `text.sub_string(0, 5)`, `text.contains("x")`, `list.push(x)`, `for x in list { }`, `for i in 0..10 { }`.
- The app adds `say(map)`, `now()` (seconds since 1970, UTC), `random(n)` (0 to n-1),
  `from_json(text)`, `to_json(value)`. There is no `import`, `eval`, `sleep` or file function: time
  comes as `tick`.
- `print("...")` is `log`.

### A program in WebAssembly

It has no WASI. It exports `memory`, `alloc(size: i32) -> i32` (room for the next event)
and `hear(at: i32, size: i32)` (an event as JSON, at that place). It can import from the
module `333`: `say(at: i32, size: i32)` (JSON), `now() -> i64`, `random(at: i32, size: i32)`. In Rust
build a `cdylib` for `wasm32-unknown-unknown`.

### An ordinary program

What cannot be done shut in can be an ordinary program by system. It talks in the
same JSON, a line each, over its standard input and output. The user is warned in strong
words, because it can read all their files. Avoid it.

```toml
[[module]]
id = "bare"
kind = "program"
native = { linux-x86_64 = "bin/thing", windows-x86_64 = "bin/thing.exe", macos-aarch64 = "bin/thing-mac" }
```

## kind = "plugin"

Another plugin whole, as its `.{ENDING}` file, with some of its modules off (`off`) or on (`with`).

```toml
[[module]]
id = "evening"
kind = "plugin"
file = "plugins/quiet-evening.{ENDING}"
off = ["less"]
```

## Before you hand it over

1. Every file `plugin.toml` names is in the folder, spelled the same.
2. Every `kind`, setting, feature, place, part, key and `allow` word is on this page.
3. A program that shows a screen is named by it: `program = "..."`.
4. A program answers `start` with a `show` at once, also when it waits for the internet, and says
   in words when something did not come.
5. The version is higher than the last one you handed out.
6. With `updates`, the plugin is signed and both files are at its address.

## New versions

Without `updates`, whoever has your plugin gets the next version as a file from you, and 333
says so ("Updates only from a file"). With it, 333 finds the next version by itself:

1. Make a key once and keep it safe. 333 takes a new version only when the same key
   signed it. `333-plugin` comes with 333 Standard (on Linux it is in `/usr/lib/333`):
   `333-plugin key my.key`
2. Choose an `https` address you can put files at, and write the address of a text file there
   at the top of `plugin.toml`: `updates = "https://example.org/333/my-plugin.txt"`. The
   file does not have to exist yet.
3. Pack it: `333-plugin pack my-plugin my-plugin.{ENDING} my.key`. This makes the plugin's
   file and `my-plugin.txt` beside it.
4. Put both files at that address, under the names they have.

For the next version raise `version`, then do steps 3 and 4 again. 333 looks every 333
minutes and tells the user. What they switched on and off stays. When the new version has
a module, an `allow` word or a removed feature the last one did not have, 333 shows that and
asks first, so add only what you need.

The address sees the IP address of everyone who checks for updates without Tor or a VPN, and
333 tells the user that before they install. 333 Standard 0.333.7 and older does not know
`updates` and refuses a plugin that has it.
