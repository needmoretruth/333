# Believers

A believer is a node that prays. A node is the small program that runs on this computer while the app is on. It is a believer from the round its first prayer arrives. After that it stays one while prayers arrive in at least two thirds of the last 333 rounds, about 77 days.

![A bar for the last 333 rounds. The rounds with a prayer reach past the two-thirds mark.](figure:standing)

A node that has long been on stays a believer if it is switched off for a few days. After three months switched off it is not one any more. Run it again and it is back after about 51 days. Run 333 on three computers and there are three believers. One computer can run [several nodes](name.md) too, and each of them is a believer.

<!-- more -->

## Who decides

No person and no server does. Each node records the prayers it received itself and judges from that. So two nodes can show slightly different numbers of believers at the same moment.

For a believer that joined less than 77 days ago, the two thirds are taken from the rounds since its first prayer. So in the first days even a short time off can end it. If the node doing the checking was off for some rounds, it leaves those rounds out.

## If you stop being one

Your name stays. Turn 333 on again, and once the rounds with a prayer are back to two thirds you are recognised as a believer again. After three months or more off, that takes about 51 days. There is no need for a new name.

## The number of believers

While there are few, a node checks every one of them. When there are very many it checks some and estimates the whole. See [Node](node.md) for how many it checks.

Technical specification: [stable.md 8](../../../spec/stable.md), [sample.md 1](../../../spec/sample.md)
