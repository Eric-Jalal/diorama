use diorama_lake::{Call, Keys, Template, refused, sign, signing_key};
use diorama_model::moment;

const SECRET: &str = "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY";

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn header<'a>(call: &'a Call, name: &str) -> &'a str {
    call.headers.iter().find(|(held, _)| held == name).map(|(_, value)| value.as_str()).unwrap_or("")
}

#[test]
fn the_key_of_a_day_is_derived_as_the_published_example_derives_it() {
    // The example in Amazon's description of deriving a signing key: the secret, a day, a
    // Region and a service, and the key they make.
    let key = signing_key(SECRET, "20120215", "us-east-1", "iam");
    assert_eq!(hex(&key), "f4780e2d9f65fa895f9c67b32ce1baf0b0d8a43505a000a1a9e090d414db404d");
}

#[test]
fn a_call_is_signed_as_the_published_test_is() {
    // "get-vanilla" of the Signature Version 4 test suite: a GET of / with a host and a date.
    let keys = Keys { id: "AKIDEXAMPLE".into(), secret: SECRET.into(), token: None };
    let mut call = Call::get("https://example.amazonaws.com/".into());
    sign(&mut call, &keys, "us-east-1", "service", moment("2015-08-30T12:36:00Z").unwrap()).unwrap();
    assert_eq!(header(&call, "X-Amz-Date"), "20150830T123600Z");
    assert_eq!(
        header(&call, "Authorization"),
        "AWS4-HMAC-SHA256 Credential=AKIDEXAMPLE/20150830/us-east-1/service/aws4_request, \
         SignedHeaders=host;x-amz-date, \
         Signature=5fa00fa31553b73ebf1942676e86291e8372ff2a2260956d9b8aae1d763fbf31"
    );
}

#[test]
fn a_call_with_a_body_and_lent_keys_signs_all_its_headers() {
    // As CloudWatch Logs is asked: a POST with a JSON body, its target and its type, and the
    // token of keys that were lent. The signature was worked out by another program that
    // follows the same description step by step.
    let keys = Keys { id: "AKIDEXAMPLE".into(), secret: SECRET.into(), token: Some("TOKEN/with+signs=".into()) };
    let body = r#"{"logGroupName":"/aws/containerinsights/demo/application","limit":2}"#;
    let mut call = Call::post("https://logs.eu-north-1.amazonaws.com/".into(), body.into()).with(&[
        ("Content-Type".to_string(), "application/x-amz-json-1.1".to_string()),
        ("X-Amz-Target".to_string(), "Logs_20140328.FilterLogEvents".to_string()),
    ]);
    sign(&mut call, &keys, "eu-north-1", "logs", moment("2026-12-29T12:00:02Z").unwrap()).unwrap();
    assert_eq!(header(&call, "X-Amz-Security-Token"), "TOKEN/with+signs=");
    assert_eq!(
        header(&call, "Authorization"),
        "AWS4-HMAC-SHA256 Credential=AKIDEXAMPLE/20261229/eu-north-1/logs/aws4_request, \
         SignedHeaders=content-type;host;x-amz-date;x-amz-security-token;x-amz-target, \
         Signature=8ed61980c2af7c02c9f4a2df4f7b0851e807afac1a60beeeef9b304307ef35fc"
    );
    // Signed again later, the old date and proof are replaced, not added to.
    sign(&mut call, &keys, "eu-north-1", "logs", moment("2026-12-29T12:00:03Z").unwrap()).unwrap();
    assert_eq!(call.headers.iter().filter(|(name, _)| name == "Authorization" || name == "X-Amz-Date").count(), 2);
    assert_eq!(header(&call, "X-Amz-Date"), "20261229T120003Z");
    // A port that is not the usual one is part of the host that is signed.
    let mut local = Call::post("http://127.0.0.1:4566/".into(), "{}".into());
    sign(&mut local, &keys, "eu-north-1", "logs", 0).unwrap();
    assert!(header(&local, "Authorization").contains("SignedHeaders=host;x-amz-date;x-amz-security-token"));
}

