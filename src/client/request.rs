use std::borrow::Cow;
use std::marker::PhantomData;

use reqwest::header::HeaderMap;
use serde::{de::DeserializeOwned, de::IgnoredAny, Serialize};
use serde_json::Value;

use crate::{
    api::{Endpoint, Response},
    error::{ClientError, YandexMusicError},
    API_PATH,
};

/// Request body, either form data or JSON data
pub enum RequestBody<T = ()> {
    Form(T),
    Json(Value),
    Empty,
}

/// Request options for API calls
pub struct RequestOptions<T> {
    /// Additional headers to include with the request
    pub headers: Option<HeaderMap>,
    /// Body data for POST requests
    pub body: RequestBody<T>,
}

impl<T> Default for RequestOptions<T> {
    fn default() -> Self {
        Self {
            headers: None,
            body: RequestBody::Empty,
        }
    }
}

impl<T> RequestOptions<T> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_headers(mut self, headers: HeaderMap) -> Self {
        self.headers = Some(headers);
        self
    }

    pub fn with_form_data(mut self, form_data: T) -> Self {
        self.body = RequestBody::Form(form_data);
        self
    }

    pub fn with_json_data(mut self, json_data: Value) -> Self {
        self.body = RequestBody::Json(json_data);
        self
    }
}

/// Generic form parameter builder for API requests.
pub struct FormParams<T> {
    params: Vec<(Cow<'static, str>, T)>,
    _marker: PhantomData<T>,
}

impl<T> FormParams<T> {
    /// Create a new empty form parameter collection.
    pub fn new() -> Self {
        Self {
            params: Vec::new(),
            _marker: PhantomData,
        }
    }

    /// Add a parameter to the collection.
    pub fn param<K, V>(mut self, key: K, value: V) -> Self
    where
        K: Into<Cow<'static, str>>,
        V: Into<T>,
    {
        self.params.push((key.into(), value.into()));
        self
    }

    /// Add an optional parameter to the collection.
    pub fn opt_param<K, V>(mut self, key: K, value: Option<V>) -> Self
    where
        K: Into<Cow<'static, str>>,
        V: Into<T>,
    {
        if let Some(v) = value {
            self.params.push((key.into(), v.into()));
        }
        self
    }

    /// Build the parameters into a vector.
    pub fn build(self) -> Vec<(Cow<'static, str>, T)> {
        self.params
    }
}

impl<T> Default for FormParams<T> {
    fn default() -> Self {
        Self::new()
    }
}

/// Helper trait for converting types to API parameters.
pub trait IntoApiParam<T> {
    fn into_param(self) -> T;
}

/// Builds the request for `endpoint`: `url` when given, otherwise its path on
/// the API host, with the endpoint's headers and body applied.
fn build_request<P>(
    client: &reqwest::Client,
    endpoint: &P,
    url: Option<String>,
) -> reqwest::RequestBuilder
where
    P: Endpoint,
    <P as Endpoint>::Options: Serialize,
{
    let method = <P as Endpoint>::METHOD;
    let options = endpoint.options();
    let url = url.unwrap_or_else(|| format!("{}{}", API_PATH, endpoint.path()));
    let mut request_builder = client.request(method, url);

    if let Some(headers) = options.headers {
        request_builder = request_builder.headers(headers);
    }

    match options.body {
        RequestBody::Form(form) => request_builder.form(&form),
        RequestBody::Json(json) => request_builder.json(&json),
        RequestBody::Empty => request_builder,
    }
}

/// Error for a response with a non-success status: the API's own error when it
/// sent one in the body, a generic one otherwise.
async fn status_error(response: reqwest::Response) -> ClientError {
    let status = response.status();
    let envelope = response
        .json::<Response<IgnoredAny>>()
        .await
        .ok()
        .and_then(|envelope| envelope.error);
    if let Some(mut error) = envelope {
        error.status = Some(status.as_u16());
        return error.into();
    }

    ClientError::YandexMusicError {
        error: YandexMusicError {
            name: "RequestFailed".to_string(),
            message: Some(format!("Request failed with status code: {status}")),
            status: Some(status.as_u16()),
        },
    }
}

/// Sends the request and parses the standard `{ result, error }` envelope.
/// A failed status is an error; a successful one still carries `error` when the
/// API reports a problem in the body.
async fn send_envelope<P, T>(
    client: &reqwest::Client,
    endpoint: &P,
    url: Option<String>,
) -> Result<Response<T>, ClientError>
where
    P: Endpoint,
    T: DeserializeOwned,
    <P as Endpoint>::Options: Serialize,
{
    let response = build_request(client, endpoint, url).send().await?;
    if !response.status().is_success() {
        return Err(status_error(response).await);
    }

    let response: Response<T> = response.json().await?;
    match response.error {
        Some(error) => Err(error.into()),
        None => Ok(response),
    }
}

/// Sends the request and returns the envelope's `result`.
pub(crate) async fn send_request<P, T>(
    client: &reqwest::Client,
    endpoint: &P,
    url: Option<String>,
) -> Result<T, ClientError>
where
    P: Endpoint,
    T: DeserializeOwned,
    <P as Endpoint>::Options: Serialize,
{
    send_envelope(client, endpoint, url)
        .await?
        .result
        .ok_or_else(|| ClientError::YandexMusicError {
            error: YandexMusicError {
                name: "MissingResult".to_string(),
                message: Some("API response contains no result".to_string()),
                status: None,
            },
        })
}

/// Sends the request and only checks it succeeded. The body, if any, is not
/// required to carry a `result`.
pub(crate) async fn send_request_unit<P>(
    client: &reqwest::Client,
    endpoint: &P,
    url: Option<String>,
) -> Result<(), ClientError>
where
    P: Endpoint,
    <P as Endpoint>::Options: Serialize,
{
    send_envelope::<P, IgnoredAny>(client, endpoint, url)
        .await
        .map(|_| ())
}

/// Sends the request and parses the whole response body straight into `T`,
/// for endpoints that do not return the standard envelope. The API's error
/// body on a failed status is not read here.
pub(crate) async fn send_request_direct<P, T>(
    client: &reqwest::Client,
    endpoint: &P,
    url: Option<String>,
) -> Result<T, ClientError>
where
    P: Endpoint,
    T: DeserializeOwned,
    <P as Endpoint>::Options: Serialize,
{
    let response = build_request(client, endpoint, url).send().await?;
    let status = response.status();
    if !status.is_success() {
        return Err(ClientError::YandexMusicError {
            error: YandexMusicError {
                name: "RequestFailed".to_string(),
                message: Some(format!("Request failed with status code: {status}")),
                status: Some(status.as_u16()),
            },
        });
    }

    Ok(response.json::<T>().await?)
}

#[cfg(test)]
mod tests {
    use super::Response;
    use crate::model::track::TrackMajor;

