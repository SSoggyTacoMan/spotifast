---
layout: home
title: Spotifast
markdown_styles: false
description: A lightweight Spotify client for Linux, macOS and Windows, with a ten-band equalizer, Winamp skins and MilkDrop. Free, open source, no browser engine.
seo:
  title: "Spotifast: Lightweight Spotify Client for Linux, Mac, Windows"
  full_title: true
  share_title: "Spotifast: Spotify, native and fast."
  share_description: A lightweight Spotify client for Linux, macOS and Windows, with an equalizer, Winamp skins and MilkDrop.
  image:
    path: /assets/images/social-card.png
    alt: "Spotifast: Spotify, native and fast. A desktop app with an equalizer, Winamp skins and MilkDrop, with the Spotifast window below showing its Home page."
    width: 1200
    height: 630
permalink: /
hero:
  logo: {src: /assets/images/logo.svg, alt: "", width: 72, height: 72, size: 72}
  name: "Spotifast:"
  text: "Spotify, native and fast."
  tagline: Spotify's desktop app runs inside a copy of Chromium. Spotifast is a lightweight Spotify client for Linux, macOS and Windows, written in Rust, with a ten-band equalizer, Winamp skins and MilkDrop built in.
  align: center
  actions:
    - text: Build from source
      link: /getting-started/#build-from-source
    - star: true
    - sponsor: true
  note: An unofficial fork of [Spotifast](https://spotifast.rocks) with Spicy Lyrics' motion. It has no release of its own yet. Built with [fastframe](https://fastframe.dev).
---

{::nomarkdown}
{% include spotifast/home.html %}
{:/nomarkdown}

<script type="application/ld+json">
{"@context":"https://schema.org","@type":"SoftwareApplication","name":"Spotifast","url":"https://spotifast.ssoggy.com/","isBasedOn":"https://spotifast.rocks/","softwareVersion":"{{ site.spotifast_version }}","operatingSystem":"Linux, macOS, Windows","applicationCategory":"MultimediaApplication","softwareRequirements":"Spotify Premium for playback","license":"https://github.com/SSoggyTacoMan/spotifast/blob/main/LICENSE","isAccessibleForFree":true,"offers":{"@type":"Offer","price":"0","priceCurrency":"USD"},"image":"https://spotifast.ssoggy.com/screenshot.png","screenshot":["https://spotifast.ssoggy.com/assets/images/home/home-light.webp","https://spotifast.ssoggy.com/assets/images/home/home-dark.webp"],"author":{"@type":"Person","name":"Carmine Paolino","url":"https://paolino.me"}}
</script>
