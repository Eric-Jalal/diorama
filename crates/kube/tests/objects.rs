use diorama_kube::objects::{self, amount, bytes, cores};
use diorama_kube::{
    By, CONTAINER, DEPLOYMENT, INIT, Keys, MACHINES, NAMESPACE, Named, POD, RUNS, SIDECAR, STATEFULSET, Seen, State,
    Thing, WORKLOAD,
};
use diorama_model::{Delta, Entity, Relation, Status, World};
use k8s_openapi::api::core::v1::{Node, Pod, Service};
use k8s_openapi::api::networking::v1::Ingress;
use k8s_openapi::apimachinery::pkg::api::resource::Quantity;
use serde_json::{Value, json};

fn keys() -> Keys {
    Keys::new("lab")
}

fn made<T: serde::de::DeserializeOwned>(value: Value) -> T {
    serde_json::from_value(value).unwrap()
}

fn running(name: &str, ready: bool) -> Value {
    json!({"name": name, "ready": ready, "restartCount": 2, "image": "x", "imageID": "", "state": {"running": {}}})
}

fn waiting(name: &str, reason: &str) -> Value {
    json!({"name": name, "ready": false, "restartCount": 7, "image": "x", "imageID": "", "state": {"waiting": {"reason": reason}}})
}

fn ended(name: &str, code: i32) -> Value {
    json!({"name": name, "ready": false, "restartCount": 0, "image": "x", "imageID": "",
           "state": {"terminated": {"exitCode": code, "reason": if code == 0 { "Completed" } else { "Error" }}}})
}

fn pod(name: &str, labels: Value, node: Option<&str>, phase: &str, states: Vec<Value>) -> Pod {
    let containers: Vec<Value> = states
        .iter()
        .map(|state| json!({"name": state["name"], "image": "registry.example.com/app:1", "resources": {"limits": {"cpu": "500m"}},
                            "ports": [{"containerPort": 8080}]}))
        .collect();
    made(json!({
        "metadata": {"name": name, "namespace": "shop", "labels": labels},
        "spec": {"nodeName": node, "containers": containers},
        "status": {"phase": phase, "containerStatuses": states, "podIP": "10.1.2.3", "qosClass": "Burstable"}
    }))
}

fn word(entity: &Entity) -> &str {
    entity.attrs.get("phase").or(entity.attrs.get("state")).map(String::as_str).unwrap_or("")
}

#[test]
fn quantities_are_read_as_kubernetes_writes_them() {
    let q = |text: &str| Quantity(text.to_string());
    assert_eq!(cores(&q("250m")), 0.25);
    assert_eq!(cores(&q("2")), 2.0);
    assert!((cores(&q("1500000n")) - 0.0015).abs() < 1e-12);
    assert!((cores(&q("80u")) - 0.00008).abs() < 1e-12);
    assert_eq!(cores(&q("nonsense")), 0.0);
    assert_eq!(bytes(&q("128Mi")), 128.0 * 1024.0 * 1024.0);
    assert_eq!(bytes(&q("1Gi")), 1024f64.powi(3));
    assert_eq!(bytes(&q("2k")), 2000.0);
    assert_eq!(bytes(&q("512")), 512.0);
    assert_eq!(amount(bytes(&q("1536Mi"))), "1.5Gi");
    assert_eq!(amount(bytes(&q("300Mi"))), "300Mi");
    assert_eq!(amount(2048.0), "2Ki");
}

