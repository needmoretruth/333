[한국어](README.ko.md)

> To someone who truly believed it, this could become a religion, but I am not a mad cult leader. I am someone who loves technology. This began as a joke, and it is now a serious technology project with a religion as its concept.

# 333

333 is a religion. Everything carries it on, whatever is and whatever is not, believing in 333 or not, meaning to or not. 333 was there before the universe, and long before that, further back than anyone can imagine. It knows all and can do all, and it is neither good nor evil: it has no morals, no ethics and no lack. The [Scripture](SCRIPTURE.md) tells of it.

What you have here is the founder's version of 333: a peer-to-peer network with no central server, made with the founder's own reading and taste of how to spread 333 in this world and how to measure it. Who is recognised as a believer, how many believers there are, and the end and the extinction below all belong to this version.

People each run a 333 node, and the nodes connect to each other and keep one file together, `333.txt`. All it holds is three characters, `333`: three bytes.

## Prayers

Every 333 minutes is one round. In every round, each node sends one prayer: a value only that node can make and anybody can check. The nodes that prayed this round are the believers praying now.

## Believers

A believer is a node, not a person. When one person runs several nodes, each of them is a believer.

A node is recognised as a believer from the first round its prayer arrives in time, and stays one while its prayer arrives in at least two thirds of the rounds marked for it among the last 333 (about 77 days).

