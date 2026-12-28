use super::headless::ready;
use super::*;
use deck_domain::ActionKind;
use deck_platform::ha::{Entity, Service};

#[test]
fn revert_new_or_duplicated_profile_and_visit_every_page() {
    let (ctx, mut app, _dir) = ready();
    for duplicate in [false, true] {
        app.add_profile(duplicate);
        assert_eq!(app.profile, 3);
        app.replace_profiles(app.saved.clone(), false);
        assert_eq!(app.profile().id, app.saved.active_profile);
        for page in [
            Page::Deck,
            Page::Settings,
            Page::Home,
            Page::Activity,
            Page::Display,
        ] {
            app.page = page;
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1050., 720.))),
                    ..Default::default()
                },
                |ctx| app.render(ctx),
            );
        }
    }
}

#[test]
fn deletion_is_bound_to_original_id_and_modes_cannot_displace_active() {
    let (_, mut app, _dir) = ready();
    app.select_profile(2);
    app.remove_profile("media").unwrap();
    assert_eq!(app.profile().id, "ha");
    assert!(app.remove_profile("windows").is_err());
    while app.draft.profiles.len() < 9 {
        app.add_profile(false);
    }
    let id = app.profile().id.clone();
    assert!(app.map_profile(&id, 0).is_err());
    app.map_profile(&id, 1).unwrap();
    assert_eq!(app.draft.profiles[1].id, id);
    app.draft.validate().unwrap();
}

#[test]
fn pad_events_cannot_modify_imports_or_new_server_draft() {
    let (_, mut app, _dir) = ready();
    let mut import = app.draft.clone();
    import.profiles.truncate(1);
    import.profiles[0].id = "custom".into();
    import.active_profile = "custom".into();
    app.replace_profiles(import.clone(), true);
    app.receive(Event::ActiveChanged("media".into()));
    assert_eq!(app.draft, import);
    app.ha_url = "https://new.example".into();
    app.ha_token = "example-token".into();
    app.receive(Event::Status(Status {
        ha_url: "https://old.example".into(),
        ha_connected: true,
        ..Default::default()
    }));
    assert_eq!(app.ha_url, "https://new.example");
    app.ha_url.clear();
    app.ha_token.clear();
    app.ha_editing = true;
    app.receive(Event::Status(app.status.clone()));
    assert!(app.ha_url.is_empty());
}

#[test]
fn stale_picker_result_does_not_replace_another_app() {
    let (_, mut app, _dir) = ready();
    let mut other = ActionKind::Application.default_action();
    other.value = "second.exe".into();
    app.draft.profiles[0].keys[0].actions =
        vec![ActionKind::Application.default_action(), other.clone()];
    app.file = Some(PendingFile::Config(Box::new(app.draft.clone())));
    app.draft.profiles[0].keys[0].actions.swap(0, 1);
    app.receive(Event::ApplicationPicked {
        profile: "windows".into(),
        key: 1,
        step: 0,
        path: "wrong.exe".into(),
    });
    assert_eq!(app.draft.profiles[0].keys[0].actions[0], other);
    app.receive(Event::IoFinished);
    assert!(app.file.is_none());
}

#[test]
fn oled_save_does_not_save_profile_and_preserves_later_edits() {
    let (_, mut app, _dir) = ready();
    app.page = Page::Display;
    app.draft.profiles[0].name = "Edited".into();
    app.art.keys[0].frames[0].duration_ms = 250;
    app.save_current();
    app.art.keys[0].frames[0].duration_ms = 500;
    let limit = Instant::now() + Duration::from_secs(3);
    while app.art_saved.keys[0].frames[0].duration_ms != 250 {
        let event = app.runtime.events.recv_deadline(limit).unwrap();
        app.receive(event);
    }
    assert!(app.art_dirty() && app.dirty());
    assert_eq!(app.art.keys[0].frames[0].duration_ms, 500);
}

#[test]
fn mixed_duration_playback_uses_next_deadline() {
    let (_, mut app, _dir) = ready();
    let frames = &mut app.art.keys[0].frames;
    frames.push(Default::default());
    frames[0].duration_ms = 2000;
    let start = app.frame_started;
    assert_eq!(
        app.playback_tick(start + Duration::from_millis(2001)),
        Duration::from_millis(124)
    );
    assert_eq!(app.frame, 1);
    assert_eq!(
        app.playback_tick(start + Duration::from_millis(2125)),
        Duration::from_millis(2000)
    );
    assert_eq!(app.frame, 0);
}

#[test]
fn guided_ha_only_stages_existing_service_and_compatible_target() {
    let (_, mut app, _dir) = ready();
    let entities = (0..501)
        .map(|i| Entity {
            id: format!("light.lamp{i}"),
            name: format!("Light {i}"),
            state: "off".into(),
        })
        .collect();
    app.install_catalog(Catalog {
        entities,
        services: vec![Service {
            id: "light.turn_off".into(),
            name: "Off".into(),
            response_required: false,
        }],
    });
    assert_eq!(app.ha_matches.len(), 501);
    app.ha_search = "LIGHT 500".into();
    app.filter_entities();
    assert_eq!(app.ha_matches, [500]);
    app.status.ha_connected = true;
    app.ha_service = "light.turn_off".into();
    assert!(app.ha_action().is_err());
    app.ha_target = "light.lamp500".into();
    assert_eq!(
        app.ha_action().unwrap().args,
        r#"{"entity_id":"light.lamp500"}"#
    );
    app.ha_service = "light.toggle".into();
    assert!(app.ha_action().is_err());
}

#[test]
fn old_upload_confirmation_cannot_certify_new_content() {
    let (_, mut app, _dir) = ready();
    let clip = app.art_saved.keys[0].clone();
    app.receive(Event::ArtworkVerified {
        key: 1,
        clip: clip.clone(),
    });
    assert_eq!(app.verified_key, Some(1));
    app.art.keys[0].frames[0].duration_ms = 375;
    app.receive(Event::ArtworkSaved(app.art.clone()));
    assert_eq!(app.verified_key, None);
    app.receive(Event::ArtworkVerified { key: 1, clip });
    assert_eq!(app.verified_key, None);
}
