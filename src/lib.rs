//! WordPress REST API v2 client for Laravel for Rust: posts, pages, media uploads, categories,
//! tags, comments and users, authenticated with an application password.

use std::fmt::{self, Display};

use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::http::client::{self, PendingRequest};
use serde_json::{Map, Value, json};

/// Package config, read from `WORDPRESS_*` env vars.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WordpressConfig {
    /// Site URL, `WORDPRESS_BASE_URL` (`https://blog.example.com`).
    pub base_url: String,
    /// `WORDPRESS_USERNAME`.
    pub username: String,
    /// `WORDPRESS_APPLICATION_PASSWORD` (Users → Profile → Application Passwords).
    pub application_password: String,
    /// `WORDPRESS_NAMESPACE`, default `wp-json/wp/v2`.
    pub namespace: String,
}

impl Default for WordpressConfig {
    fn default() -> Self {
        Self {
            base_url: String::new(),
            username: String::new(),
            application_password: String::new(),
            namespace: "wp-json/wp/v2".into(),
        }
    }
}

/// A failed call.
#[derive(Debug)]
pub enum WordpressError {
    /// WordPress refused the call: its `message` (and `code`, like `rest_post_invalid_id`), the
    /// HTTP status and the whole body.
    Api {
        status: u16,
        code: Option<String>,
        message: String,
        body: Value,
    },
    Http(client::Error),
}

impl fmt::Display for WordpressError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Api { message, .. } => f.write_str(message),
            Self::Http(error) => write!(f, "WordPress request failed: {error}"),
        }
    }
}

impl std::error::Error for WordpressError {}

pub type Result<T> = std::result::Result<T, WordpressError>;

/// Query filters (`per_page`, `page`, `search`, `status`, `context`, `_embed`, ...).
pub type Filters<'a> = &'a [(&'a str, &'a str)];

/// WordPress REST API client.
#[derive(Debug, Clone, Default)]
pub struct Wordpress {
    config: WordpressConfig,
}

#[allow(clippy::missing_errors_doc)]
impl Wordpress {
    #[must_use]
    pub fn new(config: WordpressConfig) -> Self {
        Self { config }
    }

    async fn send(&self, request: impl FnOnce(PendingRequest) -> PendingRequest) -> Result<Value> {
        let base = format!(
            "{}/{}",
            self.config.base_url.trim_end_matches('/'),
            self.config.namespace.trim_matches('/')
        );
        let pending = PendingRequest::new()
            .base_url(base)
            .basic_auth(&self.config.username, &self.config.application_password)
            .accept_json();
        let response = request(pending)
            .send()
            .await
            .map_err(WordpressError::Http)?;
        let body: Value = response.json().unwrap_or(Value::Null);
        if response.failed() {
            let status = response.status().as_u16();
            let code = body["code"].as_str().map(str::to_owned);
            let message = body["message"].as_str().map_or_else(
                || format!("WordPress API error (HTTP {status})."),
                str::to_owned,
            );
            return Err(WordpressError::Api {
                status,
                code,
                message,
                body,
            });
        }
        Ok(body)
    }

    pub async fn get(&self, path: &str, filters: Filters<'_>) -> Result<Value> {
        let query: Vec<_> = filters.to_vec();
        self.send(|r| r.get(path).query(query)).await
    }

    pub async fn post(&self, path: &str, body: Value) -> Result<Value> {
        self.send(|r| r.post(path).json(body)).await
    }

    pub async fn put(&self, path: &str, body: Value) -> Result<Value> {
        self.send(|r| r.put(path).json(body)).await
    }

    pub async fn delete(&self, path: &str, params: Filters<'_>) -> Result<Value> {
        let query: Vec<_> = params.to_vec();
        self.send(|r| r.delete(path).query(query)).await
    }

    const fn resource(&self, path: &'static str) -> Resource<'_> {
        Resource(self, path)
    }

    #[must_use]
    pub const fn posts(&self) -> Resource<'_> {
        self.resource("/posts")
    }

