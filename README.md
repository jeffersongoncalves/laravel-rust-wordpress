![Laravel Rust WordPress](banners/laravel-rust-wordpress.png)

# Laravel Rust WordPress

[![Release](https://img.shields.io/github/v/release/jeffersongoncalves/laravel-rust-wordpress?style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-wordpress/releases)
[![Tests](https://img.shields.io/github/actions/workflow/status/jeffersongoncalves/laravel-rust-wordpress/tests.yml?branch=main&label=tests&style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-wordpress/actions/workflows/tests.yml)
[![License](https://img.shields.io/github/license/jeffersongoncalves/laravel-rust-wordpress?style=flat-square)](LICENSE.md)

[WordPress](https://wordpress.org/) REST API v2 client for [Laravel for Rust](https://laravel.com/rust): posts, pages, media uploads, categories, tags, comments and users, authenticated with an application password.

Rust port of [jeffersongoncalves/laravel-wordpress](https://github.com/jeffersongoncalves/laravel-wordpress). The PHP package's `listX/getX/createX/updateX/deleteX` methods become one `Resource` per collection; calls return the decoded JSON and failures are `Err` with WordPress's status, `code` and `message`.

> Laravel for Rust is in beta (0.x). This crate follows it and may break with it until 1.0.

## Installation

```toml
[dependencies]
laravel-rust-wordpress = { git = "https://github.com/jeffersongoncalves/laravel-rust-wordpress" }
```

```rust
providers.add(laravel_rust_wordpress::WordpressServiceProvider);
```

| Env | Default | |
|---|---|---|
| `WORDPRESS_BASE_URL` | empty | Site URL, e.g. `https://blog.example.com` |
| `WORDPRESS_USERNAME` | empty | |
| `WORDPRESS_APPLICATION_PASSWORD` | empty | Users → Profile → Application Passwords |
| `WORDPRESS_NAMESPACE` | `wp-json/wp/v2` | |

## Usage

```rust
use laravel::container::Inject;
use laravel_rust_wordpress::Wordpress;
use serde_json::json;

async fn publish(wp: Inject<Wordpress>, image: Vec<u8>) -> laravel::Result<()> {
    let media = wp.upload_media("cover.jpg", image, "image/jpeg", &[("alt_text", "Cover")]).await?;
    let category = wp.create_category("News", Some("news"), json!({})).await?;
    wp.posts()
        .create(json!({
            "title": "Hello world",
            "content": "<p>First post</p>",
            "status": "publish",
            "featured_media": media["id"],
            "categories": [category["id"]],
        }))
        .await?;
    Ok(())
}
```

Collections: `posts()`, `pages()`, `media()`, `categories()`, `tags()`, `comments()`, `users()`. Each has `list(filters)`, `get(id, filters)`, `create(attrs)`, `update(id, attrs)` and `delete(id, force)`.

| Shortcuts | |
|---|---|
| `upload_media(filename, bytes, mime, attrs)` | Raw-body upload with `Content-Disposition` |
| `create_category(name, slug, attrs)`, `create_tag(name, slug, attrs)` | |
| `current_user(filters)` | `/users/me` |

`get/post/put/delete` reach any other endpoint under the namespace.

## Errors

`Result<Value, WordpressError>`: `Api { status, code, message, body }`, `Http(..)`.

## Testing

```bash
cargo test
```

## License

The MIT License (MIT). See [LICENSE](LICENSE.md).
