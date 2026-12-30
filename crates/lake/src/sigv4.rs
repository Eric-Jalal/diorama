//! Signing a call for Amazon, the way it is described as Signature Version 4: the call is
//! written out in one agreed form, hashed, and the hash signed with a key derived from the
//! secret, the day, the Region and the service.

use crate::ask::encoded;
use crate::http::Call;
use diorama_model::calendar;
use ring::{digest, hmac};

/// The keys a call is signed with. They are never printed.
#[derive(Clone)]
pub struct Keys {
    pub id: String,
    pub secret: String,
    /// What goes with keys that were lent for a while.
    pub token: Option<String>,
}

impl std::fmt::Debug for Keys {
    fn fmt(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(to, "Keys({}…)", self.id.chars().take(4).collect::<String>())
    }
}

impl Keys {
    /// The keys in the variables every Amazon tool reads, as `of` gives them.
    pub fn of_variables(of: &dyn Fn(&str) -> Option<String>) -> Result<Keys, String> {
        let held = |name: &str| of(name).filter(|value| !value.is_empty());
        match (held("AWS_ACCESS_KEY_ID"), held("AWS_SECRET_ACCESS_KEY")) {
            (Some(id), Some(secret)) => Ok(Keys { id, secret, token: held("AWS_SESSION_TOKEN") }),
            _ => Err("AWS_ACCESS_KEY_ID and AWS_SECRET_ACCESS_KEY are not both set".into()),
        }
    }

    /// The keys of one profile in the text of a shared credentials file.
    pub fn of_profile(file: &str, profile: &str) -> Result<Keys, String> {
        let mut inside = false;
        let (mut id, mut secret, mut token) = (None, None, None);
        for line in file.lines().map(str::trim) {
            // A line that begins with a bracket begins a profile, whatever follows the name:
            // a note after it must not leave the keys under it to the profile before.
            if let Some(rest) = line.strip_prefix('[') {
                inside = rest.split_once(']').is_some_and(|(name, _)| name.trim() == profile);
            } else if let (true, Some((name, value))) = (inside, line.split_once('=')) {
                let value = Some(value.trim().to_string()).filter(|value| !value.is_empty());
                match name.trim() {
                    "aws_access_key_id" => id = value,
                    "aws_secret_access_key" => secret = value,
                    "aws_session_token" => token = value,
                    _ => {}
                }
            }
        }
        match (id, secret) {
            (Some(id), Some(secret)) => Ok(Keys { id, secret, token }),
            _ => Err(format!("the profile {profile} has no keys in the credentials file")),
        }
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn hashed(text: &[u8]) -> String {
    hex(digest::digest(&digest::SHA256, text).as_ref())
}

fn keyed(key: &[u8], text: &str) -> Vec<u8> {
    hmac::sign(&hmac::Key::new(hmac::HMAC_SHA256, key), text.as_bytes()).as_ref().to_vec()
}

/// The key a day's calls to one service in one Region are signed with.
pub fn signing_key(secret: &str, day: &str, region: &str, service: &str) -> Vec<u8> {
    let day = keyed(format!("AWS4{secret}").as_bytes(), day);
    let region = keyed(&day, region);
    let service = keyed(&region, service);
    keyed(&service, "aws4_request")
}

/// A path as it stands in what is signed: every part of it encoded, the strokes kept.
fn path(text: &str) -> String {
    let parts: Vec<String> = text.split('/').map(encoded).collect();
    if text.is_empty() { "/".to_string() } else { parts.join("/") }
}

/// Signs a call at a moment, given in milliseconds since 1970: adds the date, the token if
/// there is one, and the header that carries the signature. The headers the call has are
/// all signed, with the host it goes to.
pub fn sign(call: &mut Call, keys: &Keys, region: &str, service: &str, moment: i64) -> Result<(), String> {
    let address: http::Uri = call.url.parse().map_err(|_| "the address cannot be read".to_string())?;
    let host = address.authority().map(|authority| authority.as_str().to_string()).ok_or("the address has no host")?;
    let [year, month, day, hour, minute, second] = calendar(moment);
    let date = format!("{year:04}{month:02}{day:02}");
    let stamp = format!("{date}T{hour:02}{minute:02}{second:02}Z");
    call.headers.retain(|(name, _)| {
        !["x-amz-date", "x-amz-security-token", "authorization"].contains(&name.to_lowercase().as_str())
    });
    call.headers.push(("X-Amz-Date".into(), stamp.clone()));
    if let Some(token) = &keys.token {
        call.headers.push(("X-Amz-Security-Token".into(), token.clone()));
    }
    // Every header in small letters with its value trimmed and its spaces run together, in
    // the order of the names.
    let mut headers: Vec<(String, String)> = vec![("host".to_string(), host)];
    for (name, value) in &call.headers {
        headers.push((name.to_lowercase(), value.split_whitespace().collect::<Vec<_>>().join(" ")));
    }
    headers.sort();
    let names: Vec<&str> = headers.iter().map(|(name, _)| name.as_str()).collect();
    let signed = names.join(";");
    let mut query: Vec<&str> = address.query().unwrap_or("").split('&').filter(|pair| !pair.is_empty()).collect();
    query.sort_unstable();
    let canonical = format!(
        "{}\n{}\n{}\n{}\n{signed}\n{}",
        call.method,
        path(address.path()),
        query.join("&"),
        headers.iter().map(|(name, value)| format!("{name}:{value}\n")).collect::<String>(),
        hashed(call.body.as_bytes()),
    );
    let scope = format!("{date}/{region}/{service}/aws4_request");
    let to_sign = format!("AWS4-HMAC-SHA256\n{stamp}\n{scope}\n{}", hashed(canonical.as_bytes()));
    let signature = hex(&keyed(&signing_key(&keys.secret, &date, region, service), &to_sign));
    let proof =
        format!("AWS4-HMAC-SHA256 Credential={}/{scope}, SignedHeaders={signed}, Signature={signature}", keys.id);
    call.headers.push(("Authorization".into(), proof));
    Ok(())
}
