---
layout: home
title: RustiSpot
markdown_styles: false
description: A fast, native Spotify client written in Rust for Linux, macOS and Windows, with word-by-word moving lyrics. Free, open source, no browser engine.
seo:
  title: "RustiSpot: Native Spotify Client in Rust with Moving Lyrics"
  full_title: true
  share_title: "RustiSpot: Spotify in Rust, with lyrics that move."
  share_description: A fast, native Spotify client for Linux, macOS and Windows. No browser inside, and word-by-word lyrics.
  image:
    path: /assets/images/social-card.png
    alt: "RustiSpot: Spotify in Rust, with lyrics that move. The app with its library, moving lyrics and the song. Built on Spotifast by Carmine Paolino."
    width: 1200
    height: 630
permalink: /
hero:
  logo: {light: /assets/images/logo-light.svg, dark: /assets/images/logo.svg, alt: "", width: 72, height: 72, size: 72}
  name: "RustiSpot:"
  text: "Spotify in Rust, with lyrics that move."
  tagline: A fast, native Spotify client for Linux, macOS and Windows. No browser inside, and word-by-word lyrics from Spicy Lyrics. Built on Spotifast.
  align: center
  actions:
    - text: Build from source
      link: /getting-started/#build-from-source
    - star: true
    - sponsor: true
  note: Made by [Maaren](https://github.com/SSoggyTacoMan), built on [Spotifast](https://spotifast.rocks) by [Carmine Paolino](https://paolino.me). See the [credits](/credits/).
---

{::nomarkdown}
{% include rustispot/home.html %}
{:/nomarkdown}

<script type="application/ld+json">
{"@context":"https://schema.org","@type":"SoftwareApplication","name":"RustiSpot","url":"https://rustispot.ssoggy.com/","isBasedOn":"https://spotifast.rocks/","softwareVersion":"{{ site.rustispot_version }}","operatingSystem":"Linux, macOS, Windows","applicationCategory":"MultimediaApplication","softwareRequirements":"Spotify Premium for playback","license":"https://github.com/SSoggyTacoMan/rustispot/blob/main/LICENSE","isAccessibleForFree":true,"offers":{"@type":"Offer","price":"0","priceCurrency":"USD"},"image":"https://rustispot.ssoggy.com/screenshot.png","screenshot":["https://rustispot.ssoggy.com/assets/images/home/home-light.webp","https://rustispot.ssoggy.com/assets/images/home/home-dark.webp"],"author":[{"@type":"Person","name":"Maaren","url":"https://github.com/SSoggyTacoMan"},{"@type":"Person","name":"Carmine Paolino","url":"https://paolino.me"}]}
</script>
