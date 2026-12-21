use diorama_model::Key;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Named<'a> {
    Cluster,
    Pending,
    Machines,
    Space(&'a str),
    /// A namespace, the kind of what owns the pods (as a lower-case word) and its name.
    Workload(&'a str, &'a str, &'a str),
    Node(&'a str),
    Pod(&'a str, &'a str),
    Container(&'a str, &'a str, &'a str),
    Service(&'a str, &'a str),
    Ingress(&'a str, &'a str),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Keys {
    root: Key,
}

impl Keys {
    pub fn new(cluster: &str) -> Keys {
        Keys { root: format!("k8s/{cluster}") }
    }

    pub fn cluster(&self) -> Key {
        self.root.clone()
    }

    pub fn pending(&self) -> Key {
        format!("{}/pending", self.root)
    }

    /// The island the nodes stand on when the cluster is set out by workload.
    pub fn machines(&self) -> Key {
        format!("{}/nodes", self.root)
    }

    pub fn space(&self, space: &str) -> Key {
        format!("{}/ns/{space}", self.root)
    }

    /// What owns a group of pods: `form` is its kind as a lower-case word.
    pub fn workload(&self, space: &str, form: &str, name: &str) -> Key {
        format!("{}/set/{space}/{form}/{name}", self.root)
    }

    pub fn node(&self, name: &str) -> Key {
        format!("{}/node/{name}", self.root)
    }

    pub fn pod(&self, space: &str, name: &str) -> Key {
        format!("{}/pod/{space}/{name}", self.root)
    }

    pub fn container(&self, space: &str, pod: &str, name: &str) -> Key {
        format!("{}/pod/{space}/{pod}/{name}", self.root)
    }

    pub fn service(&self, space: &str, name: &str) -> Key {
        format!("{}/svc/{space}/{name}", self.root)
    }

    pub fn ingress(&self, space: &str, name: &str) -> Key {
        format!("{}/ing/{space}/{name}", self.root)
    }

    pub fn owns(&self, key: &str) -> bool {
        key == self.root || key.strip_prefix(self.root.as_str()).is_some_and(|rest| rest.starts_with('/'))
    }

    pub fn parse<'a>(&self, key: &'a str) -> Option<Named<'a>> {
        if key == self.root {
            return Some(Named::Cluster);
        }
        let rest = key.strip_prefix(self.root.as_str())?.strip_prefix('/')?;
        match rest.split('/').collect::<Vec<_>>().as_slice() {
            ["pending"] => Some(Named::Pending),
            ["nodes"] => Some(Named::Machines),
            ["ns", space] => Some(Named::Space(space)),
            ["set", space, form, name] => Some(Named::Workload(space, form, name)),
            ["node", name] => Some(Named::Node(name)),
            ["pod", space, name] => Some(Named::Pod(space, name)),
            ["pod", space, pod, name] => Some(Named::Container(space, pod, name)),
            ["svc", space, name] => Some(Named::Service(space, name)),
            ["ing", space, name] => Some(Named::Ingress(space, name)),
            _ => None,
        }
    }
}
