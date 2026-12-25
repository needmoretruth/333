# The look of 333 Standard

A look is a folder that changes how 333 Standard, the desktop window, looks and
moves: its colours, fonts, sizes, corners and lines, where the menu is, the picture
of the first screen and its light. It is values and files, no program. It cannot
change what the node does, and it cannot take away or reword what the window says
of the connection.

The app's own look is written in this same format
(`v3/standard/looks/standard/look.toml`), and `plugins/anon/look` is a whole other
one.

## 1. The folder

```text
my-look/
  look.toml        every value; the only file that must be there
  Some-Font.ttf    the fonts and pictures look.toml names
  LICENSE-Some-Font.txt
```

Every file is named by its place in the folder, with `/` between folders. A path
that leads out of the folder, by `..`, from the root or by a link, is refused.
Put the licence text of each font and picture beside it. A font must be free to hand
on: the SIL Open Font License, Apache-2.0 and the like.

## 2. Trying it

```text
333-standard --check-look my-look    says what is wrong, and where; exit code 0 when nothing is
333-standard --look my-look          opens the window in it, this time only
333-standard --wear my-look          the same, and asks whether to keep it
333-standard --look standard         opens the window in the app's own look
```

While the window is open with `--look` or `--wear`, a saved change of any file in
the folder shows within a second. Ctrl+Shift+L (Cmd+Shift+L on a Mac) goes to the
app's own look and back at any time.

No file can break the window. A value that is missing is the app's own. A value that
is wrong is the app's own too, and the window and `--check-look` say which line it is
on. A file that is not TOML at all changes nothing. A look the window closed under
is not put on again by itself.

## 3. The file

`look.toml` is TOML 1.0, UTF-8, at most 128 KB. Its first value is the number of
the format:

```toml
format = 1
```

An app that knows only an older format says so and uses what it knows.

Leave out what you do not want to change. **A look that changes the colours should
give all of them, for the light theme and the dark one**: the reader picks the theme,
and a colour left out is the app's own warm grey or orange.

### 3.1 `[light]` and `[dark]`: colours

The same keys in both. A colour is `"#rrggbb"`. The three marked * may also be
`"#rrggbbaa"` and let what is under them through.

| Key | What it colours | Light, the app's own | Dark |
| --- | --- | --- | --- |
| `page` | the ground of every page | `#f4f3f1` | `#1a1614` |
| `card` | cards, and what lies over a page | `#fdfcfb` | `#25211e` |
| `fill` * | fields, small buttons, trays | `#e7e6e4` | `#f2ece40f` |
| `fill-strong` * | the same, pointed at | `#dcdbd9` | `#f2ece41c` |
| `line` | hairlines around cards and between rows | `#d7d6d4` | `#36322f` |
| `line-strong` | stronger lines, the line across the top | `#b9b7b5` | `#504c48` |
| `line-control` | the edge of a field or a mark not picked | `#848280` | `#827d78` |
| `text` | text | `#181614` | `#f2ece4` |
| `text-soft` | explanations | `#48443f` | `#bfb8b0` |
| `text-faint` | the quietest text, lights that are off | `#706e6c` | `#9c9691` |
| `text-inverse` | text on a ground of the colour `text` | `#f4f3f1` | `#1a1614` |
| `accent` | the one thing a screen asks for, a switch that is on | `#fe7303` | `#fe7303` |
| `accent-line` | the edge of that | `#e53c01` | `#fe5401` |
| `accent-text` | words and links in the accent, on `page` and `card` | `#a33007` | `#fe970f` |
| `on-accent` | text on the accent | `#1c1208` | `#1c1208` |
| `accent-glow` * | selected text, light around the accent | `#fe730333` | `#fe970f4d` |
| `focus` | the ring around what the keyboard is on | `#e53c01` | `#fe970f` |
| `picked` | the ground of the picked one of a few | `#ffffff` | `#45413e` |
| `picked-line` | its edge | `#747270` | `#938d88` |
| `wait-text`, `wait-fill`, `wait-line` | words that say wait: text, ground, edge | `#84610d`, `#faf2e2`, `#f4e0b2` | `#f0cc6e`, `#3e3422`, `#6e5829` |
| `bad-text`, `bad-fill` | words that say something is wrong | `#b42d35`, `#fae5e4` | `#ef9a9e`, `#3e2624` |
| `good-dot`, `wait-dot`, `bad-dot` | the state lights | `#2fbf71`, `#e5b23c`, `#e5484d` | `#2fbf71`, `#e5b23c`, `#e5484d` |

And, still in `[light]` and `[dark]`:

| Key | Value |
| --- | --- |
| `planes` | five colours, the accent from its lightest to its deepest: the faces of the button when `accent = "planes"`, and the lights of the picture |
| `shadow` | the shadow of a card: a list of up to four `{ inside, x, y, blur, spread, colour }`; `[]` for none |
| `button-shadow`, `button-shadow-pressed` | the same for the main button |
| `page-light` | `[core, wide]`, each 0 to 0.4: the wash of the accent at the top left of a page; `[0, 0]` for none |

Text must be readable: a contrast of 4.5 to 1 (WCAG 2.2) for `text`, `text-soft`,
`text-faint`, `accent-text`, `wait-text` and `bad-text` on `page` and on `card`, for
`text` on `fill`, `fill-strong` and `picked` too, for `text-soft` on `fill`, for
`text-inverse` on `text` and for `on-accent` on `accent`; 3 to 1 for `focus`. With
`accent = "planes"`, `on-accent` must be readable on the middle three planes. What is
not is moved toward black or white until it is, and said.

A shadow: `{ x = 0, y = 2, blur = 8, spread = 0, colour = "#00000022" }`. `inside`
is `true` for a shadow or a light edge within the box; numbers left out are 0.

### 3.2 `[light.picture]` and `[dark.picture]`: colours of the picture

All may be left out: they are then taken from the theme's colours, which most often
is what you want.

For `kind = "lights"`:

| Key | What it colours | Left out |
| --- | --- | --- |
| `ground` | the ground of the first screen | `page` |
| `deep`, `bright` | a light, from its deepest to its brightest | the 4th and 2nd of `planes` |
| `heart` | the middle of a hot light | the 1st of `planes` |
| `off`, `mine-off` | a light that is off, and this node's | `text-faint` |
| `seat`, `seats` | an empty place, and how strongly it shows (0 to 1) | `text`, 0.18 |
| `haze` | light added to the ground around the figure: `[red, green, blue]`, each 0 to 0.4 | `[0, 0, 0]` |
| `tray` *, `pill` *, `pill-line` *, `pill-text` | the switch under the picture: its ground, the picked half, its edge and its text | `fill`, `card`, `picked-line`, `text` |
| `quote` | the prayer under the title | `accent-text` |

On a dark ground glows are light added to it; on a light ground they are a tint. A
`haze` belongs to a dark ground.

For `kind = "pillars"`:

| Key | What it colours | Left out |
| --- | --- | --- |
| `pillar` | a believer's pillar | `text-soft` |
| `tip` | its top, lit | `accent` |
| `mine` | the pillar and the way of this node's prayer | `accent` |
| `heart` | the hottest point of a lit top | the 1st of `planes` |
| `ground` | lines and places of the ground | `text-faint` |

### 3.3 `[size]`

In points.

| Key | What it sizes | From, to | The app's own |
| --- | --- | --- | --- |
| `text` | text of rows and pages | 13, 22 | 16 |
| `label` | explanations, small buttons, menus | 12, 20 | 14 |
| `small` | second lines, state words | 12, 18 | 13 |
| `section` | the name over a card | 14, 30 | 18 |
| `figure` | large figures | 20, 60 | 32.8 |
| `title` | the title of a step | 16, 44 | 20.24 |
| `page-title` | the title of a page | 18, 48 | 28 |
| `sentence` | the sentence under the picture: `[wide window, narrow window]` | 18, 48 | `[32, 24]` |
| `row` | the height of a row | 48, 88 | 56 |
| `control` | the height of buttons and fields | 44, 60 | 44 |
| `control-small` | the height of small ones | 34, 52 | 36 |
| `header` | the height of the header and of the line across the top | 48, 88 | 60 |
| `section-gap` | the room between sections | 16, 72 | 32 |
| `card-margin` | the room at the sides inside a card | 14, 36 | 20 |
| `page-width` | the widest a page grows | 560, 960 | 704 |
| `line` | the width of hairlines | 0.5, 3 | 1 |

### 3.4 `[corner]`

| Key | Value | The app's own |
| --- | --- | --- |
| `style` | `"round"` or `"cut"` | `"round"` |
| `cut` | with `"cut"`, which corners are cut off: a list of `"top-left"`, `"top-right"`, `"bottom-right"`, `"bottom-left"` | |
| `card`, `button` | the radius or the cut, 0 to 28 | 16, 12 |
| `small` | the same for small buttons and tags, 0 to 18 | 8 |

### 3.5 `[font]`

Four lists: `text`, `medium` (buttons), `strong` (titles) and `mono` (names of nodes,
addresses). The first font of a list that has a letter draws it. Behind each list
the app puts the look's `text` fonts and then its own, so a font without Hangul or
without `·` still shows everything. A list left out is the look's `text`.

```toml
[font]
text = ["Body-400.ttf"]
medium = [{ file = "Body-Variable.ttf", weight = 500 }]
strong = [{ file = "Body-Variable.ttf", weight = 700, shift = 0.03 }]
mono = ["app:mono"]
```