#[test]
fn a_node_tells_its_health_and_its_place() {
    let node = |conditions: Value, cordoned: bool| -> Node {
        made(json!({
            "metadata": {"name": "n1", "labels": {
                "node-role.kubernetes.io/control-plane": "", "topology.kubernetes.io/zone": "europe-north1-a",
                "node.kubernetes.io/instance-type": "e2-standard-4", "cloud.google.com/gke-nodepool": "main"}},
            "spec": {"unschedulable": cordoned},
            "status": {"conditions": conditions, "allocatable": {"cpu": "3920m", "memory": "13Gi", "pods": "110"},
                       "addresses": [{"type": "InternalIP", "address": "10.0.0.4"}],
                       "nodeInfo": {"kubeletVersion": "v1.34.2", "osImage": "Ubuntu 24.04", "architecture": "arm64",
                                    "containerRuntimeVersion": "containerd://2.1", "bootID": "", "kernelVersion": "",
                                    "kubeProxyVersion": "", "machineID": "", "operatingSystem": "linux", "systemUUID": ""}}
        }))
    };
    let ready = json!([{"type": "Ready", "status": "True"}, {"type": "MemoryPressure", "status": "False"}]);
    let healthy = objects::node(&keys(), &node(ready.clone(), false));
    assert_eq!((healthy.key.as_str(), healthy.status), ("k8s/lab/node/n1", Status::Ok));
    assert_eq!(healthy.parent.as_deref(), Some("k8s/lab"));
    let attr = |entity: &Entity, name: &str| entity.attrs.get(name).cloned().unwrap_or_default();
    assert_eq!(attr(&healthy, "condition"), "Ready");
    assert_eq!(attr(&healthy, "roles"), "control-plane");
    assert_eq!(attr(&healthy, "zone"), "europe-north1-a");
    assert_eq!(attr(&healthy, "pool"), "main");
    assert_eq!(attr(&healthy, "memory"), "13.0Gi");
    assert_eq!(attr(&healthy, "os"), "Ubuntu 24.04 (arm64)");
    assert_eq!(attr(&healthy, "ip"), "10.0.0.4");
    assert_eq!(objects::allocatable(&node(ready.clone(), false)), 3.92);

    let cordoned = objects::node(&keys(), &node(ready, true));
    assert_eq!((cordoned.status, attr(&cordoned, "condition").as_str()), (Status::Warn, "Ready, SchedulingDisabled"));
    let pressed = json!([{"type": "Ready", "status": "True"}, {"type": "DiskPressure", "status": "True"}]);
    assert_eq!(objects::node(&keys(), &node(pressed, false)).status, Status::Warn);
    let lost = json!([{"type": "Ready", "status": "Unknown"}]);
    let lost = objects::node(&keys(), &node(lost, false));
    assert_eq!((lost.status, attr(&lost, "condition").as_str()), (Status::Error, "NotReady"));
    assert_eq!(objects::node(&keys(), &made(json!({"metadata": {"name": "bare"}}))).status, Status::Error);
}

#[test]
fn a_pod_reads_as_kubectl_would_say_it() {
    let cases = [
        (pod("a", json!({}), Some("n1"), "Running", vec![running("app", true)]), Status::Ok, "Running"),
        (pod("b", json!({}), Some("n1"), "Running", vec![running("app", false)]), Status::Warn, "Running, not ready"),
        (
            pod("c", json!({}), Some("n1"), "Running", vec![waiting("app", "CrashLoopBackOff")]),
            Status::Error,
            "CrashLoopBackOff",
        ),
        (
            pod("d", json!({}), Some("n1"), "Pending", vec![waiting("app", "ImagePullBackOff")]),
            Status::Error,
            "ImagePullBackOff",
        ),
        (
            pod("e", json!({}), Some("n1"), "Pending", vec![waiting("app", "ContainerCreating")]),
            Status::Progressing,
            "Pending",
        ),
        (pod("f", json!({}), None, "Pending", vec![]), Status::Progressing, "Pending"),
        (pod("g", json!({}), Some("n1"), "Succeeded", vec![ended("app", 0)]), Status::Done, "Completed"),
        (pod("h", json!({}), Some("n1"), "Failed", vec![ended("app", 1)]), Status::Error, "Failed"),
        (
            pod("i", json!({}), Some("n1"), "Running", vec![running("app", true), ended("job", 137)]),
            Status::Error,
            "Error (exit 137)",
        ),
    ];
    for (pod, status, said) in cases {
        let mapped = objects::pod(&keys(), &pod);
        let entity = &mapped.entities[0];
        assert_eq!((entity.status, word(entity)), (status, said), "{}", entity.key);
        assert_eq!(entity.kind, POD);
        assert_eq!(mapped.ready, status == Status::Ok);
    }
}

