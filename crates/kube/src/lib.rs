#[cfg(feature = "client")]
mod client;
mod keys;
mod kinds;
#[cfg(feature = "client")]
pub mod objects;
mod sim;
pub mod verify;

#[cfg(feature = "client")]
pub use client::{Cluster, Options, Seen, State, Thing};
pub use keys::{Keys, Named};
pub use kinds::{
    By, CALLS, CLUSTER, CONTAINER, DAEMONSET, DEPLOYMENT, INGRESS, INIT, JOB, MACHINES, NAMESPACE, NODE, PENDING, POD,
    ROUTES, RUNS, SERVICE, SIDECAR, STATEFULSET, WORKLOAD, WORKLOADS, kinds, workload,
};
pub use sim::Sim;
