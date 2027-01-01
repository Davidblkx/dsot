//! Albums, composers and virtual editions.

use super::catalog::id;
use super::*;

/// An artist with an album that has a release of this name.
async fn album(server: &Server) -> (String, String, String) {
    let artist = server.create("/artists", json!({ "name": "Low" })).await;
    let group = json!({ "artist_id": artist, "title": "Trust", "primary_type": "album" });
    let group = server.create("/release-groups", group).await;
    let release = json!({ "release_group_id": group, "title": "Trust", "release_date": "2012" });
    let release = server.create("/releases", release).await;
    (artist, group, release)
}

#[tokio::test]
async fn albums_are_listed_and_edited() {
    let server = Server::open();
    let (artist, group, release) = album(&server).await;
    let albums = server.get("/albums").await;
    assert_eq!(albums[0]["artist_name"], "Low");
    assert_eq!(albums[0]["effective_release_id"], release.as_str());
    assert_eq!(albums[0]["effective_year"], 2012);

    let path = format!("/release-groups/{group}");
    let change = json!({ "first_release_year": 2002, "default_release_id": release,
        "primary_type": "live" });
    let (status, changed) = server.call("PATCH", &path, change).await;
    assert_eq!(
        (status, &changed["first_release_year"]),
        (200, &json!(2002))
    );
    let (_, kept) = server.call("PATCH", &path, json!({})).await;
    assert_eq!(kept, changed);
    let cleared = json!({ "first_release_year": null });
    let (_, cleared) = server.call("PATCH", &path, cleared).await;
    assert_eq!(cleared["first_release_year"], Value::Null);
    assert_eq!(cleared["default_release_id"], release.as_str());
    for (wrong, status) in [
        (json!({ "first_release_year": 2 }), 400),
        (json!({ "default_release_id": artist }), 404),
        (json!({ "year": 2002 }), 422),
    ] {
        assert_eq!(server.call("PATCH", &path, wrong).await.0, status);
    }
    let shown = server.get(&format!("/artists/{artist}")).await;
    let section = &shown["discography"]["live_albums"];
    assert_eq!(section[0]["id"], group.as_str());

    let guest = server.create("/artists", json!({ "name": "Guest" })).await;
    let contributors = format!("{path}/contributors");
    let add = |id: &str| server.call("POST", &contributors, json!({ "artist_id": id }));
    let (status, added) = add(&guest).await;
    assert_eq!((status, &added[0]["name"]), (201, &json!("Guest")));
    assert_eq!(add(&artist).await.0, 400);
    let shown = server.get(&format!("/artists/{guest}")).await;
    let section = &shown["discography"]["appears_on"];
    assert_eq!(section[0]["id"], group.as_str());
    let remove = format!("{contributors}/{guest}");
    let removed = server.call("DELETE", &remove, Value::Null).await;
    assert_eq!(removed, (200, json!([])));
    assert_eq!(server.call("DELETE", &remove, Value::Null).await.0, 404);
}

#[tokio::test]
async fn composers_are_managed() {
    let server = Server::open();
    let (_, group, release) = album(&server).await;
    let composer = json!({ "name": "Chopin", "sort_name": "Chopin, Frederic" });
    let composer = server.create("/composers", composer).await;
    let blank = server.call("POST", "/composers", json!({ "name": "" }));
    assert_eq!(blank.await.0, 400);
    let path = format!("/composers/{composer}");
    let change = json!({ "disambiguation": "pianist" });
    assert_eq!(server.call("PATCH", &path, change).await.0, 200);

    let link = format!("/release-groups/{group}/composers");
    let ids = json!({ "composer_ids": [composer] });
    let (status, linked) = server.call("PUT", &link, ids).await;
    assert_eq!((status, &linked[0]["name"]), (200, &json!("Chopin")));
    assert_eq!(server.get("/composers").await[0]["album_count"], 1);
    let shown = server.get(&path).await;
    assert_eq!(shown["disambiguation"], "pianist");
    assert_eq!(shown["albums"][0]["artist_name"], "Low");
    let shown = server.get(&format!("/releases/{release}")).await;
    assert_eq!(shown["composers"][0]["id"], composer.as_str());
    let found = server.get("/search?q=fred").await;
    assert_eq!(found["composers"][0]["id"], composer.as_str());

    assert_eq!(server.call("DELETE", &path, Value::Null).await.0, 200);
    assert_eq!(server.call("GET", &path, Value::Null).await.0, 404);
    assert_eq!(server.get("/composers").await, json!([]));
}

#[tokio::test]
async fn an_edition_is_found_previewed_and_created() {
    let server = Server::open();
    let (_, group, release) = album(&server).await;
    let recording = server.create("/recordings", json!({ "title": "Amazing Grace" }));
    let recording = recording.await;
    let track = json!({ "release_id": release, "recording_id": recording, "position": 7 });
    server.create("/tracks", track).await;

    let path = format!("/releases/{release}");
    let found = server.get(&format!("{path}/edition-candidates")).await;
    let candidate = &found["candidates"][0];
    assert_eq!(candidate["external_id"], id(1).as_str());
    assert_eq!(candidate["in_library"], false);
    let chosen = json!({ "provider": "musicbrainz", "external_id": id(1) });
    let preview = format!("{path}/virtual-edition/preview");
    let (status, preview) = server.call("POST", &preview, chosen).await;
    assert_eq!(status, 200);
    let found = &preview["matches"][0];
    assert_eq!(found["suggested_recording_id"], recording.as_str());
    assert_eq!(found["confidence"], "exact");

    let request = json!({ "title": "Trust", "release_date": "2002", "mbid": id(1),
        "provider": "musicbrainz", "external_id": id(1), "set_as_default": true,
        "tracks": [{ "disc_number": 1, "position": 1, "title": "Amazing Grace",
                     "recording_id": recording }] });
    let create = format!("{path}/virtual-edition");
    let (status, created) = server.call("POST", &create, request.clone()).await;
    assert_eq!(status, 201, "{created}");
    assert_eq!(created["derived_from_release_id"], release.as_str());
    assert_eq!(created["derived_from"]["id"], release.as_str());
    assert_eq!(created["editions"].as_array().unwrap().len(), 2);
    assert_eq!(
        created["release_group"]["default_release_id"],
        created["id"]
    );
    let shown = server.get(&format!("/release-groups/{group}")).await;
    assert_eq!(shown["effective_release_id"], created["id"]);
    assert_eq!(server.call("POST", &create, request).await.0, 400);
}