#[test]
fn a_pod_knows_where_it_lives_and_what_it_holds() {
    let mapped =
        objects::pod(&keys(), &pod("web-1", json!({"app": "web"}), Some("n1"), "Running", vec![running("app", true)]));
    let (whole, part) = (&mapped.entities[0], &mapped.entities[1]);
    assert_eq!(whole.parent.as_deref(), Some("k8s/lab/node/n1"));
    assert_eq!(
        (whole.attrs["namespace"].as_str(), whole.attrs["ip"].as_str(), whole.attrs["restarts"].as_str()),
        ("shop", "10.1.2.3", "2")
    );
    assert_eq!((part.key.as_str(), part.kind.as_str()), ("k8s/lab/pod/shop/web-1/app", CONTAINER));
    assert_eq!(part.parent.as_deref(), Some("k8s/lab/pod/shop/web-1"));
    assert_eq!(
        (part.attrs["ports"].as_str(), part.attrs["limits"].as_str(), part.attrs["state"].as_str()),
        ("8080/TCP", "cpu 500m", "Running")
    );
    assert_eq!(
        mapped.budgets,
        [("k8s/lab/pod/shop/web-1/app".to_string(), 0.5), ("k8s/lab/pod/shop/web-1".to_string(), 0.5)]
    );
    assert!(mapped.placed && mapped.labels["app"] == "web" && mapped.space == "shop");

    let homeless = objects::pod(&keys(), &pod("web-2", json!({}), None, "Pending", vec![]));
    assert_eq!(homeless.entities[0].parent.as_deref(), Some("k8s/lab/pending"));
    assert!(!homeless.placed && !homeless.ready);

    let leaving: Pod = made(json!({
        "metadata": {"name": "web-3", "namespace": "shop", "deletionTimestamp": "2026-12-16T10:00:00Z",
                     "labels": {"pod-template-hash": "7f9c4"}, "ownerReferences": [{"apiVersion": "apps/v1", "kind": "ReplicaSet", "name": "web-7f9c4", "uid": "u"}]},
        "spec": {"nodeName": "n1", "containers": [{"name": "app"}]},
        "status": {"phase": "Running", "containerStatuses": [running("app", true)]}
    }));
    let leaving = objects::pod(&keys(), &leaving);
    assert_eq!((leaving.entities[0].status, word(&leaving.entities[0])), (Status::Progressing, "Terminating"));
    assert_eq!(leaving.entities[0].attrs["owner"], "Deployment/web");
    assert!(!leaving.ready);
}

#[test]
fn sidecars_and_init_containers_are_told_apart() {
    let spec = |notes: Value, containers: Value, first: Value| -> Pod {
        made(json!({"metadata": {"name": "p", "namespace": "shop", "annotations": notes},
                    "spec": {"nodeName": "n1", "containers": containers, "initContainers": first}, "status": {"phase": "Running"}}))
    };
    let kinds = |pod: &Pod| -> Vec<(String, String)> {
        objects::pod(&keys(), pod).entities[1..].iter().map(|part| (part.name.clone(), part.kind.clone())).collect()
    };
    let pair = |name: &str, kind: &str| (name.to_string(), kind.to_string());

    let mesh = spec(json!({}), json!([{"name": "api"}, {"name": "istio-proxy"}]), json!([{"name": "migrate"}]));
    assert_eq!(kinds(&mesh), [pair("api", CONTAINER), pair("istio-proxy", SIDECAR), pair("migrate", INIT)]);

    let native = spec(
        json!({}),
        json!([{"name": "api"}]),
        json!([{"name": "log-shipper", "restartPolicy": "Always"}, {"name": "setup"}]),
    );
    assert_eq!(kinds(&native), [pair("api", CONTAINER), pair("log-shipper", SIDECAR), pair("setup", INIT)]);

    let named = spec(
        json!({"kubectl.kubernetes.io/default-container": "worker"}),
        json!([{"name": "helper"}, {"name": "worker"}]),
        json!([]),
    );
    assert_eq!(kinds(&named), [pair("helper", SIDECAR), pair("worker", CONTAINER)]);

    let peers = spec(json!({}), json!([{"name": "search"}, {"name": "indexer"}]), json!([]));
    assert_eq!(kinds(&peers), [pair("search", CONTAINER), pair("indexer", CONTAINER)]);

    let alone = spec(json!({}), json!([{"name": "envoy"}]), json!([]));
    assert_eq!(kinds(&alone), [pair("envoy", CONTAINER)]);
}