    /// The success path parses `result` straight into the target type, in one pass.
    #[test]
    fn response_result_deserializes_directly() {
        let body = r#"{
            "invocationInfo": {"hostname": "h", "req-id": "r", "exec-duration-millis": 5},
            "result": [{"id": 1, "name": "A"}]
        }"#;
        let response: Response<Vec<TrackMajor>> = serde_json::from_str(body).unwrap();

        assert!(response.error.is_none());
        let majors = response.result.unwrap();
        assert_eq!(majors[0].id, "1");
        assert_eq!(majors[0].name, "A");
    }

    #[test]
    fn response_parses_error_without_a_result() {
        let body = r#"{
            "invocationInfo": {"hostname": "h", "req-id": "r", "exec-duration-millis": 5},
            "error": {"name": "NotFound", "message": "no such track"}
        }"#;
        let response: Response<serde::de::IgnoredAny> = serde_json::from_str(body).unwrap();

        assert_eq!(response.error.unwrap().name, "NotFound");
    }

    use super::*;
    use reqwest::Method;

    /// Answers one request with `status` and `body`, then stops.
    async fn serve_once(status: &'static str, body: &'static str) -> String {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/test", listener.local_addr().unwrap());
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = [0; 4096];
            let _ = socket.read(&mut request).await;
            let _ = socket
                .write_all(format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes())
                .await;
        });
        url
    }

    struct TestEndpoint;

    impl Endpoint for TestEndpoint {
        type Options = ();
        const METHOD: Method = Method::GET;

        fn path(&self) -> Cow<'static, str> {
            "test".into()
        }

        fn options(&self) -> RequestOptions<Self::Options> {
            RequestOptions::default()
        }
    }

    #[tokio::test]
    async fn failed_status_takes_the_api_error_and_adds_its_status() {
        let url = serve_once(
            "404 Not Found",
            r#"{"invocationInfo": {"hostname": "h", "req-id": "r", "exec-duration-millis": 5}, "error": {"name": "NotFound", "message": "no such track"}}"#,
        )
        .await;
        let error = send_request::<_, Value>(&reqwest::Client::new(), &TestEndpoint, Some(url))
            .await
            .unwrap_err();

        let ClientError::YandexMusicError { error } = error else {
            panic!("expected an API error, got {error:?}");
        };
        assert_eq!(error.name, "NotFound");
        assert_eq!(error.status, Some(404));
    }

    #[tokio::test]
    async fn failed_status_without_api_error_reports_the_status() {
        let url = serve_once("503 Service Unavailable", "later").await;
        let error = send_request::<_, Value>(&reqwest::Client::new(), &TestEndpoint, Some(url))
            .await
            .unwrap_err();

        let ClientError::YandexMusicError { error } = error else {
            panic!("expected an API error, got {error:?}");
        };
        assert_eq!(error.name, "RequestFailed");
        assert_eq!(error.status, Some(503));
    }

    #[tokio::test]
    async fn unit_request_does_not_need_a_result() {
        let url = serve_once(
            "200 OK",
            r#"{"invocationInfo": {"hostname": "h", "req-id": "r", "exec-duration-millis": 5}, "result": {}}"#,
        )
        .await;
        send_request_unit(&reqwest::Client::new(), &TestEndpoint, Some(url))
            .await
            .unwrap();

        let url = serve_once(
            "200 OK",
            r#"{"invocationInfo": {"hostname": "h", "req-id": "r", "exec-duration-millis": 5}}"#,
        )
        .await;
        let error = send_request::<_, Value>(&reqwest::Client::new(), &TestEndpoint, Some(url))
            .await
            .unwrap_err();

        let ClientError::YandexMusicError { error } = error else {
            panic!("expected an API error, got {error:?}");
        };
        assert_eq!(error.name, "MissingResult");
    }
}
