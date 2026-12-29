use diorama_model::{Arrange, Copies, Delta, Kind, Line, Shape};

pub const CLUSTER: &str = "cluster";
pub const NAMESPACE: &str = "namespace";
pub const DEPLOYMENT: &str = "deployment";
pub const STATEFULSET: &str = "statefulset";
pub const DAEMONSET: &str = "daemonset";
pub const JOB: &str = "job";
pub const WORKLOAD: &str = "workload";
pub const MACHINES: &str = "machines";
pub const NODE: &str = "node";
pub const PENDING: &str = "unscheduled";
pub const POD: &str = "pod";
pub const CONTAINER: &str = "container";
pub const SIDECAR: &str = "sidecar";
pub const INIT: &str = "init";
pub const SERVICE: &str = "service";
pub const INGRESS: &str = "ingress";
pub const ROUTES: &str = "routes";
pub const RUNS: &str = "runs on";
pub const CALLS: &str = "calls";

const SPACE: &str = "namespace";

/// The kinds of thing that own pods, each drawn as a rack of them.
pub const WORKLOADS: [&str; 5] = [DEPLOYMENT, STATEFULSET, DAEMONSET, JOB, WORKLOAD];

/// How a cluster is set out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum By {
    /// By what its pods do. A namespace is an island; what owns a group of pods (a deployment,
    /// a stateful set, a daemon set, a job) is a rack of them on a plinth of its own, with the
    /// service that routes to them over it. The nodes stand on an island apart.
    #[default]
    Workload,
    /// By where its pods run. A node is a rack of the pods on it, and the racks stand in rows.
    Node,
}

/// The kind of thing that owns pods, from the lower-case word for it.
pub fn workload(form: &str) -> &'static str {
    WORKLOADS.into_iter().find(|kind| *kind == form).unwrap_or(WORKLOAD)
}

/// A pod is a unit of a rack. It holds its containers in a row: shipping containers, with a
/// sidecar hitched beside the one it serves and an init container as a card that is done. A
/// service is a hub over the pods it routes to, an ingress a gate over the services. What the
/// rack is depends on how the cluster is set out.
pub fn kinds(by: By) -> Vec<Delta> {
    let mut kinds = vec![
        Kind::new(POD).shape(Shape::Unit).arrange(Arrange::Row).size(1.3, 0.5, 1.15).group_by(SPACE),
        Kind::new(CONTAINER).shape(Shape::Crate).size(0.82, 0.36, 0.96).group_by(SPACE),
        Kind::new(SIDECAR).shape(Shape::Clip).size(0.44, 0.27, 0.72).color(0x8E96A8).order(1),
        Kind::new(INIT).shape(Shape::Card).size(0.15, 0.3, 0.6).color(0x6C7384).order(2),
        Kind::new(SERVICE).shape(Shape::Hub).size(1.5, 0.55, 1.5).group_by(SPACE).plane(1).copies(Copies::Many),
        Kind::new(INGRESS).shape(Shape::Gate).size(1.9, 1.7, 0.6).group_by(SPACE).plane(2).copies(Copies::Many),
    ];
    kinds.push(Kind::new(CALLS).line(Line::Cable).color(0x7FA8D9));
    // What a container printed when it broke stands beside it in its pod.
    kinds.extend(diorama_model::fault_kinds());
    let cluster = Kind::new(CLUSTER).shape(Shape::Hall).size(12.0, 0.4, 12.0).color(0x39404D).open_at(0.02);
    match by {
        By::Node => kinds.extend([
            cluster,
            Kind::new(NODE)
                .shape(Shape::Rack)
                .arrange(Arrange::Stack)
                .size(1.9, 3.2, 1.3)
                .color(0x566074)
                .order(1)
                .open_at(0.03),
            Kind::new(PENDING).size(3.0, 0.3, 3.0).color(0x6A5A36).copies(Copies::Many),
            // Set out by node, nothing says which pods stand in for each other: a pod is not
            // taken for the only one of its kind.
            Kind::new(POD)
                .shape(Shape::Unit)
                .arrange(Arrange::Row)
                .size(1.3, 0.5, 1.15)
                .group_by(SPACE)
                .copies(Copies::Many),
        ]),
        By::Workload => {
            let rack = |name: &str| {
                Kind::new(name)
                    .shape(Shape::Station)
                    .arrange(Arrange::Stack)
                    .size(2.1, 1.3, 2.0)
                    .color(0x566074)
                    .open_at(0.012)
                    .copies(Copies::Members)
            };
            kinds.extend(WORKLOADS.map(rack));
            kinds.extend([
                cluster.arrange(Arrange::Pack),
                Kind::new(NAMESPACE)
                    .shape(Shape::Isle)
                    .arrange(Arrange::Pack)
                    .size(5.0, 0.4, 5.0)
                    .group_by(SPACE)
                    .open_at(0.025),
                Kind::new(MACHINES)
                    .shape(Shape::Isle)
                    .arrange(Arrange::Pack)
                    .size(5.0, 0.4, 5.0)
                    .color(0x4A5364)
                    .order(9)
                    .open_at(0.025),
                Kind::new(NODE).shape(Shape::Rack).size(1.2, 1.9, 1.0).color(0x566074),
                Kind::new(RUNS).line(Line::Tie),
            ]);
        }
    }
    kinds.into_iter().map(Delta::Kind).collect()
}
