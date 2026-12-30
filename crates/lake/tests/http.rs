mod common;

use common::loki::FakeLoki;
use common::served::{serve, serve_wire};
use common::*;
use diorama_lake::{Answer, Call, Http, Lake, Loki, MILLI, Nanos, Narrow, SECOND, Template, Window, Wire};
use diorama_model::faults;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[test]
fn calls_go_out_together_and_each_answer_comes_back_in_the_place_of_its_call() {
    // A server that says what it heard, slowly: five calls at once take as long as two.
    let address = serve(Arc::new(|call: &Call| {
        std::thread::sleep(Duration::from_millis(150));
        let named = call.headers.iter().find(|(name, _)| name.eq_ignore_ascii_case("x-scope-orgid"));
        let tenant = named.map_or("", |(_, value)| value.as_str());
        Answer { status: 200, body: format!("{} {} [{}] {}", call.method, call.url, tenant, call.body) }
    }));
    let mut wire = Http::new(3).unwrap();
    let tenant = [("X-Scope-OrgID".to_string(), "team-a".to_string())];
    let calls: Vec<Call> = (0..5)
        .map(|number| match number % 2 {
            0 => Call::get(format!("{address}/get/{number}?query=%7Ba%3D%22b%22%7D")).with(&tenant),
            _ => Call::post(format!("{address}/post/{number}"), format!("{{\"n\":{number}}}")),
        })
        .collect();
    let began = Instant::now();
    let answers = wire.send(calls);
    let took = began.elapsed();
    let said: Vec<String> = answers.into_iter().map(|answer| answer.unwrap().body).collect();
    assert_eq!(said[0], "GET http://served/get/0?query=%7Ba%3D%22b%22%7D [team-a] ");
    assert_eq!(said[1], "POST http://served/post/1 [] {\"n\":1}");
    assert_eq!(said[4], "GET http://served/get/4?query=%7Ba%3D%22b%22%7D [team-a] ");
    assert!(took < Duration::from_millis(600), "three at a time: {took:?}");
    assert!(took >= Duration::from_millis(290), "and no more than three: {took:?}");
    assert_eq!(wire.received(), said.iter().map(|body| body.len() as u64).sum::<u64>());
}

#[test]
fn what_a_store_answers_is_given_as_it_is_and_what_goes_wrong_on_the_way_is_said() {
    let asked = Arc::new(Mutex::new(0));
    let count = asked.clone();
    let address = serve(Arc::new(move |call: &Call| {
        *count.lock().unwrap() += 1;
        match call.url.as_str() {
            "http://served/slow" => {
                std::thread::sleep(Duration::from_millis(1500));
                Answer { status: 200, body: "late".into() }
            }
            "http://served/moved" => Answer { status: 302, body: String::new() },
            _ => Answer { status: 503, body: "the store is starting".into() },
        }
    }));
    let mut wire = Http::new(2).unwrap().patient(Duration::from_millis(400));
    // A refusal is an answer: its number and what was said are for the reader of the store.
    let refused = wire.send(vec![Call::get(format!("{address}/starting"))]).pop().unwrap().unwrap();
    assert_eq!((refused.status, refused.body.as_str()), (503, "the store is starting"));
    // An answer that sends on elsewhere is an answer too, and nothing is asked elsewhere.
    let moved = wire.send(vec![Call::get(format!("{address}/moved"))]).pop().unwrap().unwrap();
    assert_eq!((moved.status, *asked.lock().unwrap()), (302, 2));
    // What takes too long is not waited for, and the wire is still good after it.
    let began = Instant::now();
    let late = wire.send(vec![Call::get(format!("{address}/slow"))]).pop().unwrap();
    assert_eq!(late.unwrap_err(), "no answer in 0.4 s");
    assert!(began.elapsed() < Duration::from_millis(1200));
    assert_eq!(wire.send(vec![Call::get(format!("{address}/again"))]).pop().unwrap().unwrap().status, 503);
    // Where nothing listens, why is said.
    let nobody = wire.send(vec![Call::get("http://127.0.0.1:9/ready".into())]).pop().unwrap().unwrap_err();
    assert!(nobody.to_lowercase().contains("refused") || nobody.to_lowercase().contains("connect"), "{nobody}");
    // A secret is not sent in the clear to another machine: nothing is sent at all.
    let proof = [("Authorization".to_string(), "Bearer abc".to_string())];
    let clear = wire.send(vec![Call::get("http://loki.example.com/ready".into()).with(&proof)]).pop().unwrap();
    assert!(clear.unwrap_err().contains("in the clear"));
}

#[test]
fn over_a_real_wire_a_lake_asked_through_loki_gives_what_reading_all_of_it_gives() {
    let mut dice = Dice(53);
    let mut loki = FakeLoki::default();
    let pods = [("shop", "cart-1"), ("pay", "gateway-1")];
    let mut whole = Vec::new();
    let mut end = START;
    for (namespace, pod) in pods {
        let lines = log(&mut dice, 3000, &[JAVA, OTHER, PYTHON, RAISED, GO, NODE], 200);
        let mut at = START;
        for line in &lines {
            at += (1 + dice.roll(4)) as Nanos * MILLI;
            loki.print(&[("namespace", namespace), ("pod", pod), ("container", "app")], &[], at, line);
        }
        end = end.max(at);
        whole.push(told(faults(&lines.join("\n"))));
    }
    let held = loki.held();
    let loki = Arc::new(Mutex::new(loki));
    let address = serve_wire(loki.clone());
    let key = Template::read("k8s/demo/pod/{namespace}/{pod}").unwrap();
    let reader = Loki::new(Http::new(4).unwrap(), &address, r#"{namespace=~".+"}"#, key, Vec::new());
    let mut narrow = Narrow::new(reader, Window::Between(START, end + SECOND)).lagging(0);
    settle(&mut narrow, end + 2 * SECOND);
    for ((namespace, pod), all) in pods.iter().zip(&whole) {
        assert_eq!(&told(narrow.faults(&format!("k8s/demo/pod/{namespace}/{pod}"))), all, "{pod}");
    }
    let spent = narrow.lake().spent();
    let loki = loki.lock().unwrap();
    assert_eq!(spent.received, loki.received, "every byte the store sent came over the wire");
    assert_eq!(spent.asked as usize, loki.calls.len());
    assert!(loki.handed * 5 < held as u64 && spent.looked > 0, "{} of {held} lines came over", loki.handed);
}
