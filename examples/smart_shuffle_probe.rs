//! Diagnostic: what Spotify's `enhance` lens, the one behind its Smart
//! Shuffle, answers for a collection, run with the stored playback
//! credential. It only reads.
//!
//!   cargo run --example smart_shuffle_probe -- spotify:playlist:37i9dQZF1DXcBWIGoYBM5M
//!
//! Without an argument it reads the account's first few playlists, Liked
//! Songs, an album and an artist.

use std::collections::{BTreeMap, BTreeSet};

use librespot_core::{Session, SessionConfig, cache::Cache};
use librespot_protocol::{context::Context, playlist4_external::SelectedListContent};
use protobuf::Message as _;

const LENS: &str = "?spotify-apply-lenses=enhance";
/// The playlist that stands in for Liked Songs where only playlists do.
const LIKED_SONGS_LENS: &str = "spotify:playlist:37i9dQZF1F5p3rmiWPIYgZ";

fn describe(context: &Context) -> String {
    let tracks: Vec<_> = context.pages.iter().flat_map(|page| &page.tracks).collect();
    let mut providers = BTreeMap::<&str, usize>::new();
    let mut keys = BTreeSet::new();
    let mut places = Vec::new();
    for (index, track) in tracks.iter().enumerate() {
        let provider = track.metadata.get("provider").map_or("-", String::as_str);
        *providers.entry(provider).or_default() += 1;
        if provider != "-" {
            keys.extend(track.metadata.keys().map(String::as_str));
            places.push(index);
        }
    }
    places.truncate(12);
    format!(
        "ok: uri={:?} url={:?} pages={} tracks={} unloaded_pages={} next={} providers={providers:?} first_at={places:?}\n    track keys={keys:?}\n    context keys={:?}",
        context.uri,
        context.url,
        context.pages.len(),
        tracks.len(),
        context
            .pages
            .iter()
            .filter(|page| page.tracks.is_empty())
            .count(),
        context
            .pages
            .iter()
            .filter(|page| page
                .next_page_url
                .as_ref()
                .is_some_and(|url| !url.is_empty()))
            .count(),
        context.metadata.keys().collect::<BTreeSet<_>>(),
    )
}

fn picks(context: &Context) -> BTreeSet<String> {
    context
        .pages
        .iter()
        .flat_map(|page| &page.tracks)
        .filter(|track| track.metadata.contains_key("provider"))
        .filter_map(|track| track.uri.clone())
        .collect()
}

/// Whether the playlist's own songs keep their order between the suggestions,
/// and how far apart Spotify's `shuffle.distribution` puts those.
fn order(plain: &Context, enhanced: &Context) -> String {
    let uris = |context: &Context, own: bool| -> Vec<String> {
        context
            .pages
            .iter()
            .flat_map(|page| &page.tracks)
            .filter(|track| track.metadata.contains_key("provider") != own)
            .filter_map(|track| track.uri.clone())
            .collect()
    };
    let mut slots: Vec<(f64, bool)> = enhanced
        .pages
        .iter()
        .flat_map(|page| &page.tracks)
        .filter_map(|track| {
            let slot = track.metadata.get("shuffle.distribution")?;
            let slot = slot.strip_prefix("d(")?.strip_suffix(')')?.parse().ok()?;
            Some((slot, track.metadata.contains_key("provider")))
        })
        .collect();
    slots.sort_by(|a, b| a.0.total_cmp(&b.0));
    let spacing: String = slots
        .iter()
        .take(60)
        .map(|(_, pick)| if *pick { '*' } else { '.' })
        .collect();
    format!(
        "own order kept={} with slot={} spacing={spacing}",
        uris(plain, true) == uris(enhanced, true),
        slots.len()
    )
}

fn main() -> anyhow::Result<()> {
    fastframe_log::Logging::new("spotifast", env!("CARGO_PKG_VERSION"))
        .filter("warn")
        .init()?;
    let mut uris: Vec<String> = std::env::args().skip(1).collect();

    let dirs = spotifast::paths::AppDirs::discover().dirs;
    let cache = Cache::new::<&std::path::Path>(None, None, None, None)?.with_memory_credentials();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async move {
        let store = spotifast::credentials::Store::new(dirs);
        let loaded = store
            .lease(spotifast::credentials::Slot::Playback)
            .load()
            .await?;
        if let Some(warning) = loaded.warning {
            eprintln!("{warning}");
        }
        let Some(spotifast::credentials::Grant::Playback(credentials)) = loaded.grant else {
            anyhow::bail!("Enable playback in Spotifast first");
        };
        let session = Session::new(SessionConfig::default(), Some(cache));
        session.connect(credentials, false).await?;
        println!("connected");

        if uris.is_empty() {
            let bytes = session.spclient().get_rootlist(0, Some(500)).await?;
            let contents = SelectedListContent::parse_from_bytes(&bytes)?.contents;
            let own = &session.username();
            let playlists = |mine: bool| {
                contents
                    .items
                    .iter()
                    .zip(&contents.meta_items)
                    .filter(move |(item, meta)| {
                        item.uri().starts_with("spotify:playlist:")
                            && meta.length() > 20
                            && (meta.owner_username() == own.as_str()) == mine
                    })
                    .map(|(item, meta)| {
                        println!("{} length={} own={mine}", item.uri(), meta.length());
                        item.uri().to_owned()
                    })
                    .take(2)
                    .collect::<Vec<_>>()
            };
            uris.extend(playlists(true));
            uris.extend(playlists(false));
            uris.extend([
                format!("spotify:user:{own}:collection"),
                "spotify:collection:tracks".into(),
                LIKED_SONGS_LENS.into(),
                "spotify:album:4aawyAB9vmqN3uQ7FjRGTy".into(),
                "spotify:artist:0gxyHStUsqpMadRV0Di1Qt".into(),
            ]);
        }

        for uri in uris {
            println!("\n{uri}");
            let plain = session.spclient().get_context(&uri).await;
            match &plain {
                Ok(context) => println!("  plain    {}", describe(context)),
                Err(error) => println!("  plain    ERR: {error}"),
            }
            let lens = format!("{uri}{LENS}");
            match session.spclient().get_context(&lens).await {
                Ok(first) => {
                    println!("  enhanced {}", describe(&first));
                    if let Ok(plain) = &plain {
                        println!("  {}", order(plain, &first));
                    }
                    if let Ok(second) = session.spclient().get_context(&lens).await {
                        let (first, second) = (picks(&first), picks(&second));
                        println!(
                            "  again    {} picks, {} the same",
                            second.len(),
                            first.intersection(&second).count()
                        );
                    }
                }
                Err(error) => println!("  enhanced ERR: {error}"),
            }
        }
        anyhow::Ok(())
    })?;
    Ok(())
}
