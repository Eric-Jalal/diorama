use diorama_kube::verify::{Service, Target, checked, declared, refused, service};
use diorama_model::{Relation, Rung, Standing};

#[test]
fn configuration_is_read_for_the_places_it_points_at() {
    let config = [
        ("DATABASE_URL", "postgres://shop:secret@postgres.data.svc.cluster.local:5432/shop?sslmode=disable"),
        ("CACHE_URL", "redis://redis.data"),
        ("KAFKA_BROKERS", "kafka-0.kafka.data:9092, kafka-1.kafka.data:9092"),
        ("SEARCH_HOST", "search"),
        ("PAYMENTS", "https://pay.example.com/v1"),
        ("LOG_LEVEL", "info"),
        ("GREETING", "hello there: world"),
        ("WORKERS", "8"),
    ];
    let targets = declared(&config);
    let found: Vec<(&str, &str, Option<u16>)> =
        targets.iter().map(|target| (target.key.as_str(), target.host.as_str(), target.port)).collect();
    assert_eq!(
        found,
        [
            ("DATABASE_URL", "postgres.data.svc.cluster.local", Some(5432)),
            ("CACHE_URL", "redis.data", Some(6379)),
            ("KAFKA_BROKERS", "kafka-0.kafka.data", Some(9092)),
            ("KAFKA_BROKERS", "kafka-1.kafka.data", Some(9092)),
            ("SEARCH_HOST", "search", None),
            ("PAYMENTS", "pay.example.com", Some(443)),
        ],
        "a user and a path are left off, a scheme gives its usual port, a word is a host only where the key says so"
    );
}

#[test]
fn a_name_means_a_service_of_the_cluster_or_none() {
    let spaces = |space: &str| ["shop", "data", "pay"].contains(&space);
    let named = |host: &str| service(host, "shop", spaces);
    assert_eq!(named("search"), Some(("shop".into(), "search".into())), "a bare name is in one's own namespace");
    assert_eq!(named("redis.data"), Some(("data".into(), "redis".into())));
    assert_eq!(named("redis.data.svc"), Some(("data".into(), "redis".into())));
    assert_eq!(named("postgres.data.svc.cluster.local"), Some(("data".into(), "postgres".into())));
    assert_eq!(named("example.com"), None, "two words are a service only where the second is a namespace");
    assert_eq!(named("pay.example.com"), None);
    assert_eq!(named("10.96.4.38"), None, "an address is not a name");
}

#[test]
fn a_declared_connection_is_checked_rung_by_rung_and_stops_where_one_fails() {
    let link = Relation::new("svc/api", "svc/postgres", "calls");
    let target = Target { key: "DATABASE_URL".into(), host: "postgres.data".into(), port: Some(5432) };
    let rungs = |found: Option<&Service>| {
        let checks = checked(&link, &target, "ConfigMap shop/api", ("data", "postgres"), found);
        (checks.iter().map(|check| (check.rung, check.ok)).collect::<Vec<_>>(), Standing::of(&checks), checks)
    };
    let (all, stands, checks) = rungs(Some(&Service { ports: vec![5432], ready: 2, total: 3 }));
    assert_eq!(all, [(Rung::Declared, true), (Rung::Resolves, true), (Rung::Served, true)]);
    assert_eq!(stands, Standing::Holds(Rung::Served));
    assert_eq!(checks[0].by, "ConfigMap shop/api, key DATABASE_URL");
    assert_eq!(checks[2].says, "2 of 3 endpoints ready");

    let (all, stands, checks) = rungs(Some(&Service { ports: vec![5432], ready: 0, total: 1 }));
    assert_eq!((all.last(), stands), (Some(&(Rung::Served, false)), Standing::Broken(Rung::Served)));
    assert_eq!(checks[2].says, "no endpoint is ready (0 of 1)");

    let (all, stands, checks) = rungs(Some(&Service { ports: vec![5433], ready: 1, total: 1 }));
    assert_eq!(all, [(Rung::Declared, true), (Rung::Resolves, false)], "a wrong port stops the climb");
    assert_eq!(stands, Standing::Broken(Rung::Resolves));
    assert_eq!(checks[1].says, "the service has port 5433, configuration says 5432");

    let (all, _, checks) = rungs(None);
    assert_eq!(all, [(Rung::Declared, true), (Rung::Resolves, false)]);
    assert_eq!(checks[1].says, "no service postgres in namespace data");
}

#[test]
fn a_log_says_which_connections_were_refused() {
    let log = "12:00:01 GET /healthz 200 1ms\n\
Caused by: java.net.ConnectException: Connection refused: postgres.data.svc.cluster.local:5432\n\
dial tcp 10.96.4.38:6379: connect: connection refused\n\
redis.exceptions.ConnectionError: Error 111 connecting to redis.data:6379. Connection refused.\n\
Error: getaddrinfo ENOTFOUND ledger.pay\n\
dial tcp 10.96.4.38:6379: connect: connection refused\n\
the request was refused by policy\n";
    let found = refused(log);
    let places: Vec<(&str, Option<u16>)> = found.iter().map(|(host, port, _)| (host.as_str(), *port)).collect();
    assert_eq!(
        places,
        [
            ("postgres.data.svc.cluster.local", Some(5432)),
            ("10.96.4.38", Some(6379)),
            ("redis.data", Some(6379)),
            ("ledger.pay", None)
        ],
        "each place once, with the line that says so"
    );
    assert!(found[0].2.starts_with("Caused by: java.net.ConnectException"));
    assert!(refused("all is well\nconnection established to db:5432\n").is_empty());
}
