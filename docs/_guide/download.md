---
title: Download
description: How to get RustiSpot on macOS, Windows, or Linux while it has no release of its own.
nav_order: 1
seo:
  title: Download for Linux, macOS, and Windows
---

**RustiSpot has no release yet**, so there is nothing to download. Until there
is, build it yourself. With Rust 1.98 or newer and the
[tools it needs](/getting-started/#build-from-source), one command installs it:

```sh
cargo install --git https://github.com/SSoggyTacoMan/rustispot --locked
```

Then run `rustispot`. To leave out MilkDrop, which needs the most tools, add
`--no-default-features`.

## Want something ready-made?

RustiSpot is built on [Spotifast](https://spotifast.rocks) by Carmine Paolino.
Spotifast has signed builds for Linux, macOS and Windows on
[its download page](https://spotifast.rocks/download/). It does not have
RustiSpot's lyrics or DJ. The two keep separate settings and sign-ins, so you
can install both.

## If the window doesn't open

RustiSpot needs OpenGL 2.0 or newer, which every current Windows graphics
driver provides. In a virtual machine or remote session with only the
Microsoft Basic Display Adapter it can't open its window and says so with a
link to this page. Install the graphics driver, or turn on GPU acceleration
for the virtual machine.