    #[must_use]
    pub const fn pages(&self) -> Resource<'_> {
        self.resource("/pages")
    }

    #[must_use]
    pub const fn media(&self) -> Resource<'_> {
        self.resource("/media")
    }

    #[must_use]
    pub const fn categories(&self) -> Resource<'_> {
        self.resource("/categories")
    }

    #[must_use]
    pub const fn tags(&self) -> Resource<'_> {
        self.resource("/tags")
    }

    #[must_use]
    pub const fn comments(&self) -> Resource<'_> {
        self.resource("/comments")
    }

    #[must_use]
    pub const fn users(&self) -> Resource<'_> {
        self.resource("/users")
    }

    /// The authenticated user.
    pub async fn current_user(&self, filters: Filters<'_>) -> Result<Value> {
        self.get("/users/me", filters).await
    }

    /// Uploads a file as the raw body; `attributes` (`title`, `alt_text`, `caption`, `post`) go
    /// in the query string.
    pub async fn upload_media(
        &self,
        filename: &str,
        contents: Vec<u8>,
        mime_type: &str,
        attributes: Filters<'_>,
    ) -> Result<Value> {
        let query: Vec<_> = attributes.to_vec();
        let disposition = format!("attachment; filename=\"{}\"", filename.replace('"', ""));
        self.send(|r| {
            r.header("Content-Disposition", disposition)
                .post("/media")
                .query(query)
                .body(contents, mime_type)
        })
        .await
    }

    pub async fn create_category(
        &self,
        name: &str,
        slug: Option<&str>,
        attributes: Value,
    ) -> Result<Value> {
        self.categories().create(term(name, slug, attributes)).await
    }

    pub async fn create_tag(
        &self,
        name: &str,
        slug: Option<&str>,
        attributes: Value,
    ) -> Result<Value> {
        self.tags().create(term(name, slug, attributes)).await
    }
}

fn term(name: &str, slug: Option<&str>, attributes: Value) -> Value {
    let mut body = Map::new();
    body.insert("name".into(), json!(name));
    if let Some(slug) = slug {
        body.insert("slug".into(), json!(slug));
    }
    if let Value::Object(attributes) = attributes {
        body.extend(attributes);
    }
    Value::Object(body)
}

/// One collection (`/posts`, `/media`, ...).
pub struct Resource<'a>(&'a Wordpress, &'static str);

#[allow(clippy::missing_errors_doc)]
impl Resource<'_> {
    pub async fn list(&self, filters: Filters<'_>) -> Result<Value> {
        self.0.get(self.1, filters).await
    }

    pub async fn get(&self, id: impl Display, filters: Filters<'_>) -> Result<Value> {
        self.0.get(&format!("{}/{id}", self.1), filters).await
    }

    pub async fn create(&self, attributes: Value) -> Result<Value> {
        self.0.post(self.1, attributes).await
    }

    pub async fn update(&self, id: impl Display, attributes: Value) -> Result<Value> {
        self.0.put(&format!("{}/{id}", self.1), attributes).await
    }

    /// `force`: delete for good instead of trashing (required by media, categories, tags).
    pub async fn delete(&self, id: impl Display, force: bool) -> Result<Value> {
        let force = if force { "true" } else { "false" };
        self.0
            .delete(&format!("{}/{id}", self.1), &[("force", force)])
            .await
    }
}

/// Reads `WORDPRESS_*` and registers a shared [`Wordpress`] (`Inject<Wordpress>`).
pub struct WordpressServiceProvider;

impl ServiceProvider for WordpressServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        let defaults = WordpressConfig::default();
        config.set(WordpressConfig {
            base_url: env.get("WORDPRESS_BASE_URL").unwrap_or_default(),
            username: env.get("WORDPRESS_USERNAME").unwrap_or_default(),
            application_password: env
                .get("WORDPRESS_APPLICATION_PASSWORD")
                .unwrap_or_default(),
            namespace: env
                .get::<String>("WORDPRESS_NAMESPACE")
                .filter(|v| !v.is_empty())
                .unwrap_or(defaults.namespace),
        });
    }

    fn register(&self, app: &mut Registrar) {
        let config = app.config().section::<WordpressConfig>().clone();
        app.instance(Wordpress::new(config));
    }
}
