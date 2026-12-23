# ESP32 board <!-- mod.esp32 -->

Runs one more node on a board the size of a finger. That node is a believer too and prays under a name of its own. On Wi-Fi it goes on praying with this computer off.

Turn this on if you have a board, and leave it off if you do not. A board uses very little power, so it suits being on all day.

<!-- more -->

## Which boards work

An ESP32-S3 with 16 MB of flash and 8 MB of PSRAM. Shops often list these as N16R8. You also need a USB cable that carries data.

## Setting one up

1. Plug the cable into the board's port marked USB, not the one marked UART.
2. Press "Install firmware". It replaces whatever program was on the board.
3. Choose "Connect to Wi-Fi" or "Connect through this computer". Only 2.4 GHz Wi-Fi works.

Once it is on Wi-Fi you can leave it in a phone charger.

## What the board does

It prays and checks the prayers of others. Its memory is small, so it checks at most 300 nodes. It sets its clock from pool.ntp.org. With a screen (an SH1106 OLED) on GPIO 8 and 9 it shows how it is doing.

A board on Wi-Fi connects directly. Even if this computer uses Tor, other believers see the IP address of a board on Wi-Fi.
