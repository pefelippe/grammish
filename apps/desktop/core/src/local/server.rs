//! Runs the bundled llama-server: a random port on 127.0.0.1, a random API
//! key, started on first use, restarted with backoff when it dies, and
//! killed with the app (a Job Object on Windows). The server unloads the
//! model by itself after a while without requests.

use crate::ai::engines::{openai::OpenAiCompatible, Capabilities, Engine, GenOutput, GenRequest, Health, ModelSize};
use crate::ai::AiError;
use async_trait::async_trait;
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio_util::sync::CancellationToken;

#[derive(Clone, Debug)]
pub struct ServerConfig {
    /// llama-server(.exe), next to its libraries.
    pub binary: PathBuf,
    pub model: PathBuf,
    /// Catalog id, for logs and the cache key.
    pub model_id: String,
    pub threads: usize,
    pub ctx: u32,
    /// Seconds without requests before the server frees the model's memory.
    pub sleep_after_secs: u32,
    /// Where the server writes its log.
    pub log_file: Option<PathBuf>,
}

/// Give up restarting after this many crashes in a row; the next try waits
/// a bit longer each time.
const MAX_CRASHES: u32 = 5;
const LOAD_TIMEOUT: Duration = Duration::from_secs(180);

enum State {
    Stopped,
    Starting,
    Running(Arc<OpenAiCompatible>),
}

struct Inner {
    state: State,
    child: Option<Child>,
    crashes: u32,
    next_try: Option<Instant>,
    last_error: String,
    #[cfg(windows)]
    job: Option<job::Job>,
}

pub struct LocalServer {
    cfg: ServerConfig,
    inner: Arc<Mutex<Inner>>,
}

impl LocalServer {
    pub fn new(cfg: ServerConfig) -> Self {
        let inner = Inner {
            state: State::Stopped,
            child: None,
            crashes: 0,
            next_try: None,
            last_error: String::new(),
            #[cfg(windows)]
            job: None,
        };
        Self { cfg, inner: Arc::new(Mutex::new(inner)) }
    }

    /// True once the model is loaded and answering.
    pub fn is_ready(&self) -> bool {
        matches!(self.inner.lock().unwrap().state, State::Running(_))
    }

    pub fn last_error(&self) -> String {
        self.inner.lock().unwrap().last_error.clone()
    }

    /// Starts the server in the background if it isn't running. Returns the
    /// engine when it is ready, or ModelLoading while it starts.
    pub fn ensure_started(&self) -> Result<Arc<OpenAiCompatible>, AiError> {
        let mut g = self.inner.lock().unwrap();
        // A server that exited on its own counts as a crash.
        if let Some(child) = g.child.as_mut() {
            if let Ok(Some(status)) = child.try_wait() {
                g.child = None;
                g.state = State::Stopped;
                g.crashes += 1;
                g.last_error = format!("the model server stopped ({status})");
                g.next_try = Some(Instant::now() + backoff(g.crashes));
                tracing::warn!(crashes = g.crashes, "local model server exited");
            }
        }
        match &g.state {
            State::Running(e) => return Ok(e.clone()),
            State::Starting => return Err(AiError::ModelLoading),
            State::Stopped => {}
        }
        if g.crashes >= MAX_CRASHES {
            return Err(AiError::Unavailable(format!("the model server keeps stopping: {}", g.last_error)));
        }
        if g.next_try.is_some_and(|t| Instant::now() < t) {
            return Err(AiError::ModelLoading);
        }
        let port = free_port().map_err(|e| AiError::Unavailable(e.to_string()))?;
        let key = random_key();
        let child = self.spawn(port, &key).map_err(|e| {
            g.last_error = e.clone();
            AiError::Unavailable(e)
        })?;
        #[cfg(windows)]
        {
            if g.job.is_none() {
                g.job = job::Job::new().ok();
            }
            if let Some(j) = &g.job {
                j.assign(&child);
            }
        }
        g.child = Some(child);
        g.state = State::Starting;
        let engine = Arc::new(OpenAiCompatible::new("local", &format!("http://127.0.0.1:{port}"), Some(key), &self.cfg.model_id, ModelSize::Small));
        let inner = self.inner.clone();
        tokio::spawn(async move {
            let started = Instant::now();
            loop {
                tokio::time::sleep(Duration::from_millis(250)).await;
                let health = engine.health().await;
                let mut g = inner.lock().unwrap();
                if !matches!(g.state, State::Starting) {
                    return;
                }
                if health == Health::Ok {
                    tracing::info!(ms = started.elapsed().as_millis() as u64, "local model ready");
                    g.state = State::Running(engine);
                    g.crashes = 0;
                    return;
                }
                let exited = g.child.as_mut().map_or(true, |c| matches!(c.try_wait(), Ok(Some(_))));
                if exited || started.elapsed() > LOAD_TIMEOUT {
                    if let Some(mut c) = g.child.take() {
                        let _ = c.kill();
                        let _ = c.wait();
                    }
                    g.state = State::Stopped;
                    g.crashes += 1;
                    g.last_error = if exited { "the model server stopped while loading".into() } else { "the model took too long to load".into() };
                    g.next_try = Some(Instant::now() + backoff(g.crashes));
                    return;
                }
            }
        });
        Err(AiError::ModelLoading)
    }

