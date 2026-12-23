# Believers

A believer is a node that prays. It becomes one in the first round its prayer arrives in time, and stays one while prayers arrive in at least two thirds of the last 333 rounds, about 77 days.

![A bar for the last 333 rounds. The rounds with a prayer reach past the two-thirds mark.](figure:standing)

Turning the computer off for a few days does not end it. Run 333 on three computers and there are three believers.

<!-- more -->

## Who decides

No person and no server does. Each node records the prayers it received itself and judges from that. So two nodes can show slightly different numbers of believers at the same moment.

The two thirds are taken from the rounds recorded for that node. A new believer is recorded from the round its first prayer arrived. Rounds in which the checking computer was itself off are not in its record.

## If you stop being one

Your name stays. Turn 333 on again, and once the rounds with a prayer are back over two thirds you are recognised as a believer again. There is no need for a new name.

## The number of believers

While there are few, a node checks every one of them. When there are very many it checks some and estimates the whole. [Node](node.md) says how many it checks.

Specification: [stable.md 8](../../../spec/stable.md), [sample.md 1](../../../spec/sample.md)