#[test]
fn a_service_and_an_ingress_say_what_they_reach() {
    let service: Service = made(json!({
        "metadata": {"name": "web", "namespace": "shop"},
        "spec": {"type": "LoadBalancer", "clusterIP": "10.96.0.9", "selector": {"app": "web", "tier": "front"},
                 "ports": [{"port": 80, "targetPort": 8080}, {"port": 443, "protocol": "TCP"}]},
        "status": {"loadBalancer": {"ingress": [{"ip": "34.88.1.2"}]}}
    }));
    let (entity, space, selector) = objects::service(&keys(), &service);
    assert_eq!((entity.key.as_str(), space.as_str()), ("k8s/lab/svc/shop/web", "shop"));
    assert_eq!(entity.attrs["ports"], "80/TCP, 443/TCP");
    assert_eq!(entity.attrs["selector"], "app=web, tier=front");
    assert_eq!(entity.attrs["external"], "34.88.1.2");
    assert_eq!(selector.len(), 2);

    let ingress: Ingress = made(json!({
        "metadata": {"name": "www", "namespace": "shop"},
        "spec": {"ingressClassName": "nginx", "tls": [{"hosts": ["shop.example.com"]}],
                 "defaultBackend": {"service": {"name": "fallback", "port": {"number": 80}}},
                 "rules": [{"host": "shop.example.com", "http": {"paths": [
                     {"path": "/", "pathType": "Prefix", "backend": {"service": {"name": "web", "port": {"number": 80}}}},
                     {"path": "/api", "pathType": "Prefix", "backend": {"service": {"name": "api", "port": {"name": "http"}}}},
                     {"path": "/v2", "pathType": "Prefix", "backend": {"service": {"name": "api", "port": {"number": 81}}}}]}}]}
    }));
    let (entity, behind) = objects::ingress(&keys(), &ingress);
    assert_eq!(entity.key, "k8s/lab/ing/shop/www");
    assert_eq!(
        (entity.attrs["hosts"].as_str(), entity.attrs["class"].as_str(), entity.attrs["tls"].as_str()),
        ("shop.example.com", "nginx", "yes")
    );
    assert_eq!(behind, ["k8s/lab/svc/shop/api", "k8s/lab/svc/shop/fallback", "k8s/lab/svc/shop/web"]);
}

#[test]
fn keys_are_read_back_even_when_the_cluster_name_has_slashes() {
    let keys = Keys::new("arn:aws:eks:eu-north-1:1234:cluster/prod");
    assert_eq!(keys.parse(&keys.cluster()), Some(Named::Cluster));
    assert_eq!(keys.parse(&keys.pending()), Some(Named::Pending));
    assert_eq!(keys.parse(&keys.node("ip-10-0-1-4")), Some(Named::Node("ip-10-0-1-4")));
    assert_eq!(keys.parse(&keys.pod("shop", "web-1")), Some(Named::Pod("shop", "web-1")));
    assert_eq!(keys.parse(&keys.container("shop", "web-1", "app")), Some(Named::Container("shop", "web-1", "app")));
    assert_eq!(keys.parse(&keys.service("shop", "web")), Some(Named::Service("shop", "web")));
    assert_eq!(keys.parse(&keys.ingress("shop", "www")), Some(Named::Ingress("shop", "www")));
    assert_eq!(keys.parse(&keys.machines()), Some(Named::Machines));
    assert_eq!(keys.parse(&keys.space("shop")), Some(Named::Space("shop")));
    assert_eq!(
        keys.parse(&keys.workload("shop", "deployment", "web")),
        Some(Named::Workload("shop", "deployment", "web"))
    );
    assert_eq!(keys.parse("k8s/other/node/n1"), None);
    assert_eq!(keys.parse(&format!("{}/volume/x", keys.cluster())), None);
}

struct Lab {
    state: State,
    world: World,
}

impl Lab {
    /// A cluster set out by node, as the tests below that say nothing else expect.
    fn new() -> Lab {
        Lab::by(By::Node)
    }

    fn by(by: By) -> Lab {
        let mut state = State::new(keys(), Entity::new(keys().cluster(), "cluster"), by);
        let mut world = World::new();
        world.apply_all(state.start());
        Lab { state, world }
    }

