//! Curating artists, and watching tasks.

use super::catalog::{acdc, id};
use super::*;

async fn artist(server: &Server, name: &str) -> String {
    server.create("/artists", json!({ "name": name })).await
}

#[tokio::test]
async fn duplicate_artists_are_found_and_merged() {
    let server = Server::open();
    let (target, source) = (
        artist(&server, "AC/DC").await,
        artist(&server, "ACDC").await,
    );
    let group = json!({ "artist_id": source, "title": "Powerage", "primary_type": "album" });
    let group = server.create("/release-groups", group).await;
    let release = json!({ "release_group_id": group, "title": "Powerage" });
    server.create("/releases", release).await;

    let artists = server.get("/artists").await;
    assert_eq!(artists[0]["name"], "AC/DC");
    assert_eq!(artists[0]["release_count"], 0);
    assert_eq!(artists[1]["release_count"], 1);
    let groups = server.get("/artists/duplicates").await;
    assert_eq!(
        (&groups[0]["key"], groups.as_array().unwrap().len()),
        (&json!("acdc"), 1)
    );
    assert_eq!(
        groups[0]["artists"][0]["id"],
        source.as_str(),
        "it has more releases"
    );

    let merge = |sources: Value| {
        let body = json!({ "target_id": target, "source_ids": sources });
        server.call("POST", "/artists/merge", body)
    };
    assert_eq!(merge(json!([target])).await.0, 400);
    assert_eq!(merge(json!([])).await.0, 400);
    assert_eq!(merge(json!(["bogus"])).await.0, 422);
    let (status, report) = merge(json!([source])).await;
    assert_eq!(status, 200);
    assert_eq!(
        (&report["merged_count"], &report["target"]["id"]),
        (&json!(1), &json!(target))
    );
    assert_eq!(merge(json!([source])).await.0, 404);
    assert_eq!(server.get("/artists").await[0]["release_count"], 1);
    assert_eq!(server.get("/artists/duplicates").await, json!([]));
}

#[tokio::test]
async fn artists_are_completed_from_a_catalog() {
    let server = Server::open();
    let artist = artist(&server, "ACDC").await;
    let found = server.get("/catalog/artists/search?q=acdc&limit=5").await;
    assert_eq!(
        (&found["results"][0]["name"], &found["errors"]),
        (&json!("AC/DC"), &json!([]))
    );
    let external_id = found["results"][0]["external_id"].as_str().unwrap();
    let path = format!("/catalog/artists/musicbrainz/{external_id}");
    assert_eq!(
        server.get(&path).await,
        serde_json::to_value(acdc()).unwrap()
    );
    let blank = server.call("GET", "/catalog/artists/search?q=", Value::Null);
    assert_eq!(blank.await.0, 400);

    let path = format!("/artists/{artist}/enrich");
    let request = json!({
        "name": "AC/DC",
        "mbid": id(3),
        "add_aliases": ["Acca Dacca"],
        "external_id": { "provider": "musicbrainz", "external_id": id(3) },
    });
    let (status, report) = server.call("POST", &path, request).await;
    assert_eq!((status, &report["artist"]["name"]), (200, &json!("AC/DC")));
    assert_eq!(
        (&report["aliases_added"], &report["external_id_added"]),
        (&json!(2), &json!(true))
    );
    let shown = server.get(&format!("/artists/{artist}")).await;
    let aliases = shown["aliases"].as_array().unwrap();
    assert!(
        aliases.iter().any(|alias| alias["name"] == "ACDC"),
        "the old name"
    );
    let unknown = server.call("POST", &path, json!({ "nom": "x" })).await;
    assert_eq!(unknown.0, 422);
}

#[tokio::test]
async fn tasks_are_listed_cancelled_and_cleared() {
    let server = Server::open();
    assert_eq!(server.get("/tasks").await, json!([]));
    assert_eq!(
        server.call("POST", "/storage/scan", Value::Null).await.0,
        200
    );
    let tasks = server.get("/tasks").await;
    assert_eq!(
        (&tasks[0]["kind"], &tasks[0]["status"]),
        (&json!("scan"), &json!("completed"))
    );
    let post = async |path: String| server.call("POST", &path, Value::Null).await;
    let cancel = post(format!("/tasks/{}/cancel", tasks[0]["id"]));
    assert_eq!(cancel.await, (200, json!({ "cancelled": false })));
    assert_eq!(post("/tasks/x/cancel".into()).await.0, 400);
    let clear = post("/tasks/clear".into());
    assert_eq!(clear.await, (200, json!({ "cleared": 1 })));
}
