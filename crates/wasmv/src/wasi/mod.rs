use rand::distr::{Distribution, StandardUniform};

use crate::{fs, logger, net, result::WasmVResult};

pub mod preview1;
//pub mod preview2;

/// The WASI preview1 context.
pub struct WasiCtx {
    /// The network context.
    net: Option<net::NetCtx>,
    /// The filesystem context.
    fs: Option<fs::FsCtx>,
    /// Environmental variables.
    envvars: Vec<(String, String)>,
    /// Arguments.
    args: Vec<String>,
}

impl std::fmt::Debug for WasiCtx {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WasiCtx").finish()
    }
}

impl Default for WasiCtx {
    fn default() -> Self {
        Self::new()
    }
}

impl WasiCtx {
    pub fn new() -> Self {
        logger::init_log();

        Self {
            net: None,
            fs: None,
            envvars: vec![],
            args: vec![],
        }
    }

    pub fn with_environment(mut self, envvars: Vec<(String, String)>) -> Self {
        self.envvars = envvars;
        self
    }

    pub fn with_arguments(mut self, args: Vec<String>) -> Self {
        self.args = args;
        self
    }

    pub fn with_network(mut self) -> WasmVResult<Self> {
        let net = net::NetCtx::init()?;
        self.net = Some(net);
        Ok(self)
    }

    pub async fn with_filesystem(mut self) -> Self {
        let fs = fs::FsCtx::new().await;
        self.fs = Some(fs);
        self
    }

    pub async fn with_preopen_dir(mut self) -> Self {
        self.fs.as_mut().unwrap().server.preopen_dir().await;
        self
    }

    pub fn get_environment(&self) -> &[(String, String)] {
        &self.envvars
    }

    pub fn get_arguments(&self) -> &[String] {
        &self.args
    }

    pub fn get_random_bytes(&mut self, len: u64) -> Vec<u8> {
        let mut rng = rand::rng();
        StandardUniform
            .sample_iter(&mut rng)
            .take(len as usize)
            .collect()
    }
}