    /// A running pod with one container, owned by a thing of a kind, or by nothing.
    fn owned(&mut self, name: &str, labels: Value, node: Option<&str>, ready: bool, owner: Option<(&str, &str)>) {
        let mut pod = pod(name, labels, node, "Running", vec![running("app", ready)]);
        pod.metadata.owner_references = owner
            .map(|(kind, name)| vec![made(json!({"apiVersion": "apps/v1", "kind": kind, "name": name, "uid": "u"}))]);
        self.see(Seen::Put("pods", Thing::Pod(Box::new(pod))));
    }

    fn home(&self, key: &str) -> Option<&str> {
        self.world.get(key)?.parent.as_deref()
    }

    fn see(&mut self, seen: Seen) -> Vec<Delta> {
        let mut out = Vec::new();
        self.state.take(seen, &mut out);
        self.state.settle(&mut out);
        self.world.apply_all(out.clone());
        out
    }

    fn pod(&mut self, name: &str, labels: Value, node: Option<&str>, ready: bool) -> Vec<Delta> {
        self.see(Seen::Put(
            "pods",
            Thing::Pod(Box::new(pod(name, labels, node, "Running", vec![running("app", ready)]))),
        ))
    }

    fn service(&mut self, name: &str, selector: Value) -> Vec<Delta> {
        let service: Service =
            made(json!({"metadata": {"name": name, "namespace": "shop"}, "spec": {"selector": selector}}));
        self.see(Seen::Put("services", Thing::Service(Box::new(service))))
    }

    fn routes(&self) -> Vec<(String, String)> {
        let short = |key: &str| key.rsplit('/').next().unwrap().to_string();
        self.world.relations().map(|route| (short(&route.from), short(&route.to))).collect()
    }

    fn status(&self, key: &str) -> Status {
        self.world.get(key).unwrap().status
    }
}

#[test]
fn routes_follow_selectors_whichever_arrives_first() {
    let mut lab = Lab::new();
    let web = keys().service("shop", "web");
    lab.pod("web-1", json!({"app": "web"}), Some("n1"), false);
    lab.service("web", json!({"app": "web"}));
    assert_eq!(lab.routes(), [("web".to_string(), "web-1".to_string())]);
    assert_eq!(lab.status(&web), Status::Warn, "a service whose pods are not ready is unwell");

    lab.pod("web-2", json!({"app": "web", "extra": "x"}), Some("n1"), true);
    lab.pod("api-1", json!({"app": "api"}), Some("n1"), true);
    assert_eq!(lab.routes().len(), 2);
    assert_eq!(lab.status(&web), Status::Ok);

    lab.service("everything", json!({}));
    assert_eq!(lab.routes().len(), 2, "no selector selects nothing");
    assert_eq!(lab.status(&keys().service("shop", "everything")), Status::Unknown);

    lab.pod("web-2", json!({"app": "other"}), Some("n1"), true);
    assert_eq!(lab.routes(), [("web".to_string(), "web-1".to_string())]);
    assert_eq!(lab.status(&web), Status::Warn);

    lab.see(Seen::Gone("pods", keys().pod("shop", "web-1")));
    assert!(lab.routes().is_empty());
    assert!(lab.world.get(&keys().container("shop", "web-1", "app")).is_none());

    lab.pod("web-9", json!({"app": "web"}), Some("n1"), true);
    lab.see(Seen::Gone("services", web.clone()));
    assert!(lab.routes().is_empty() && lab.world.get(&web).is_none());
}

#[test]
fn the_same_news_twice_sends_nothing() {
    let mut lab = Lab::new();
    assert!(!lab.pod("web-1", json!({"app": "web"}), Some("n1"), true).is_empty());
    assert!(lab.pod("web-1", json!({"app": "web"}), Some("n1"), true).is_empty());
    assert!(!lab.service("web", json!({"app": "web"})).is_empty());
    assert!(lab.service("web", json!({"app": "web"})).is_empty());
}