#[test]
fn keys_are_read_from_the_variables_or_from_a_profile_and_are_not_printed() {
    let variables = |name: &str| match name {
        "AWS_ACCESS_KEY_ID" => Some("AKIDEXAMPLE".to_string()),
        "AWS_SECRET_ACCESS_KEY" => Some(SECRET.to_string()),
        "AWS_SESSION_TOKEN" => Some(String::new()),
        _ => None,
    };
    let keys = Keys::of_variables(&variables).unwrap();
    assert_eq!((keys.id.as_str(), keys.secret.as_str(), keys.token), ("AKIDEXAMPLE", SECRET, None));
    assert!(Keys::of_variables(&|_| None).unwrap_err().contains("AWS_ACCESS_KEY_ID"));
    let file = "[default]\naws_access_key_id = AKIDDEFAULT\naws_secret_access_key = one\n\n\
                [reader]\naws_access_key_id=AKIDREADER\naws_secret_access_key=two\naws_session_token = lent\n\
                [sso]\nsso_start_url = https://example.awsapps.com/start\n";
    let keys = Keys::of_profile(file, "reader").unwrap();
    assert_eq!((keys.id.as_str(), keys.secret.as_str(), keys.token.as_deref()), ("AKIDREADER", "two", Some("lent")));
    assert_eq!(Keys::of_profile(file, "default").unwrap().id, "AKIDDEFAULT");
    assert!(Keys::of_profile(file, "sso").unwrap_err().contains("has no keys"));
    assert!(Keys::of_profile(file, "nobody").is_err());
    // A profile begins where a line begins with a bracket, whatever follows the name: the
    // keys under a name with a note after it are not the keys of the profile before.
    let noted = "[default]\naws_access_key_id = AKIDDEFAULT\naws_secret_access_key = one\n\
                 [production] ; not for reading logs\naws_access_key_id = AKIDPRODUCTION\naws_secret_access_key = three\n";
    assert_eq!(Keys::of_profile(noted, "default").unwrap().id, "AKIDDEFAULT");
    assert_eq!(Keys::of_profile(noted, "production").unwrap().id, "AKIDPRODUCTION");
    let shown = format!("{keys:?}");
    assert!(!shown.contains("two") && !shown.contains("lent") && !shown.contains("AKIDREADER"), "{shown}");
}

#[test]
fn a_secret_is_not_sent_in_the_clear_to_another_machine() {
    let proof = [("Authorization".to_string(), "Bearer abc".to_string())];
    let tenant = [("X-Scope-OrgID".to_string(), "team-a".to_string())];
    assert_eq!(refused(&Call::get("https://loki.example.com/ready".into()).with(&proof)), None);
    assert_eq!(refused(&Call::get("http://localhost:3100/ready".into()).with(&proof)), None, "this machine itself");
    assert_eq!(refused(&Call::get("http://127.0.0.1:3100/ready".into()).with(&proof)), None);
    assert_eq!(refused(&Call::get("http://[::1]:3100/ready".into()).with(&proof)), None);
    assert_eq!(refused(&Call::get("http://loki.monitoring.svc:3100/ready".into()).with(&tenant)), None, "no secret");
    let why = refused(&Call::get("http://loki.example.com/ready".into()).with(&proof)).unwrap();
    assert!(why.contains("in the clear") && why.contains("loki.example.com"), "{why}");
    let signed = [("authorization".to_string(), "AWS4-HMAC-SHA256 …".to_string())];
    assert!(refused(&Call::post("http://logs.example.com/".into(), "{}".into()).with(&signed)).is_some());
    assert!(refused(&Call::get("ftp://loki.example.com/".into())).is_some());
    let named = refused(&Call::get("https://reader:secret@loki.example.com/ready".into())).unwrap();
    assert!(named.contains("said apart") && !named.contains("secret"), "{named}");
    // A machine that only calls itself this one is another machine.
    assert!(refused(&Call::get("http://localhost.example.com/ready".into()).with(&proof)).is_some());
    assert!(refused(&Call::get("http://127.0.0.1.example.com/ready".into()).with(&proof)).is_some());
    // And a longer name that ends as this machine's own is looked up like any other.
    assert!(refused(&Call::get("http://loki.localhost:3100/ready".into()).with(&proof)).is_some());
    assert!(refused(&Call::get("loki.example.com".into())).is_some());
}

#[test]
fn a_key_is_made_of_what_a_line_is_labelled_with() {
    let key = Template::read("k8s/prod/pod/{namespace}/{pod}").unwrap();
    assert_eq!(key.names(), ["namespace", "pod"]);
    let labels = |name: &str| match name {
        "namespace" => Some("shop".to_string()),
        "pod" => Some("api-1".to_string()),
        _ => None,
    };
    assert_eq!(key.fill(&labels).as_deref(), Some("k8s/prod/pod/shop/api-1"));
    assert_eq!(
        key.fill(&|name| (name == "pod").then(|| "api-1".to_string())),
        None,
        "a name with no value makes no key"
    );
    assert_eq!(key.fill(&|_| Some(String::new())), None, "nor does an empty one");
    let fixed = Template::read("k8s/demo/pod/shop/api-1").unwrap();
    assert!(fixed.names().is_empty());
    assert_eq!(
        fixed.fill(&|_| None).as_deref(),
        Some("k8s/demo/pod/shop/api-1"),
        "a key with no names is every line's"
    );
    assert_eq!(Template::read("{ pod }/{pod}").unwrap().names(), ["pod"]);
    for wrong in ["", "pod/{", "pod/}", "pod/{}", "pod/{a{b}}"] {
        assert!(Template::read(wrong).is_err(), "{wrong}");
    }
}
