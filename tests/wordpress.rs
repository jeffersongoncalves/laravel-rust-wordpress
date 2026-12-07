use laravel::config::Env;
use laravel::http::client;
use laravel::testing::prelude::*;
use laravel_rust_wordpress::{Wordpress, WordpressConfig, WordpressError};
use serde_json::{Value, json};

fn wp() -> Wordpress {
    Wordpress::new(WordpressConfig {
        base_url: "https://blog.test".into(),
        username: "admin".into(),
        application_password: "abcd efgh".into(),
        ..WordpressConfig::default()
    })
}

fn app() -> Application {
    Application::configure()
        .replace_env(Env::default())
        .create()
}

#[tokio::test]
async fn calls_the_api() {
    app()
        .scope(async || {
            let http = client::fake().with("*", json!({ "id": 5 }));
            let wp = wp();
            wp.posts()
                .list(&[("status", "draft"), ("per_page", "5")])
                .await?;
            wp.posts()
                .create(json!({ "title": "Hello", "status": "publish" }))
                .await?;
            wp.create_category("News", Some("news"), json!({ "parent": 2 }))
                .await?;
            wp.upload_media(
                "cat.png",
                b"PNG".to_vec(),
                "image/png",
                &[("alt_text", "A cat")],
            )
            .await?;
            wp.media().delete(9, true).await?;

            let sent = http.sent();
            assert_eq!(
                sent[0].url(),
                "https://blog.test/wp-json/wp/v2/posts?status=draft&per_page=5"
            );
            assert_eq!(
                sent[0].header("authorization"),
                Some("Basic YWRtaW46YWJjZCBlZmdo")
            );
            assert_eq!(
                sent[2].json::<Value>().unwrap(),
                json!({ "name": "News", "slug": "news", "parent": 2 })
            );
            assert_eq!(
                sent[3].url(),
                "https://blog.test/wp-json/wp/v2/media?alt_text=A+cat"
            );
            assert_eq!(sent[3].header("content-type"), Some("image/png"));
            assert_eq!(
                sent[3].header("content-disposition"),
                Some("attachment; filename=\"cat.png\"")
            );
            assert_eq!(sent[3].body(), b"PNG");
            assert_eq!(
                sent[4].url(),
                "https://blog.test/wp-json/wp/v2/media/9?force=true"
            );
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn reports_errors() {
    app()
        .scope(async || {
            let _http = client::fake().with(
                "*",
                client::response()
                    .status(404)
                    .json(json!({ "code": "rest_post_invalid_id", "message": "Invalid post ID.", "data": { "status": 404 } })),
            );
            match wp().posts().get(1, &[]).await {
                Err(WordpressError::Api { status, code, message, .. }) => {
                    assert_eq!((status, code.as_deref(), message.as_str()), (404, Some("rest_post_invalid_id"), "Invalid post ID."));
                }
                other => panic!("{other:?}"),
            }
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}