#[test]
fn the_unscheduled_pool_is_there_exactly_while_a_pod_waits() {
    let mut lab = Lab::new();
    let pool = keys().pending();
    lab.pod("web-1", json!({}), None, false);
    lab.pod("web-2", json!({}), None, false);
    assert_eq!(lab.world.children(&pool).count(), 2);
    lab.pod("web-1", json!({}), Some("n1"), true);
    assert_eq!(lab.world.children(&pool).count(), 1);
    assert_eq!(lab.world.get(&keys().pod("shop", "web-1")).unwrap().parent.as_deref(), Some("k8s/lab/node/n1"));
    lab.see(Seen::Gone("pods", keys().pod("shop", "web-2")));
    assert!(lab.world.get(&pool).is_none());
}

#[test]
fn a_container_that_left_the_pod_leaves_the_world() {
    let mut lab = Lab::new();
    let two = pod("web-1", json!({}), Some("n1"), "Running", vec![running("app", true), running("debugger", true)]);
    lab.see(Seen::Put("pods", Thing::Pod(Box::new(two))));
    assert_eq!(lab.world.children(&keys().pod("shop", "web-1")).count(), 2);
    lab.pod("web-1", json!({}), Some("n1"), true);
    assert_eq!(lab.world.children(&keys().pod("shop", "web-1")).count(), 1);
}

#[test]
fn a_relist_drops_what_the_cluster_no_longer_has() {
    let mut lab = Lab::new();
    lab.service("web", json!({"app": "web"}));
    lab.pod("web-1", json!({"app": "web"}), Some("n1"), true);
    lab.pod("web-2", json!({"app": "web"}), Some("n1"), true);
    assert_eq!(lab.routes().len(), 2);

    lab.see(Seen::Reset("pods"));
    lab.pod("web-2", json!({"app": "web"}), Some("n1"), true);
    lab.pod("web-3", json!({"app": "web"}), Some("n1"), true);
    assert!(lab.world.get(&keys().pod("shop", "web-1")).is_some(), "nothing goes before the list is whole");
    lab.see(Seen::Done("pods"));
    assert!(lab.world.get(&keys().pod("shop", "web-1")).is_none());
    assert_eq!(lab.routes(), [("web".to_string(), "web-2".to_string()), ("web".to_string(), "web-3".to_string())]);
    assert!(lab.world.get(&keys().service("shop", "web")).is_some(), "a relist of pods leaves services alone");
}

#[test]
fn an_ingress_links_to_its_services_and_unlinks_what_it_dropped() {
    let mut lab = Lab::new();
    let ingress = |services: &[&str]| -> Seen {
        let paths: Vec<Value> = services
            .iter()
            .map(|name| json!({"path": format!("/{name}"), "pathType": "Prefix", "backend": {"service": {"name": name, "port": {"number": 80}}}}))
            .collect();
        let ingress: Ingress = made(
            json!({"metadata": {"name": "www", "namespace": "shop"}, "spec": {"rules": [{"http": {"paths": paths}}]}}),
        );
        Seen::Put("ingresses", Thing::Ingress(Box::new(ingress)))
    };
    lab.service("web", json!({"app": "web"}));
    lab.service("api", json!({"app": "api"}));
    lab.see(ingress(&["web", "api"]));
    assert_eq!(lab.routes(), [("www".to_string(), "api".to_string()), ("www".to_string(), "web".to_string())]);
    lab.see(ingress(&["web"]));
    assert_eq!(lab.routes(), [("www".to_string(), "web".to_string())]);
    lab.see(Seen::Gone("ingresses", keys().ingress("shop", "www")));
    assert!(lab.routes().is_empty());
    assert!(lab.world.relations().all(|route| route != &Relation::new("x", "y", "z")));
}

#[test]
fn usage_becomes_load_against_what_was_asked_for() {
    let mut lab = Lab::new();
    lab.pod("web-1", json!({}), Some("n1"), true);
    let (whole, part) = (keys().pod("shop", "web-1"), keys().container("shop", "web-1", "app"));
    assert_eq!(lab.world.get(&part).unwrap().load, None);
    let usage = [(part.clone(), (0.125, 64.0 * 1024.0 * 1024.0)), (whole.clone(), (0.125, 64.0 * 1024.0 * 1024.0))];
    assert_eq!(lab.see(Seen::Usage(usage.clone().into())).len(), 2);
    assert_eq!(lab.world.get(&part).unwrap().load, Some(0.25));
    assert_eq!(lab.world.get(&whole).unwrap().attrs["usage"], "cpu 125m · memory 64Mi");
    assert!(lab.see(Seen::Usage(usage.into())).is_empty());
    let hot = [(part.clone(), (2.0, 1.0))];
    lab.see(Seen::Usage(hot.into()));
    assert_eq!(lab.world.get(&part).unwrap().load, Some(1.0));
    assert_eq!(lab.world.get(&whole).unwrap().load, None);
}