An entry is the name of a TTF or OTF file, or a table: `file`; `weight`, 1 to 1000,
of a variable font; `shift`, -0.5 to 0.5, how far down its letters are moved for
their size. The app sets the letters of all fonts of a list on one line, so `shift` is
hardly ever needed. `"app:text"`, `"app:medium"`,
`"app:strong"` and `"app:mono"` are the app's own (IBM Plex Sans with IBM Plex Sans
KR, and Liberation Mono). A font is at most 24 MB, all together 48 MB. WOFF is not
read.

The window is in English or Korean. Without Hangul of your own, Korean shows in the
app's IBM Plex Sans KR.

### 3.6 `[frame]`: how the window is laid out

Each is one of the kinds the app has. Any of them goes with any other.

| Key | Kinds (the app's own first) |
| --- | --- |
| `menu` | `"top"`: words in a header beside the logo. `"side"`: down the left of a wide window, along the foot of a narrow one. `"bottom"`: along the foot of every window |
| `connection` | `"words"`: said in the words of the first screen and on the page of the connection. `"line"`: also in a line across the top of every page, broken where the connection is |
| `rows` | `"card"`: the rows of a section on a card. `"rail"`: on the bare page, along a line down their left. `"plain"`: on the bare page |
| `heads` | `"card"`: a page's name over its first card. `"large"`: large at the top. `"drawing"`: large, with a drawing of the node's own figures under it |
| `marks` | `"round"` or `"square"`: switches, marks, state lights |
| `accent` | `"planes"`: the main button in the five `planes`, like cut glass. `"flat"`: in `accent` |
| `emphasis` | `"weight"`: words that matter are heavier. `"ink"`: they are darker than the text around them, for a font of one weight |
| `sentences` | `"full"`: the first screen explains itself. `"short"`: it says what is so now, and the rest is behind the question "What is 333?" |

### 3.7 `[three]`: the 3 of the figure

The first screen draws 333 out of 333 places. Its 3 comes from a font of the folder:

```toml
[three]
font = "Display-Bold.ttf"    # or { file = "...", weight = 800 }
between = 0.12               # the room between two 3s for their height, 0.03 to 0.5
narrow = 1                   # its width times this, 0.5 to 1.5
```

Or from `outline`, one closed line in units of your own, written as the `d` of an SVG
path. Then `font` is left out. The 3 must have room for 111 places in three rows
along its stroke: a bold, simple 3 is read best, and a thin or an ornate one is
refused.

### 3.8 `[picture]`: the first screen

`kind = "lights"`: each believer who prays is a light in the figure 333.

| Key | Value | The app's own |
| --- | --- | --- |
| `waits` | who has not prayed yet stands `"around"` the figure, or `"in-place"`, dark | `"around"` |
| `drag` | `"pull"`: a light can be pulled and springs back; `"none"` | `"pull"` |
| `shape` | `"round"` or `"square"` | `"round"` |
| `size` | how large a light is, 0.5 to 1.8 | 1 |
| `glow` | how strong its glow is, 0 to 1.5 | 1 |

`kind = "pillars"`: the figure lies on the ground, and each believer is a pillar on
it, as high as it prayed often.

| Key | Value | Left out |
| --- | --- | --- |
| `drag` | `"turn"`: the ground turns with the pointer; `"none"` | `"turn"` |
| `wide`, `narrow` | where it is seen from in a wide window and a narrow one: `[turn, tilt, distance]`, -1.2 to 1.2, 0.35 (low) to 1.4 (from above), 1.8 to 8 | `[-0.36, 0.8, 2.75]`, `[-0.86, 0.86, 3.1]` |
| `height-few`, `height-many` | how high the highest pillar is among a few and in a crowd, 0.05 to 1 | 0.62, 0.15 |

Both move by:

| Key | Value | From, to | Lights, pillars |
| --- | --- | --- | --- |
| `flight` | seconds a prayer is on its way | 0.2, 4 | 1.15, 1 |
| `after` | seconds until the next one leaves | 0, 1 | 0.14, 0.1 |
| `arrival` | seconds an arrival glows | 0.1, 4 | 0.9, 1.4 |
| `spring` | how hard a light is drawn to its place | 4, 160 | 46, 52 |
| `still` | how soon it comes to rest | 2, 24 | 7.4, 7 |

`still` near twice the root of `spring` comes to rest without swinging. Where the
system asks for less movement, none of this moves.

### 3.9 `[image]`: a picture behind the pages

```toml
[image]
light = "paper.svg"
dark = "night.svg"
strength = [0.5, 0.4]   # how much of it shows in the light theme and the dark, 0 to 1
fit = "cover"           # once across the window, or "tile": side by side at its own size
clear = 0.6             # how far it steps back under words on the bare page, 0 to 1
```

One of the two may be left out. An SVG is at most 256 KB and has no text, images,
filters, masks, patterns, styles in `<style>`, or `<use>`: only shapes, paths and
gradients. A PNG is at most 8 MB and 2560 pixels a side; as a tile it is drawn at two
pixels a point. Where the picture would make text hard to read its strength is
lowered, and said: a picture close to the colour of `page` can be strong, one of high
contrast cannot.

### 3.10 `[words.en]`, `[words.ko]` and the others: what the picture is called

A look whose picture is no longer what the app's sentence says of it says it itself.
Each is one line of at most 240 letters, and has as many `{}`, for a number, as here.
Left out, the app's sentence stands.

| Key | `{}` | Says |
| --- | --- | --- |
| `light` | 0 | what one light or pillar is |
| `light-mine` | 0 | the same where only this node's prayers show |
| `late` | 1 | how many have not prayed yet |
| `late-one` | 0 | that one has not |
| `sample` | 1 | how many of the believers the picture shows |
| `path` | 0 | what the line of this node's prayer is; `"pillars"` only |

The name after the dot is the language: `en`, `ko`, `de`, `es`, `eo`, `fr`, `ru`, `ja`,
`zh-Hans`, `zh-Hant`. In one that is left out the app's own sentence stands, so give at
least English and Korean. Say what is seen, not more: for lights that are square, "Each
square is the prayer of one believer this round."

## 4. A whole one

Every key of the colours, and of the rest only what changes.

```toml
format = 1

[light]
page = "#eef1f0"
card = "#fafcfb"
fill = "#dfe5e3"
fill-strong = "#cfd8d5"
line = "#ccd6d3"
line-strong = "#a9b8b4"
line-control = "#6c7f7a"
text = "#13211e"
text-soft = "#42544f"
text-faint = "#566862"
text-inverse = "#eef1f0"
accent = "#0b6b57"
accent-line = "#0a5a49"
accent-text = "#0a5f4e"
on-accent = "#ffffff"
accent-glow = "#0b6b5740"
focus = "#13211e"
picked = "#cddbd6"
picked-line = "#6c7f7a"
wait-text = "#6d4d00"
wait-fill = "#f3e8c6"
wait-line = "#cdb15c"
bad-text = "#a3231b"
bad-fill = "#f4dad6"
good-dot = "#1f7f5c"
wait-dot = "#b98500"
bad-dot = "#cf3024"
planes = ["#5fc3aa", "#1f8a71", "#0b6b57", "#095a49", "#06443a"]
shadow = [{ y = 1, blur = 2, colour = "#13211e14" }]
button-shadow = []
button-shadow-pressed = []
page-light = [0, 0]

[dark]
page = "#0b1211"
card = "#121c1a"
fill = "#1a2725"
fill-strong = "#253633"
line = "#22312e"
line-strong = "#3d524d"
line-control = "#66807a"
text = "#e6efec"
text-soft = "#a3b5b0"
text-faint = "#869993"
text-inverse = "#0b1211"
accent = "#5fd3b6"
accent-line = "#5fd3b6"
accent-text = "#6fdcc0"
on-accent = "#0b1211"
accent-glow = "#5fd3b644"
focus = "#c9f3e7"
picked = "#253633"
picked-line = "#66807a"
wait-text = "#f0c65a"
wait-fill = "#231e10"
wait-line = "#5f5020"
bad-text = "#ff8a7d"
bad-fill = "#2d1614"
good-dot = "#6fc9a0"
wait-dot = "#e8b33c"
bad-dot = "#ff5a48"
planes = ["#d3fff2", "#93ead4", "#5fd3b6", "#37a98d", "#1b6d5a"]
shadow = []
button-shadow = []
button-shadow-pressed = []
page-light = [0, 0]

[dark.picture]
haze = [0.02, 0.1, 0.08]

[corner]
card = 4
button = 4
small = 3

[frame]
menu = "bottom"
rows = "plain"
heads = "large"
accent = "flat"

[picture]
kind = "lights"
waits = "in-place"
drag = "none"
glow = 1.3
```

## 5. What to look at

Open the window at its usual size and as narrow as it goes, in the light theme and
the dark one, in English and Korean. Go to every page of the menu. Look at the main
button (the first step of a new home has one), at a switch that is on, and at the
first screen while the node is off: that is when most words are there.

## 6. What a look cannot do

It cannot hide or reword the connection, whether others can see this computer's
address, warnings, or how to leave the look; the bar that says a look is wrong or on
trial is always the app's own. A look that is not kept gives way to the one worn before it,
a plugin's or the user's. One that is kept while a plugin brings another stays over the
plugin's until that plugin is switched off or taken away. It carries no program: another drawing than the kinds
above is the work of a module.
