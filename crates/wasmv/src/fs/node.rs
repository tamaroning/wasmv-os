use std::{collections::HashMap, ffi::OsString, sync::Arc};

use tokio::sync::Mutex;

use super::fd::ControlFd;

/// Structs that represent a node on the filesystem tree.
/// There will only be one Node for a given filesystem position.
#[derive(Debug, Default)]
pub struct Node {
    pub(crate) control_fds: Vec<ControlFd>,
    pub(super) parent: Option<Arc<Mutex<Node>>>,
    pub(super) children: HashMap<OsString, Arc<Mutex<Node>>>,
    pub(crate) name: String,
}

impl Node {
    /// Create a new empty Node.
    pub fn new(
        control_fds: Vec<ControlFd>,
        parent: Option<Arc<Mutex<Node>>>,
        name: impl Into<String>,
    ) -> Self {
        Self {
            control_fds,
            parent,
            children: HashMap::new(),
            name: name.into(),
        }
    }

    /// This function is very expensive and should be used only for debugging purposes.
    pub async fn get_path(&self) -> String {
        let mut path = format!("{}", self.name);
        let mut current = self.parent.clone();
        while let Some(node) = current {
            let node = node.lock().await;
            path = format!("{}/{}", node.name, path);
            current = node.parent.clone();
        }
        path
    }
}
