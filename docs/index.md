---
layout: home
title: RustiSpot
markdown_styles: false
description: A native Spotify client with word-by-word synced lyrics in Spicy Lyrics' motion, for Linux, macOS and Windows. Free, open source, no browser engine.
seo:
  title: "RustiSpot: Spotify Client with Moving Synced Lyrics"
  full_title: true
  share_title: "RustiSpot: Lyrics that move with the song."
  share_description: A native Spotify client with word-by-word lyrics in Spicy Lyrics' motion, for Linux, macOS and Windows.
  image:
    path: /assets/images/social-card.png
    alt: "RustiSpot: Lyrics that move with the song, with full screen lyrics over a backdrop made from the cover. Built on Spotifast by Carmine Paolino."
    width: 1200
    height: 630
permalink: /
hero:
  logo: {src: /assets/images/logo.svg, alt: "", width: 72, height: 72, size: 72}
  name: "RustiSpot:"
  text: "Lyrics that move with the song."
  tagline: A native Spotify client with Spicy Lyrics' word-by-word motion, for Linux, macOS and Windows. Built on Spotifast.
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
