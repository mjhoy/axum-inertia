use crate::partial::Partial;
use axum::extract::{FromRequestParts, OriginalUri};
use http::{request::Parts, HeaderMap, HeaderValue, StatusCode};

/// Inertia-related information in the request.
///
/// See more info here: https://inertiajs.com/the-protocol.
#[derive(Clone, Debug)]
pub(crate) struct Request {
    pub(crate) is_xhr: bool,
    pub(crate) version: Option<String>,
    /// When using nested services, the `url` will include the full path.
    pub(crate) url: String,
    pub(crate) partial: Option<Partial>,
}

impl Request {
    #[cfg(test)]
    pub(crate) fn test_request() -> Request {
        Request {
            is_xhr: true,
            version: None,
            url: "/foo/bar".to_string(),
            partial: None,
        }
    }
}

impl<S> FromRequestParts<S> for Request
where
    S: Send + Sync,
{
    type Rejection = (StatusCode, HeaderMap<HeaderValue>);

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let original_uri = OriginalUri::from_request_parts(parts, state)
            .await
            .unwrap_or_else(|e| match e {});
        let url = original_uri.to_string();
        let is_xhr = parts
            .headers
            .get("X-Inertia")
            .map(|s| s.to_str().map(|s| s == "true"))
            .transpose()
            .map_err(|_err| (StatusCode::BAD_REQUEST, HeaderMap::new()))?
            .unwrap_or(false);
        let version = parts
            .headers
            .get("X-Inertia-Version")
            .map(|s| s.to_str().map(|s| s.to_string()))
            .transpose()
            .map_err(|_err| (StatusCode::BAD_REQUEST, HeaderMap::new()))?;
        let partial_data = parts
            .headers
            .get("X-Inertia-Partial-Data")
            .map(|s| s.to_str().map(|s| s.to_string()))
            .transpose()
            .map(|s| s.map(|s| s.split(',').map(|s| s.to_owned()).collect::<Vec<_>>()))
            .map_err(|_err| (StatusCode::BAD_REQUEST, HeaderMap::new()))?;
        let partial_component = parts
            .headers
            .get("X-Inertia-Partial-Component")
            .map(|s| s.to_str().map(|s| s.to_string()))
            .transpose()
            .map_err(|_err| (StatusCode::BAD_REQUEST, HeaderMap::new()))?;
        // TODO: trace warning if we have one of data/component without the other
        // TODO: should this enforce is_xhr is true?
        let partial = match (partial_data, partial_component) {
            (Some(props), Some(component)) => Some(Partial { props, component }),
            _ => None,
        };

        Ok(Request {
            is_xhr,
            version,
            url,
            partial,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_helpers::get_ok;
    use axum::{self, routing::get, Router};

    #[tokio::test]
    async fn it_extracts_inertia_xhr() {
        async fn handler(req: Request) {
            assert!(req.is_xhr);
        }
        let app = Router::new().route("/test", get(handler));
        get_ok(app, "/test", &[("X-Inertia", "true")]).await;
    }

    #[tokio::test]
    async fn it_extracts_a_false_value_for_x_inertia() {
        async fn handler(req: Request) {
            assert!(!req.is_xhr);
        }
        let app = Router::new().route("/test", get(handler));
        get_ok(app, "/test", &[("X-Inertia", "false")]).await;
    }

    #[tokio::test]
    async fn it_extracts_a_version_string() {
        async fn handler(req: Request) {
            assert_eq!(req.version, Some("version".to_string()));
        }
        let app = Router::new().route("/test", get(handler));
        get_ok(app, "/test", &[("X-Inertia-Version", "version")]).await;
    }

    #[tokio::test]
    async fn it_works_with_no_version() {
        async fn handler(req: Request) {
            assert_eq!(req.version, None);
        }
        let app = Router::new().route("/test", get(handler));
        get_ok(app, "/test", &[]).await;
    }

    #[tokio::test]
    async fn it_extracts_partial_data() {
        async fn handler(req: Request) {
            assert!(req.partial.is_some());
            let partial = req.partial.unwrap();
            assert_eq!(partial.props, vec!("one".to_string(), "two".to_string()));
            assert_eq!(partial.component, "PartialComponent");
        }
        let app = Router::new().route("/test", get(handler));
        get_ok(
            app,
            "/test",
            &[
                ("X-Inertia", "true"),
                ("X-Inertia-Partial-Component", "PartialComponent"),
                ("X-Inertia-Partial-Data", "one,two"),
            ],
        )
        .await;
    }

    #[tokio::test]
    async fn it_does_not_extract_partial_data_when_missing_headers() {
        async fn handler(req: Request) {
            assert!(req.partial.is_none());
        }
        let app = Router::new().route("/test", get(handler));

        get_ok(
            app.clone(),
            "/test",
            &[("X-Inertia", "true"), ("X-Inertia-Partial-Data", "one,two")],
        )
        .await;
        get_ok(
            app,
            "/test",
            &[
                ("X-Inertia", "true"),
                ("X-Inertia-Partial-Component", "PartialComponent"),
            ],
        )
        .await;
    }

    #[tokio::test]
    async fn it_extracts_urls_for_simple_routes() {
        async fn handler(req: Request) {
            assert_eq!(req.url, "/test".to_string());
        }
        let app = Router::new().route("/test", get(handler));
        get_ok(app, "/test", &[]).await;
    }

    #[tokio::test]
    async fn it_extracts_urls_with_query() {
        async fn handler(req: Request) {
            assert_eq!(req.url, "/test?hello=world".to_string());
        }
        let app = Router::new().route("/test", get(handler));
        get_ok(app, "/test?hello=world", &[]).await;
    }

    #[tokio::test]
    async fn it_extracts_original_urls_for_nested_routers() {
        async fn handler(req: Request) {
            assert_eq!(req.url, "/outer/test".to_string());
        }
        let inner = Router::new().route("/test", get(handler));
        let outer = Router::new().nest_service("/outer", inner);
        get_ok(outer, "/outer/test", &[]).await;
    }
}