    fn spawn(&self, port: u16, key: &str) -> Result<Child, String> {
        let c = &self.cfg;
        if !c.binary.exists() {
            return Err(format!("the model server isn't installed ({})", c.binary.display()));
        }
        if !c.model.exists() {
            return Err("the model isn't downloaded".into());
        }
        let mut cmd = Command::new(&c.binary);
        cmd.arg("-m")
            .arg(&c.model)
            .args(["--host", "127.0.0.1", "--port", &port.to_string(), "--api-key", key])
            .args(["-c", &c.ctx.to_string(), "-t", &c.threads.to_string(), "-np", "1"])
            .args(["--jinja", "--no-webui", "--sleep-idle-seconds", &c.sleep_after_secs.to_string()])
            .stdin(Stdio::null());
        if let Some(dir) = c.binary.parent() {
            cmd.current_dir(dir); // its libraries sit next to it
        }
        match &c.log_file {
            Some(f) => {
                let file = std::fs::File::create(f).map_err(|e| e.to_string())?;
                cmd.stdout(Stdio::null()).stderr(file);
            }
            None => {
                cmd.stdout(Stdio::null()).stderr(Stdio::null());
            }
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        cmd.spawn().map_err(|e| format!("couldn't start the model server: {e}"))
    }

    /// Stops the server, as when the person switches to a cloud provider.
    pub fn stop(&self) {
        let mut g = self.inner.lock().unwrap();
        if let Some(mut c) = g.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        g.state = State::Stopped;
    }
}

impl Drop for LocalServer {
    fn drop(&mut self) {
        self.stop();
    }
}

fn backoff(crashes: u32) -> Duration {
    Duration::from_secs(2u64.pow(crashes.min(6)))
}

pub(crate) fn free_port() -> std::io::Result<u16> {
    Ok(std::net::TcpListener::bind("127.0.0.1:0")?.local_addr()?.port())
}

/// A key other programs on the computer can't guess, so only the app talks
/// to its model server. Mixes the OS-seeded hasher keys, the time and, where
/// there is one, /dev/urandom.
fn random_key() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut h = Sha256::new();
    for i in 0..4u8 {
        let mut x = std::collections::hash_map::RandomState::new().build_hasher();
        x.write_u8(i);
        h.update(x.finish().to_le_bytes());
    }
    h.update(format!("{:?}{}", std::time::SystemTime::now(), std::process::id()));
    if let Ok(mut f) = std::fs::File::open("/dev/urandom") {
        use std::io::Read;
        let mut b = [0u8; 32];
        if f.read_exact(&mut b).is_ok() {
            h.update(b);
        }
    }
    hex::encode(h.finalize())
}

