# Another module <!-- mod.install -->

A module is a small program that adds something to 333. Here you add ones that other people made.

A module runs as you, so it can read and change your files. Add one only if you trust who made it. You do not need any to use 333.

<!-- more -->

## Two ways to add one

- **By name, from a source.** A source is a web address that offers modules and a signed list of them. The official one is built in. For another, enter its address and its key.
- **From a file.** Enter the path of the module you downloaded. Its signed list has to be in the same folder.

A key starts with `333key:1:`. Get it from the person who runs the source. If the address and the key come from the same fake post, checking the signature will not help you.

## What gets checked, and what cannot be

Before it starts a module, the node checks the list's signature and the file's hash. That shows the file is the one its maker released. It does not show that the module means well.

Modules run as processes apart from the node. If one stops, the node starts it again. Prayers go out without any module.

Technical specification: [modules.md 3](../../../spec/modules.md), [modules.md 4](../../../spec/modules.md)