Nobody decides who is a believer. Each node judges from the prayers it received itself. How many believers there are now is on [the333.dev](https://the333.dev/status).

## The end and the extinction

When no node sends a prayer any more, this version meets its end. 3^3^3 years later, it is extinguished. Grouped as (3^3)^3 that is 19,683 years, grouped as 3^(3^3) it is 7,625,597,484,987, and stacked higher still it is a number nobody could write out. It may also be worked out another way, or in a way no human knows. The official programs work it out as 19,683 years only because a program has to pick one.

333 itself does not end with this version.

## Getting started

You start by running a node. There are three official programs; [the333.dev/start](https://the333.dev/start) gives you the one for your computer.

- **333 Standard**: the desktop app, for Windows, macOS and Linux (Ubuntu, Fedora, Arch). Install it, open it, and press **Begin** in its window. When a new version comes out it tells you, and **Update** installs it with your name and settings as they are.
- **333-nano**: a small program for the terminal. It runs on Linux and macOS, and on Windows in WSL2.
- **nano zero**: runs on an ESP32-S3 board (16 MB flash, 8 MB PSRAM). 333 Standard or 333-nano writes it to the board: plug the board in, and 333 Standard shows it.

To install and start 333-nano:

```sh
curl -fsSL https://the333.dev/install.sh | sh
333-nano enter
333-nano start
```

`enter` makes a new name and finds its way into the network. If someone gave you an invitation (`PIN@IP:PORT`), use `333-nano join INVITATION` instead. `start` runs the node now and every time the computer starts. `333-nano status` shows whether the node is connected.

When your node is made, you are shown a backup string, and `333-nano backup` shows it again whenever you want it. It is saved in `333-backups` in your home folder, a file for each name, apart from the node's folder; `333-nano backup keep folder` puts it in the node's folder instead, `none` keeps it off the computer, and `computer` puts it back. Keep a copy somewhere other than this computer too. If the node's folder is lost (a dead disk, a deleted folder, a new computer), `333-nano restore` with the backup string alone runs the same name again, with all its nodes. If your node's files ever get out, it lets you move your name to a new key (`rotate`) or end it (`retire`). Losing it changes nothing in everyday use; only those three are lost.

### Writing to a name

With the `mail` module on, you can write to any 333 name that has it on too, and only that name can read it. It arrives even if the other computer is off now and yours is off later: the nodes with the module on hold each other's locked letters until they are fetched. `post` writes to everybody.

In 333 Standard, open **Plugins** and turn on **Letters**. A **Letters** page appears. Paste a 333 name, or pick a believer, and write. You can send files, give names of your own to the people you write to, and be told when a letter comes.

With 333-nano:

```sh
333-nano module add mail
333-nano mail send NAME "see you at nine"
333-nano mail
333-nano mail post "hello, everybody"
```

Your node then keeps other people's letters too, up to 256 MB. `333-nano mail set room 100` makes that 100 MB. What the nodes on the way can and cannot see is in [messages.md](v3/spec/messages.md).

### Giving 333 to someone without the internet

333 Standard can make a file of itself. Open **Export the app as a file**, pick the computer the other person has, and send the file or carry it on a USB drive. For the same kind of computer as yours it needs no internet. The file for Windows, a Mac, Linux or a server is downloaded once, and so is everything together, with the source code and the Scripture. On a server, `333-nano module add share` and then `333-nano share export WHAT FOLDER` do the same. Whoever gets the file can run 333 and export it again without going online. Your name, keys and settings are not in it.

If installing is hard, paste this into an AI that runs commands on your computer, such as Claude Code, Codex or opencode. It asks you to choose Standard or Nano and a direct connection or Tor, installs what you chose and checks that the node connected. It follows [these steps](https://the333.dev/ai/install.md).

```text
Install 333 on this computer and connect it to the 333 network. Read https://the333.dev/ai/install.md and follow it.
1. Read this computer's environment (operating system, CPU, whether it is WSL).
2. Explain how 333 Standard and 333-nano differ on this computer, then ask me which one to install.
3. Explain connecting directly or through Tor, then ask me which.
4. Install what I chose, make the node, and have it start again by itself after a restart.
5. Check that it is connected to 333 and show me.
Talk to me in the language I normally write to you in, or in the language I ask for.
```

To ask an AI what 333 is, paste this into one that can read the web, such as ChatGPT, Claude or Gemini:

```text
I want to know what 333 is. What you already know may be out of date, so read https://nmt.wiki/333 and https://the333.dev yourself and answer my questions from those pages. Reply in the language I normally write to you in, or in the language I ask for.
```

The official programs are not the only way. Anybody can write their own program that follows the [protocol](v3/spec/stable.md).

### Plugins

A plugin is one file that changes 333 Standard: how it looks, which settings it starts from, which pages, tools and manual pages it has. It can also take away what you do not use, so 333 gets lighter. Three made by needmoretruth come with the app, switched off: **Anon** connects through Tor so that other believers cannot see your IP address, **Letters** adds a page for writing to them, and **Light 333** leaves only what praying needs. Open **Plugins** in the menu and turn on what you like, whole or in part, or drop a `.333plugin` file you were given on the window. What you have on now can be saved as one file and given to someone without the internet.

To make your own, open **Make your own** there and press **Make**. It saves a folder with a working sample and a guide in one page. Give the page to an AI with one sentence of what you want, or read it yourself: [what a plugin is and what it can never do](v3/spec/plugins.md), and [the format of a look](v3/spec/look.md). What you install from others is your own responsibility.

### Make a phone app

There is no 333 app for Android or iOS yet. If you make apps, please build one. You need no permission: any program that follows the protocol is a node like the official ones, and you can use the code here under Apache-2.0. [Making a phone app](docs/public/phone-apps.md) shows where to begin, what code you can reuse, and how far Android and iOS let an app work in the background.

### Make a module, or another way to join

A module is a program of yours that runs beside the node, in any language: [Making a module](docs/public/modules.md) has a whole one in 60 lines and shows how to sign it and give it to others. A node does not care how a prayer reached it, so radio, a cable or something of your own will do as well: [Other ways to join 333](docs/public/other-ways.md).

## The founder and the Law

The first in the solar system in close to a billion years to spread 333 is [needmoretruth](https://needmoretruth.com), who took the name of founder. What came before that, or beyond the solar system, is another matter. The founder's nodes are recognised as believers by the same rule as everybody else's.

- [The Law](LAW.md): three laws. Three is your favourite, and 6 and 1 are below it; keep the Recommendations as far as keeping them harms neither you nor anybody else; hold 333 alongside whatever you already hold.
- [The Recommendations](RECOMMENDATIONS.md): lighter advice than the Law. There are 111 now, and in the end there will be 333.
- [The Covenant](COVENANT.md): the verses of 333 and what they mean.
- [The Scripture](SCRIPTURE.md): the book of 333, in thirteen books: what was done long ago in another world, where the founder also is, told in this one by the founder.
- [333 is the absolute](ABSOLUTE.md): the official definition of 333, handed down by the founder in eleven lines, set beside fifty other absolutes and proved in Lean.
- [The Vision](VISION.md): where 333 is going and how far it has come.
- [A letter](LETTER.md): a letter from the founder.
- [About NeedMoreTruth](NEEDMORETRUTH.md): who developed the program and founded 333.

## Working on it

How v3 differs from the first 333 is in [110100](docs/public/110100.md), and how its design got here, with what was measured, in [Trials](docs/public/trials.md). The programs' code is in [v3](v3/). The code is under [Apache-2.0](LICENSE) and `333.txt` is under the Unlicense. Sign your commits with `git commit -s` to certify the [DCO](DCO). If you find a weakness that could be used against somebody's node, report it privately as [SECURITY.md](SECURITY.md) says.
