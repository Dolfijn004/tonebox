use super::*;
use crate::bridge::Named;

fn prefs() -> Preferences {
    Preferences {
        enabled: true,
        application_id: "123456789012345678".into(),
        ..Default::default()
    }
}
fn demo() -> PlayerState {
    PlayerState {
        playing: true,
        private_session: Some(false),
        uri: "spotify:track:0123456789abcdefghijAB".into(),
        name: "Midnight Circuit".into(),
        artists: vec![Named {
            name: "North Signal".into(),
            ..Default::default()
        }],
        album: Named {
            name: "Night Drive".into(),
            ..Default::default()
        },
        img: "https://i.scdn.co/image/0123456789abcdef".into(),
        profile_image: "https://i.scdn.co/image/9876543210abcdef".into(),
        pos: 42_125.,
        dur: 213_200.,
        ..Default::default()
    }
}
#[test]
fn default_does_not_create_worker_or_announce_cached_track() {
    let mut service = Service::default();
    service.sync(&Preferences::default(), Some((&demo(), 0.)));
    assert!(service.tx.is_none());
    service.sync(&prefs(), None);
    assert!(service.tx.is_none());
}
#[test]
fn listening_card_matches_metadata_buttons_and_clock() {
    let c = card(&prefs(), &demo(), 42_125., 2_000_000_000)
        .unwrap()
        .payload();
    assert_eq!(c["type"], 2);
    assert_eq!(c["details"], "Midnight Circuit");
    assert_eq!(c["state"], "North Signal · Night Drive");
    assert_eq!(c["assets"]["large_text"], "Night Drive");
    assert_eq!(c["timestamps"]["start"], 1_999_999_958);
    assert_eq!(c["timestamps"]["end"], 2_000_000_172);
    assert_eq!(c["buttons"].as_array().unwrap().len(), 2);
    assert_eq!(
        c["buttons"][0]["url"],
        "https://tovie.it.com/tonebox/play/#track=0123456789abcdefghijAB"
    );
    assert_eq!(
        c["buttons"][1]["url"],
        "https://github.com/GekkeTovie/tonebox/releases/latest"
    );
    assert!(!c.to_string().contains("987654"));
}
#[test]
fn pause_stop_buffer_ads_private_and_unknown_are_hidden() {
    let p = prefs();
    let mut s = demo();
    s.playing = false;
    assert!(card(&p, &s, 0., 0).is_none());
    s.playing = true;
    s.buffering = true;
    assert!(card(&p, &s, 0., 0).is_none());
    s.buffering = false;
    s.ad = true;
    assert!(card(&p, &s, 0., 0).is_none());
    s.ad = false;
    for v in [None, Some(true)] {
        s.private_session = v;
        assert!(card(&p, &s, 0., 0).is_none());
    }
    s.private_session = Some(false);
    assert!(card(&p, &s, s.dur, 0).is_none());
    s.name.clear();
    assert!(card(&p, &s, 0., 0).is_none());
}
#[test]
fn unknown_or_local_track_never_becomes_a_public_url() {
    for uri in [
        "spotify:local:Secret:File:Song",
        "spotify:ad:0123456789abcdefghijAB",
        "spotify:track:x",
        "spotify:track:0123456789abcdefghijA/",
        "file:///local/secret",
        "",
    ] {
        let mut s = demo();
        s.uri = uri.into();
        assert!(card(&prefs(), &s, 0., 0).is_none());
    }
}
#[test]
fn seek_resume_and_track_change_reissue_timestamps_not_ticks() {
    let mut s = demo();
    let p = prefs();
    let old = card(&p, &s, 10_000., 100).unwrap();
    let tick = card(&p, &s, 13_500., 103).unwrap();
    assert!(old.unchanged(&tick));
    let seek = card(&p, &s, 45_000., 103).unwrap();
    assert!(!old.unchanged(&seek));
    assert_eq!(seek.start, Some(58));
    s.playing = false;
    assert!(card(&p, &s, 45_000., 103).is_none());
    s.playing = true;
    let resume = card(&p, &s, 45_000., 123).unwrap();
    assert_eq!(resume.start, Some(78));
    s.uri = "spotify:track:1123456789abcdefghijAB".into();
    let other = card(&p, &s, 0., 123).unwrap();
    assert!(!resume.unchanged(&other));
}
#[test]
fn portrait_needs_opt_in_and_only_uses_known_public_cdn() {
    let mut p = prefs();
    p.avatar = true;
    let mut s = demo();
    let c = card(&p, &s, 0., 100).unwrap().payload();
    assert_eq!(c["assets"]["large_image"], s.profile_image);
    assert!(!c.to_string().contains(&s.img)); // No album overlay.
    for bad in [
        "https://i.scdn.co.evil.example/image/0123456789abcdef",
        "https://i.scdn.co/image/0123456789abcdef?token=x",
        "data:image/foo",
        "file:///C:/Users/Ow/face.png",
    ] {
        s.profile_image = bad.into();
        assert_eq!(
            card(&p, &s, 0., 100).unwrap().payload()["assets"]["large_image"],
            s.img
        );
    }
    s.img = "file:///C:/private/cover.jpg".into();
    assert!(
        card(&p, &s, 0., 100)
            .unwrap()
            .payload()
            .get("assets")
            .is_none()
    );
}
#[test]
fn privacy_fields_never_enter_session_cache() {
    let v = serde_json::to_value(demo()).unwrap();
    assert!(v.get("profile_image").is_none());
    assert!(v.get("private_session").is_none());
    let from_cache: PlayerState = serde_json::from_value(v).unwrap();
    assert!(card(&prefs(), &from_cache, 0., 0).is_none());
}
#[test]
fn text_is_bounded_and_invalid_durations_do_not_create_broken_clocks() {
    let mut s = demo();
    s.name = format!("{}\n", "🎶".repeat(80));
    s.dur = f64::NAN;
    let c = card(&prefs(), &s, 0., 100).unwrap().payload();
    let t = c["details"].as_str().unwrap();
    assert!(t.len() <= 128);
    assert!(!t.contains('\n'));
    assert!(c.get("timestamps").is_none());
}
#[test]
fn id_validation_rejects_tokens_and_invalid_ids() {
    let mut p = prefs();
    assert!(p.id().is_some());
    for id in [
        "0",
        "12345",
        "012345678901234567",
        "12345678901234567a",
        "99999999999999999999",
        "never.a.token",
    ] {
        p.application_id = id.into();
        assert!(p.id().is_none());
    }
}
#[test]
fn worker_recovers_coalesces_throttles_and_clears_on_silence_without_live_discord() {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    struct Fake {
        events: mpsc::Sender<&'static str>,
        broken: Arc<AtomicBool>,
    }
    impl PresenceConnection for Fake {
        fn set(&mut self, _: Value) -> std::io::Result<()> {
            self.events.send("set").unwrap();
            Ok(())
        }
        fn clear(&mut self) -> std::io::Result<()> {
            self.events.send("clear").unwrap();
            Ok(())
        }
        fn poll(&mut self) -> std::io::Result<()> {
            if self.broken.swap(false, Ordering::SeqCst) {
                Err(std::io::ErrorKind::BrokenPipe.into())
            } else {
                Ok(())
            }
        }
    }
    let (tx, rx) = mpsc::channel();
    let (events, seen) = mpsc::channel();
    let attempts = Arc::new(AtomicUsize::new(0));
    let a = attempts.clone();
    let broken = Arc::new(AtomicBool::new(false));
    let b = broken.clone();
    let thread = std::thread::spawn(move || {
        run(
            rx,
            Default::default(),
            move |_| {
                if a.fetch_add(1, Ordering::SeqCst) == 0 {
                    return Err(std::io::ErrorKind::NotFound.into());
                }
                Ok(Fake {
                    events: events.clone(),
                    broken: b.clone(),
                })
            },
            Timing {
                poll: Duration::from_millis(5),
                retry: Duration::from_millis(15),
                cooldown: Duration::from_millis(65),
                stale: Duration::from_millis(800),
            },
        )
    });
    let msg = || Target {
        id: prefs().id().unwrap().into(),
        card: card(&prefs(), &demo(), 0., unix()),
    };
    let wait = Duration::from_secs(3);
    tx.send(msg()).unwrap();
    assert_eq!(seen.recv_timeout(wait).unwrap(), "set");
    assert_eq!(attempts.load(Ordering::SeqCst), 2);
    for _ in 0..12 {
        tx.send(msg()).unwrap();
    }
    assert!(seen.recv_timeout(Duration::from_millis(30)).is_err());
    let mut seek = msg();
    seek.card.as_mut().unwrap().start = Some(unix() - 30);
    tx.send(seek).unwrap();
    assert_eq!(seen.recv_timeout(wait).unwrap(), "set");
    broken.store(true, Ordering::SeqCst);
    assert_eq!(seen.recv_timeout(wait).unwrap(), "set");
    assert_eq!(attempts.load(Ordering::SeqCst), 3);
    tx.send(Target::default()).unwrap();
    assert_eq!(seen.recv_timeout(wait).unwrap(), "clear");
    tx.send(msg()).unwrap();
    assert_eq!(seen.recv_timeout(wait).unwrap(), "set");
    assert_eq!(seen.recv_timeout(wait).unwrap(), "clear"); // no fresh Spotify heartbeat
    drop(tx);
    thread.join().unwrap();
}

#[test]
fn official_application_id_works_out_of_the_box_without_enabling_sharing() {
    let p = Preferences::default();
    let default = option_env!("TONEBOX_DISCORD_APP_ID").unwrap_or("1585278778547118163");
    assert_eq!(p.id(), Some(default));
    assert!(!p.enabled);
    assert!(!p.avatar);
}
