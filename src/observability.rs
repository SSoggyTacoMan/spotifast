//! Optional Sentry error reporting for the Spotifast fork.
//!
//! The project DSN is embedded as a default because desktop releases do not
//! have a server-side environment to configure it in; `SENTRY_DSN` overrides
//! it, and an empty value disables reporting.

use std::env;

const PROJECT_DSN: &str = "https://ed712e1a05e7c99a034ead22017bdcc4@o4512544192856064.ingest.de.sentry.io/4512621609156688";

fn env_value(name: &str) -> Option<String> {
    env::var(name)
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

fn sample_rate(local: bool) -> f32 {
    env_value("SENTRY_TRACES_SAMPLE_RATE")
        .and_then(|raw| raw.parse::<f32>().ok())
        .filter(|rate| (0.0..=1.0).contains(rate))
        .unwrap_or(if local { 1.0 } else { 0.1 })
}

/// Initialize Sentry unless `SENTRY_DSN` is explicitly empty. Keep the
/// returned guard alive for the lifetime of the process.
pub fn init() -> Option<sentry::ClientInitGuard> {
    let dsn = match env::var("SENTRY_DSN") {
        Ok(value) if value.trim().is_empty() => return None,
        Ok(value) => value.trim().to_owned(),
        Err(_) => PROJECT_DSN.to_owned(),
    };
    let environment = env_value("SENTRY_ENVIRONMENT").unwrap_or_else(|| {
        if cfg!(debug_assertions) {
            "development".to_owned()
        } else {
            "production".to_owned()
        }
    });
    let local = matches!(
        environment.to_ascii_lowercase().as_str(),
        "development" | "dev" | "local" | "test"
    );

    // The SDK's reqwest transport uses rustls without bundling a provider,
    // matching the rest of the client's ring provider.
    let _ = rustls::crypto::ring::default_provider().install_default();

    Some(sentry::init(
        sentry::ClientOptions::new()
            .dsn(&dsn)
            .maybe_release(sentry::release_name!())
            .environment(environment)
            .traces_sample_rate(sample_rate(local))
            .send_default_pii(false)
            .before_send(|mut event| {
                let redact = fastframe_log::redact::links;
                if let Some(message) = event.message.as_mut() {
                    *message = redact(message);
                }
                if let Some(entry) = event.logentry.as_mut() {
                    entry.message = redact(&entry.message);
                }
                for exception in &mut event.exception.values {
                    if let Some(value) = exception.value.as_mut() {
                        *value = redact(value);
                    }
                }
                for breadcrumb in &mut event.breadcrumbs.values {
                    if let Some(message) = breadcrumb.message.as_mut() {
                        *message = redact(message);
                    }
                }
                Some(event)
            }),
    ))
}