#[test]
fn trouble_is_written_on_the_cluster_and_cleared_when_it_passes() {
    let mut lab = Lab::new();
    lab.see(Seen::Trouble("ingresses: forbidden".into()));
    assert_eq!(lab.world.get(&keys().cluster()).unwrap().attrs["trouble"], "ingresses: forbidden");
    lab.see(Seen::Reset("pods"));
    lab.see(Seen::Done("pods"));
    assert!(lab.world.get(&keys().cluster()).unwrap().attrs.contains_key("trouble"));
    lab.see(Seen::Reset("ingresses"));
    lab.see(Seen::Done("ingresses"));
    assert!(!lab.world.get(&keys().cluster()).unwrap().attrs.contains_key("trouble"));
}

#[test]
fn by_workload_a_pod_stands_in_the_rack_of_what_owns_it() {
    let mut lab = Lab::by(By::Workload);
    let hashed = json!({"app": "web", "pod-template-hash": "5d9f7c"});
    lab.owned("web-5d9f7c-aaaaa", hashed.clone(), Some("n1"), true, Some(("ReplicaSet", "web-5d9f7c")));
    lab.owned("web-5d9f7c-bbbbb", hashed.clone(), Some("n2"), false, Some(("ReplicaSet", "web-5d9f7c")));
    lab.owned("db-0", json!({"app": "db"}), Some("n1"), true, Some(("StatefulSet", "db")));
    lab.owned("debug", json!({}), None, true, None);
    lab.owned("etcd-n1", json!({}), Some("n1"), true, Some(("Node", "n1")));
    lab.owned("roll-1", json!({}), Some("n1"), true, Some(("Rollout", "roll")));

    let (island, rack) = (keys().space("shop"), keys().workload("shop", "deployment", "web"));
    let (first, second) = (keys().pod("shop", "web-5d9f7c-aaaaa"), keys().pod("shop", "web-5d9f7c-bbbbb"));
    assert_eq!(lab.world.get(&island).unwrap().kind, NAMESPACE);
    assert_eq!(lab.home(&island), Some("k8s/lab"));
    let web = lab.world.get(&rack).unwrap();
    assert_eq!((web.kind.as_str(), web.name.as_str()), (DEPLOYMENT, "web"), "a replica set is read as its deployment");
    assert_eq!(lab.home(&rack), Some(island.as_str()));
    assert_eq!((lab.home(&first), lab.home(&second)), (Some(rack.as_str()), Some(rack.as_str())));
    assert_eq!(web.attrs["ready"], "1 of 2");
    assert_eq!(web.status, Status::Progressing, "one of two is not ready yet");
    assert_eq!(lab.world.get(&keys().workload("shop", "statefulset", "db")).unwrap().kind, STATEFULSET);
    let bare = lab.world.get(&keys().workload("shop", "bare", "bare pods")).unwrap();
    assert_eq!((bare.kind.as_str(), lab.home(&keys().pod("shop", "debug"))), (WORKLOAD, Some(bare.key.as_str())));
    assert!(lab.world.get(&keys().workload("shop", "static", "static pods")).is_some(), "static pods stand together");
    assert_eq!(lab.world.get(&keys().workload("shop", "rollout", "roll")).unwrap().kind, WORKLOAD);
    assert!(lab.world.get(&keys().pending()).is_none(), "a pod with no node stays in its rack");

    let ties = |lab: &Lab| -> Vec<(String, String)> {
        let short = |key: &str| key.rsplit('/').next().unwrap().to_string();
        lab.world.relations().filter(|tie| tie.kind == RUNS).map(|tie| (short(&tie.from), short(&tie.to))).collect()
    };
    assert_eq!(ties(&lab).len(), 5, "every pod that runs is tied to its node");
    assert!(ties(&lab).contains(&("web-5d9f7c-bbbbb".to_string(), "n2".to_string())));
    lab.owned("web-5d9f7c-bbbbb", hashed.clone(), Some("n3"), true, Some(("ReplicaSet", "web-5d9f7c")));
    assert!(ties(&lab).contains(&("web-5d9f7c-bbbbb".to_string(), "n3".to_string())) && ties(&lab).len() == 5);
    assert_eq!(lab.status(&rack), Status::Ok);
    assert_eq!(lab.world.get(&rack).unwrap().attrs["ready"], "2 of 2");

    lab.see(Seen::Gone("pods", second.clone()));
    assert!(lab.world.get(&rack).is_some() && ties(&lab).len() == 4);
    lab.see(Seen::Gone("pods", first));
    assert!(lab.world.get(&rack).is_none(), "a rack goes with its last pod");
    assert!(lab.world.get(&island).is_some(), "the island stays while anything stands on it");
    for gone in ["db-0", "debug", "etcd-n1", "roll-1"] {
        lab.see(Seen::Gone("pods", keys().pod("shop", gone)));
    }
    assert!(lab.world.get(&island).is_none(), "and goes with the last thing on it");
    assert_eq!(lab.world.len(), 2, "the cluster and the island of its nodes are left");
}

