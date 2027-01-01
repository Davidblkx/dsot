//! Playlists and queues.

use super::*;

/// Recordings with these titles.
async fn recordings(server: &Server, titles: &[&str]) -> Vec<String> {
    let mut ids = Vec::new();
    for title in titles {
        ids.push(
            server
                .create("/recordings", json!({ "title": title }))
                .await,
        );
    }
    ids
}

fn titles(list: &Value) -> Vec<&str> {
    let items = list["items"].as_array().unwrap();
    items
        .iter()
        .map(|item| item["title"].as_str().unwrap())
        .collect()
}

#[tokio::test]
async fn playlists_are_managed() {
    let server = Server::open();
    let ids = recordings(&server, &["A", "B"]).await;
    let input = json!({ "name": "Mix", "recording_ids": [ids[0]] });
    let id = server.create("/playlists", input).await;
    let blank = server.call("POST", "/playlists", json!({ "name": " " }));
    assert_eq!(blank.await.0, 400);
    let path = format!("/playlists/{id}");
    let change = json!({ "description": "for the car" });
    let (_, changed) = server.call("PATCH", &path, change).await;
    assert_eq!(
        (&changed["name"], &changed["description"]),
        (&json!("Mix"), &json!("for the car"))
    );

    let items = format!("{path}/items");
    let (_, added) = server
        .call("POST", &items, json!({ "recording_ids": ids }))
        .await;
    assert_eq!(titles(&added), ["A", "A", "B"]);
    assert_eq!(server.call("POST", &items, Value::Null).await.0, 400);
    let last = added["items"][2]["id"].as_str().unwrap();
    let to_start = json!({ "item_id": last, "new_index": 0 });
    let (_, moved) = server
        .call("POST", &format!("{path}/reorder"), to_start)
        .await;
    assert_eq!(titles(&moved), ["B", "A", "A"]);
    let remove = format!("{items}/{last}");
    let (_, removed) = server.call("DELETE", &remove, Value::Null).await;
    assert_eq!(titles(&removed), ["A", "A"]);
    assert_eq!(server.call("DELETE", &remove, Value::Null).await.0, 404);

    let (status, copy) = server
        .call("POST", &format!("{path}/duplicate"), Value::Null)
        .await;
    assert_eq!((status, &copy["name"]), (201, &json!("Mix (copy)")));
    assert_eq!(server.get("/playlists").await[0]["track_count"], 2);
    assert_eq!(
        server.get("/search?q=car").await["playlists"][0]["id"],
        id.as_str()
    );
    assert_eq!(server.call("DELETE", &path, Value::Null).await.0, 200);
    assert_eq!(server.call("GET", &path, Value::Null).await.0, 404);
}

#[tokio::test]
async fn queues_are_started_and_changed() {
    let server = Server::open();
    let ids = recordings(&server, &["A", "B", "C"]).await;
    assert_eq!(server.get("/queues/active").await, Value::Null);
    let (_, started) = server
        .call(
            "POST",
            "/queues/enqueue",
            json!({ "recording_ids": [ids[0]] }),
        )
        .await;
    assert_eq!(
        (titles(&started), &started["live"]),
        (vec!["A"], &json!(true))
    );
    let path = format!("/queues/{}", started["id"].as_str().unwrap());
    let post = async |action: &str, body: Value| {
        let (status, body) = server.call("POST", &format!("{path}/{action}"), body).await;
        assert!(status < 300, "{action}: {body}");
        body
    };
    for (id, next) in [(&ids[1], false), (&ids[2], true)] {
        let body = json!({ "recording_ids": [id], "next": next });
        server.call("POST", "/queues/enqueue", body).await;
    }
    let queue = server.get("/queues/active").await;
    assert_eq!(titles(&queue), ["A", "C", "B"]);
    let item = |index: usize| queue["items"][index]["id"].clone();
    let moved = post("reorder", json!({ "item_id": item(2), "new_index": 1 })).await;
    assert_eq!(titles(&moved), ["A", "B", "C"]);
    assert_eq!(post("next", Value::Null).await, Value::Null, "no files");
    assert_eq!(post("previous", Value::Null).await, Value::Null);

    let put = async |action: &str, body: Value| {
        server.call("PUT", &format!("{path}/{action}"), body).await
    };
    let (_, active) = put("active-item", json!({ "item_id": item(1) })).await;
    assert_eq!(active["active_item_id"], item(1));
    assert_eq!(
        put("loop", json!({ "mode": "queue" })).await.1["loop_mode"],
        "queue"
    );
    assert_eq!(put("loop", json!({ "mode": "twice" })).await.0, 400);
    assert_eq!(titles(&post("shuffle", Value::Null).await), ["A", "B", "C"]);

    let saved = post("save-playlist", json!({ "name": "Saved" })).await;
    let remove = format!("{path}/items/{}", item(0).as_str().unwrap());
    let (_, removed) = server.call("DELETE", &remove, Value::Null).await;
    assert_eq!(titles(&removed), ["B", "C"]);
    let synced = post("sync-playlist", json!({ "playlist_id": saved["id"] })).await;
    assert_eq!(
        (titles(&synced), &synced["active_item_id"]),
        (vec!["A", "B", "C"], &item(1))
    );

    let request = json!({ "playlist_id": saved["id"], "start_index": 1 });
    let (status, other) = server.call("POST", "/queues/start", request).await;
    assert_eq!((status, &other["name"]), (201, &json!("Saved")));
    assert_eq!(other["active_item_id"], other["items"][1]["id"]);
    assert_eq!(
        server.call("POST", "/queues/start", Value::Null).await.0,
        400
    );
    // The first one was too short to be kept.
    assert_eq!(server.get("/queues").await.as_array().unwrap().len(), 1);
    let path = format!("/queues/{}", other["id"].as_str().unwrap());
    let (_, resumed) = server
        .call("POST", &format!("{path}/resume"), Value::Null)
        .await;
    assert_eq!(resumed["is_active_here"], true);
    assert_eq!(server.call("DELETE", &path, Value::Null).await.0, 200);
    assert_eq!(server.get("/queues/active").await, Value::Null);
}
