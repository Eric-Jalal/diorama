//! What goes over the wire: a call and its answer, and the wire itself. A store's reader
//! makes calls as plain values and reads answers as plain values; only this carries them.

use bytes::Bytes;
use http_body_util::{BodyExt, Full, Limited};
use hyper_rustls::{HttpsConnector, HttpsConnectorBuilder};
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::TokioExecutor;
use std::time::Duration;

/// One call to a store.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    pub method: &'static str,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

impl Call {
    pub fn get(url: String) -> Call {
        Call { method: "GET", url, headers: Vec::new(), body: String::new() }
    }

    pub fn post(url: String, body: String) -> Call {
        Call { method: "POST", url, headers: Vec::new(), body }
    }

    pub fn with(mut self, headers: &[(String, String)]) -> Call {
        self.headers.extend(headers.iter().cloned());
        self
    }
}

/// What a store answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    pub status: u16,
    pub body: String,
}

/// Carries calls to a store and brings the answers back, each in the place of its call.
/// Calls given together may go at the same time.
pub trait Wire: Send {
    fn send(&mut self, calls: Vec<Call>) -> Vec<Result<Answer, String>>;

    /// How many bytes of answers have come back in all.
    fn received(&self) -> u64;
}

/// The wire over HTTP, with TLS where the address asks for it.
pub struct Http {
    runtime: tokio::runtime::Runtime,
    client: Client<HttpsConnector<HttpConnector>, Full<Bytes>>,
    received: u64,
    together: usize,
    patience: Duration,
}

/// What is sent to a store as Authorization, made of what a person keeps in a variable: a
/// whole header value is sent as it is (it has a space in it: `Bearer …`, `ApiKey …`); a
/// name and a password with a colon between are sent as Basic; anything else as a bearer's
/// token.
pub fn proof(kept: &str) -> String {
    use base64::Engine;
    let kept = kept.trim();
    if kept.contains(' ') {
        kept.to_string()
    } else if kept.contains(':') {
        format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(kept))
    } else {
        format!("Bearer {kept}")
    }
}

/// The names of headers that carry what must not be read by others on the way.
const SECRET: [&str; 3] = ["authorization", "x-amz-security-token", "cookie"];

/// Whether an address is of this machine itself: by its number, or by the one name every
/// machine has for itself. A longer name that ends so is looked up like any other, and may
/// be answered by anybody.
fn local(host: &str) -> bool {
    let host = host.trim_start_matches('[').trim_end_matches(']');
    host == "localhost" || host == "127.0.0.1" || host == "::1"
}

/// Why a call must not be sent, if it must not: its address is no address of a store, or it
/// would carry a secret in the clear to another machine.
pub fn refused(call: &Call) -> Option<String> {
    let Ok(address) = call.url.parse::<http::Uri>() else {
        return Some("the address of the store cannot be read".to_string());
    };
    let host = address.host().unwrap_or("");
    // Who asks is said apart, by a variable that is named: a name and a password in the
    // address would lie on the command line for every program of the machine to read.
    if address.authority().is_some_and(|authority| authority.as_str().contains('@')) {
        return Some("the address names who asks: that is said apart, not in the address".to_string());
    }
    match address.scheme_str() {
        Some("https") => None,
        Some("http") => {
            let secret = call.headers.iter().any(|(name, _)| SECRET.contains(&name.to_lowercase().as_str()));
            (secret && !local(host)).then(|| {
                format!("{host} is asked over http: what proves who asks would be sent in the clear; use https")
            })
        }
        _ => Some("the address of a store begins with http:// or https://".to_string()),
    }
}

impl Http {
    /// How much of an answer is taken at most: a store that sends more is not listened to.
    const MOST: usize = 32 << 20;