#[test]
fn by_workload_a_service_hovers_over_the_rack_of_its_pods_or_over_the_island() {
    let mut lab = Lab::by(By::Workload);
    let (island, service) = (keys().space("shop"), keys().service("shop", "web"));
    let (web, api) = (keys().workload("shop", "deployment", "web"), keys().workload("shop", "deployment", "api"));
    lab.service("web", json!({"tier": "front"}));
    assert_eq!(lab.home(&service), Some(island.as_str()), "with no pod to route to, it hovers over the island");
    lab.owned("web-1", json!({"tier": "front"}), Some("n1"), true, Some(("Deployment", "web")));
    assert_eq!(lab.home(&service), Some(web.as_str()), "its pods stand in one rack: it hovers over that");
    lab.owned("api-1", json!({"tier": "front"}), Some("n1"), true, Some(("Deployment", "api")));
    assert_eq!(lab.home(&service), Some(island.as_str()), "they stand in two: over the island");
    lab.see(Seen::Gone("pods", keys().pod("shop", "api-1")));
    assert_eq!(lab.home(&service), Some(web.as_str()));
    assert!(lab.world.get(&api).is_none());

    lab.see(Seen::Gone("pods", keys().pod("shop", "web-1")));
    assert!(lab.world.get(&web).is_none());
    assert_eq!(lab.home(&service), Some(island.as_str()), "it is still there when the rack under it is gone");
    lab.owned("web-2", json!({"tier": "front"}), Some("n1"), true, Some(("Deployment", "web")));
    assert_eq!(lab.home(&service), Some(web.as_str()));
    assert_eq!(lab.routes().iter().filter(|route| route.0 == "web").count(), 1);

    lab.see(Seen::Gone("pods", keys().pod("shop", "web-2")));
    lab.see(Seen::Gone("services", service.clone()));
    assert!(lab.world.get(&island).is_none() && lab.world.get(&service).is_none());
}

#[test]
fn by_workload_nodes_stand_apart_and_an_ingress_over_its_namespace() {
    let mut lab = Lab::by(By::Workload);
    let node: Node = made(json!({"metadata": {"name": "n1"}}));
    lab.see(Seen::Put("nodes", Thing::Node(Box::new(node))));
    assert_eq!(lab.world.get(&keys().machines()).unwrap().kind, MACHINES);
    assert_eq!(lab.home(&keys().node("n1")), Some(keys().machines().as_str()));
    let ingress: Ingress = made(json!({"metadata": {"name": "www", "namespace": "shop"}, "spec": {}}));
    lab.see(Seen::Put("ingresses", Thing::Ingress(Box::new(ingress))));
    assert_eq!(lab.home(&keys().ingress("shop", "www")), Some(keys().space("shop").as_str()));
    lab.see(Seen::Gone("ingresses", keys().ingress("shop", "www")));
    assert!(lab.world.get(&keys().space("shop")).is_none());
}