#[async_trait]
impl Engine for LocalServer {
    fn id(&self) -> &str {
        "local"
    }
    fn model(&self) -> &str {
        &self.cfg.model_id
    }
    fn size(&self) -> ModelSize {
        ModelSize::Small
    }
    fn remote(&self) -> bool {
        false
    }
    fn ready(&self) -> bool {
        self.is_ready()
    }
    async fn capabilities(&self) -> Capabilities {
        match self.ensure_started() {
            Ok(e) => e.capabilities().await,
            Err(_) => Capabilities::default(),
        }
    }
    async fn generate(&self, req: &GenRequest, cancel: &CancellationToken) -> Result<GenOutput, AiError> {
        let engine = self.ensure_started()?;
        engine.generate(req, cancel).await
    }
    async fn tokenize(&self, text: &str) -> Option<u32> {
        self.ensure_started().ok()?.tokenize(text).await
    }
    async fn health(&self) -> Health {
        match self.ensure_started() {
            Ok(e) => e.health().await,
            Err(AiError::ModelLoading) => Health::Loading,
            Err(_) => Health::Down,
        }
    }
}

#[cfg(windows)]
pub(crate) mod job {
    //! A Job Object that kills the model server when the app goes away, even
    //! when the app crashes.
    use std::os::windows::io::AsRawHandle;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };

    pub struct Job(HANDLE);

    // The handle is only used behind the server's mutex.
    unsafe impl Send for Job {}

    impl Job {
        pub fn new() -> windows::core::Result<Job> {
            unsafe {
                let h = CreateJobObjectW(None, PCWSTR::null())?;
                let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
                info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                SetInformationJobObject(
                    h,
                    JobObjectExtendedLimitInformation,
                    &info as *const _ as *const core::ffi::c_void,
                    std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                )?;
                Ok(Job(h))
            }
        }

        pub fn assign(&self, child: &std::process::Child) {
            unsafe {
                let _ = AssignProcessToJobObject(self.0, HANDLE(child.as_raw_handle()));
            }
        }
    }

    impl Drop for Job {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_long_and_differ() {
        let (a, b) = (random_key(), random_key());
        assert_eq!(a.len(), 64);
        assert_ne!(a, b);
    }

    #[tokio::test]
    async fn reports_a_missing_binary() {
        let s = LocalServer::new(ServerConfig {
            binary: "/nonexistent/llama-server".into(),
            model: "/nonexistent/m.gguf".into(),
            model_id: "m".into(),
            threads: 1,
            ctx: 2048,
            sleep_after_secs: 60,
            log_file: None,
        });
        assert!(matches!(s.ensure_started(), Err(AiError::Unavailable(_))));
    }

    /// Starts the real server when GRAMMISH_TEST_LLAMA and GRAMMISH_TEST_MODEL
    /// point at a llama-server and a GGUF model.
    #[tokio::test]
    async fn runs_a_real_server() {
        let (Ok(bin), Ok(model)) = (std::env::var("GRAMMISH_TEST_LLAMA"), std::env::var("GRAMMISH_TEST_MODEL")) else { return };
        let s = LocalServer::new(ServerConfig { binary: bin.into(), model: model.into(), model_id: "test".into(), threads: 4, ctx: 4096, sleep_after_secs: 60, log_file: None });
        assert!(matches!(s.ensure_started(), Err(AiError::ModelLoading)));
        let started = Instant::now();
        while !s.is_ready() {
            assert!(started.elapsed() < Duration::from_secs(120), "server never became ready: {}", s.last_error());
            tokio::time::sleep(Duration::from_millis(200)).await;
            let _ = s.ensure_started();
        }
        let gw = crate::ai::Gateway::new(Some(Arc::new(s)));
        let req = crate::types::CheckRequest {
            text: "I has went home.".into(),
            app: "notepad.exe".into(),
            lang: crate::types::Lang::En,
            tone: crate::types::Tone::Neutral,
            explain_in: crate::types::Lang::En,
        };
        let out = gw.check(&req, &CancellationToken::new()).await.unwrap();
        assert!(!out.suggestions.is_empty());
    }
}
