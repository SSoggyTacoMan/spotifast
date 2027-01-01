---
layout: home
title: RustiSpot
markdown_styles: false
description: A lightweight Spotify client for Linux, macOS and Windows, with a ten-band equalizer, Winamp skins and MilkDrop. Free, open source, no browser engine.
seo:
  title: "RustiSpot: Lightweight Spotify Client for Linux, Mac, Windows"
  full_title: true
  share_title: "RustiSpot: Spotify, native and fast."
  share_description: A lightweight Spotify client for Linux, macOS and Windows, with an equalizer, Winamp skins and MilkDrop.
  image:
    path: /assets/images/social-card.png
    alt: "RustiSpot: Spotify, native and fast. A desktop app with an equalizer, Winamp skins and MilkDrop, with the RustiSpot window below showing its Home page."
    width: 1200
    height: 630
permalink: /
hero:
  logo: {src: /assets/images/logo.svg, alt: "", width: 72, height: 72, size: 72}
  name: "RustiSpot:"
  text: "Spotify, native and fast."
  tagline: Spotify's desktop app runs inside a copy of Chromium. RustiSpot is a lightweight Spotify client for Linux, macOS and Windows, written in Rust, with a ten-band equalizer, Winamp skins and MilkDrop built in.
  align: center
  actions:
    - text: Build from source
      link: /getting-started/#build-from-source
    - star: true
    - sponsor: true
  note: Built on [Spotifast](https://spotifast.rocks) by [Carmine Paolino](https://paolino.me), with Spicy Lyrics' motion. An unofficial fork with no release of its own yet. Built with [fastframe](https://fastframe.dev).
---

{::nomarkdown}
{% include rustispot/home.html %}
{:/nomarkdown}

<script type="application/ld+json">
{"@context":"https://schema.org","@type":"SoftwareApplication","name":"RustiSpot","url":"https://rustispot.ssoggy.com/","isBasedOn":"https://spotifast.rocks/","softwareVersion":"{{ site.rustispot_version }}","operatingSystem":"Linux, macOS, Windows","applicationCategory":"MultimediaApplication","softwareRequirements":"Spotify Premium for playback","license":"https://github.com/SSoggyTacoMan/rustispot/blob/main/LICENSE","isAccessibleForFree":true,"offers":{"@type":"Offer","price":"0","priceCurrency":"USD"},"image":"https://rustispot.ssoggy.com/screenshot.png","screenshot":["https://rustispot.ssoggy.com/assets/images/home/home-light.webp","https://rustispot.ssoggy.com/assets/images/home/home-dark.webp"],"author":[{"@type":"Person","name":"Maaren","url":"https://github.com/SSoggyTacoMan"},{"@type":"Person","name":"Carmine Paolino","url":"https://paolino.me"}]}
</script>
