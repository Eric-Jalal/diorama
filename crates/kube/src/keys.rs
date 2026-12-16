use diorama_model::Key;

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
}