    /// A wire that sends so many calls at a time, and waits half a minute for each.
    pub fn new(together: usize) -> Result<Http, String> {
        let runtime =
            tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|error| error.to_string())?;
        // The certificates this machine trusts say which stores are who they say they are.
        // The ciphers are those the program already has for its clusters; where none were
        // chosen yet, those of ring. They have no key exchange that holds against a quantum
        // computer: that needs another library than is built in here.
        #[allow(deprecated)]
        let ciphers = rustls::crypto::CryptoProvider::get_default()
            .cloned()
            .unwrap_or_else(|| std::sync::Arc::new(rustls::crypto::ring::default_provider()));
        let trusted = HttpsConnectorBuilder::new()
            .with_provider_and_native_roots(ciphers)
            .map_err(|error| format!("the certificates this machine trusts could not be read: {error}"))?;
        let connector = trusted.https_or_http().enable_http1().build();
        let client = Client::builder(TokioExecutor::new()).pool_idle_timeout(Duration::from_secs(60)).build(connector);
        Ok(Http { runtime, client, received: 0, together: together.max(1), patience: Duration::from_secs(30) })
    }

    /// How long an answer is waited for.
    pub fn patient(mut self, patience: Duration) -> Http {
        self.patience = patience;
        self
    }
}

/// An error with what caused it, to its root: the first line alone says too little.
fn chain(error: &dyn std::error::Error) -> String {
    let mut said = error.to_string();
    let mut cause = error.source();
    while let Some(under) = cause {
        let next = under.to_string();
        if !said.contains(&next) {
            said.push_str(": ");
            said.push_str(&next);
        }
        cause = under.source();
    }
    said
}

async fn one(
    client: Client<HttpsConnector<HttpConnector>, Full<Bytes>>,
    call: Call,
    patience: Duration,
) -> Result<Answer, String> {
    if let Some(reason) = refused(&call) {
        return Err(reason);
    }
    let mut request = http::Request::builder().method(call.method).uri(&call.url);
    for (name, value) in &call.headers {
        request = request.header(name, value);
    }
    let request = request.body(Full::new(Bytes::from(call.body))).map_err(|error| chain(&error))?;
    let asked = async {
        // A store is not followed elsewhere: an answer that sends on is an answer.
        let response = client.request(request).await.map_err(|error| chain(&error))?;
        let status = response.status().as_u16();
        let body = Limited::new(response.into_body(), Http::MOST).collect().await;
        let body = body.map_err(|error| format!("the answer could not be read: {error}"))?.to_bytes();
        Ok(Answer { status, body: String::from_utf8_lossy(&body).into_owned() })
    };
    match tokio::time::timeout(patience, asked).await {
        Ok(answer) => answer,
        Err(_) => Err(format!("no answer in {} s", patience.as_secs_f32())),
    }
}

impl Wire for Http {
    fn send(&mut self, calls: Vec<Call>) -> Vec<Result<Answer, String>> {
        let (client, patience, together) = (self.client.clone(), self.patience, self.together);
        let answers: Vec<Result<Answer, String>> = self.runtime.block_on(async move {
            let mut answers: Vec<Option<Result<Answer, String>>> = calls.iter().map(|_| None).collect();
            let mut waiting = calls.into_iter().enumerate();
            let mut going = tokio::task::JoinSet::new();
            loop {
                while going.len() < together
                    && let Some((place, call)) = waiting.next()
                {
                    let client = client.clone();
                    going.spawn(async move { (place, one(client, call, patience).await) });
                }
                match going.join_next().await {
                    Some(Ok((place, answer))) => answers[place] = Some(answer),
                    Some(Err(error)) => return vec![Err(format!("a call was dropped: {error}"))],
                    None => break,
                }
            }
            answers.into_iter().map(|answer| answer.unwrap_or_else(|| Err("a call was not made".into()))).collect()
        });
        self.received += answers.iter().flatten().map(|answer| answer.body.len() as u64).sum::<u64>();
        answers
    }

    fn received(&self) -> u64 {
        self.received
    }
}
