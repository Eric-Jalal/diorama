//! Checking a connection by reading only. What a workload is configured to talk to is read
//! out of its configuration; what the cluster shows of the service that name means says
//! whether the name leads anywhere and whether anything there is ready; what the workload
//! printed says whether the connection was refused. Nothing is sent to anything.

use diorama_model::{Check, Relation, Rung};

/// A place a piece of configuration points at.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    /// The key it is the value of.
    pub key: String,
    pub host: String,
    pub port: Option<u16>,
}

/// What the cluster shows of a service: the ports it has, and how many of the endpoints
/// behind it are ready.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Service {
    pub ports: Vec<u16>,
    pub ready: usize,
    pub total: usize,
}

/// The port a scheme means where none is written.
fn usual(scheme: &str) -> Option<u16> {
    Some(match scheme {
        "http" | "ws" => 80,
        "https" | "wss" => 443,
        "postgres" | "postgresql" => 5432,
        "mysql" => 3306,
        "redis" => 6379,
        "amqp" => 5672,
        "mongodb" => 27017,
        _ => return None,
    })
}

fn name(text: &str) -> bool {
    let plain = |letter: char| letter.is_ascii_alphanumeric() || letter == '.' || letter == '-';
    !text.is_empty() && text.chars().all(plain) && text.chars().any(|letter| letter.is_ascii_alphabetic())
}

/// A host and a port out of `host` or `host:port`.
fn host(text: &str) -> Option<(String, Option<u16>)> {
    match text.rsplit_once(':') {
        Some((host, port)) if name(host) => Some((host.to_string(), Some(port.parse().ok()?))),
        Some(_) => None,
        None if name(text) => Some((text.to_string(), None)),
        None => None,
    }
}

/// The places configuration points at: every value that is an address (`scheme://host:port/…`,
/// with or without a user), or a `host:port`, or a list of those; and a bare host name where
/// the key says it is one.
pub fn declared(config: &[(&str, &str)]) -> Vec<Target> {
    const HOSTS: [&str; 8] = ["HOST", "HOSTNAME", "ADDR", "ADDRESS", "SERVER", "SERVICE", "ENDPOINT", "BROKERS"];
    let mut found = Vec::new();
    for &(key, value) in config {
        let says_host = HOSTS.iter().any(|end| key.to_uppercase().ends_with(end));
        for part in value.split(',').map(str::trim).filter(|part| !part.is_empty() && !part.contains(' ')) {
            let target = match part.split_once("://") {
                Some((scheme, rest)) => {
                    let place = rest.split(['/', '?']).next().unwrap_or(rest);
                    let place = place.rsplit_once('@').map_or(place, |(_, place)| place);
                    host(place).map(|(host, port)| (host, port.or(usual(scheme))))
                }
                None => host(part).filter(|(_, port)| port.is_some() || says_host),
            };
            if let Some((host, port)) = target {
                found.push(Target { key: key.to_string(), host, port });
            }
        }
    }
    found
}

/// The service a host name means, seen from a namespace: its namespace and its name. A name
/// that is not one of the cluster's (an address, a name out in the world) means none.
pub fn service(host: &str, namespace: &str, is_namespace: impl Fn(&str) -> bool) -> Option<(String, String)> {
    let labels: Vec<&str> = host.split('.').collect();
    if labels.iter().all(|label| label.chars().all(|letter| letter.is_ascii_digit())) {
        return None;
    }
    match labels.as_slice() {
        [name] => Some((namespace.to_string(), name.to_string())),
        [name, space] if is_namespace(space) => Some((space.to_string(), name.to_string())),
        [name, space, "svc"] | [name, space, "svc", "cluster", "local"] => Some((space.to_string(), name.to_string())),
        _ => None,
    }
}

/// What reading shows of one declared connection: that it is declared, whether the name leads
/// to a service that has the port, and whether an endpoint behind it is ready. A rung is not
/// climbed where the one below failed.
pub fn checked(
    link: &Relation,
    target: &Target,
    written_in: &str,
    named: (&str, &str),
    found: Option<&Service>,
) -> Vec<Check> {
    let (space, name) = named;
    let place = target.port.map_or(target.host.clone(), |port| format!("{}:{port}", target.host));
    let mut checks =
        vec![Check::new(link, Rung::Declared, true).by(format!("{written_in}, key {}", target.key)).says(place)];
    let Some(service) = found else {
        let says = format!("no service {name} in namespace {space}");
        checks.push(Check::new(link, Rung::Resolves, false).by(format!("services of {space}")).says(says));
        return checks;
    };
    let by = format!("service {space}/{name}");
    if let Some(port) = target.port.filter(|port| !service.ports.is_empty() && !service.ports.contains(port)) {
        let has: Vec<String> = service.ports.iter().map(u16::to_string).collect();
        let says = format!("the service has port {}, configuration says {port}", has.join(", "));
        checks.push(Check::new(link, Rung::Resolves, false).by(by).says(says));
        return checks;
    }
    checks
        .push(Check::new(link, Rung::Resolves, true).by(by.clone()).says("the name leads to a service with that port"));
    let says = match service.ready {
        0 => format!("no endpoint is ready (0 of {})", service.total),
        ready => format!("{ready} of {} endpoints ready", service.total),
    };
    checks
        .push(Check::new(link, Rung::Served, service.ready > 0).by(format!("endpoints of {space}/{name}")).says(says));
    checks
}

/// The connections a log says failed: for each line that says so, the host it names, the
/// port if it names one, and the line.
pub fn refused(log: &str) -> Vec<(String, Option<u16>, String)> {
    const SAYS: [&str; 9] = [
        "connection refused",
        "econnrefused",
        "no such host",
        "enotfound",
        "name or service not known",
        "i/o timeout",
        "connection timed out",
        "connect timed out",
        "no route to host",
    ];
    let mut found: Vec<(String, Option<u16>, String)> = Vec::new();
    for line in log.lines() {
        let low = line.to_lowercase();
        if !SAYS.iter().any(|says| low.contains(says)) {
            continue;
        }
        let edges: &[char] = &[',', ';', '(', ')', '[', ']', '"', '\'', '.', ':'];
        let words: Vec<&str> = line.split_whitespace().map(|word| word.trim_matches(edges)).collect();
        // A word that ends in a port is a place, whether a name or an address stands before it.
        let placed = words.iter().find_map(|word| {
            let (before, port) = word.rsplit_once(':')?;
            let plain = |letter: char| letter.is_ascii_alphanumeric() || letter == '.' || letter == '-';
            (!before.is_empty() && before.chars().all(plain)).then_some((before.to_string(), Some(port.parse().ok()?)))
        });
        // Without a port, only a name with a dot in it and no capitals: what was thrown has
        // dots and capitals too, and is not a place.
        let lower =
            |word: &&&str| name(word) && word.contains('.') && !word.chars().any(|letter| letter.is_ascii_uppercase());
        let named = placed.or_else(|| words.iter().find(lower).map(|word| (word.to_string(), None)));
        if let Some((host, port)) =
            named.filter(|(host, port)| !found.iter().any(|known| &known.0 == host && &known.1 == port))
        {
            found.push((host, port, line.trim().to_string()));
        }
    }
    found
}
