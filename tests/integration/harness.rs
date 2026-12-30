// SPDX-License-Identifier: AGPL-3.0-only

use std::fs::File;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const BINARY: &str = env!("CARGO_BIN_EXE_rakitra-waf");
pub const TRAVERSAL_RULE: &str =
    "rules: [{id: traversal-001, name: x, detector: path_traversal, mode: block, score: 5}]";

/// What a configuration can refer to.
pub struct Setup {
    pub directory: PathBuf,
    pub upstream: SocketAddr,
    pub proxy: SocketAddr,
}

/// A running rakitra-waf. Stopped when dropped.
pub struct Waf {
    process: Child,
    pub proxy: SocketAddr,
    pub tls: SocketAddr,
    pub panel: SocketAddr,
    directory: PathBuf,
    upstream: Upstream,
    own_database: bool,
}

impl Waf {
    /// The configuration has the applications `shop.test` and `down.test`, whose upstream is down.
    pub fn start(mode: &str) -> Self {
        let [closed] = free_addresses();
        Self::launch(|setup| {
            format!(
                "apps:
- {{name: shop, domains: [shop.test], upstreams: ['{}'], mode: {mode}}}
- {{name: down, domains: [down.test], upstreams: ['{closed}'], mode: {mode}}}
{TRAVERSAL_RULE}",
                setup.upstream
            )
        })
    }

    /// Starts with a configuration that `apps` completes. It can also put files in the directory.
    pub fn launch(apps: impl FnOnce(&Setup) -> String) -> Self {
        Self::launch_with(|_| String::new(), apps)
    }

    /// `admin` adds settings to that section, each with a comma in front.
    pub fn launch_with(
        admin: impl FnOnce(&Setup) -> String,
        apps: impl FnOnce(&Setup) -> String,
    ) -> Self {
        let directory = temporary_directory();
        let upstream = Upstream::start("one");
        let [proxy, tls, panel] = free_addresses();
        let setup = Setup {
            directory: directory.clone(),
            upstream: upstream.address,
            proxy,
        };
        let admin = admin(&setup);
        let apps = apps(&setup);
        let own_database = !apps.contains("storage:");
        let storage = if !own_database {
            String::new()
        } else {
            format!(
                "storage: {{path: '{}', recording: {{sample_percent: 100}}}}",
                directory.join("data/waf.db").display()
            )
        };
        let config = format!(
            "version: 1
proxy: {{listen: ['{proxy}'], listen_tls: ['{tls}'], https_port: {port}}}
admin: {{socket: '{socket}', listen: '{panel}'{admin}}}
{storage}
{apps}",
            port = tls.port(),
            socket = directory.join("admin.sock").display(),
        );
        std::fs::write(directory.join("rakitra-waf.yaml"), config).unwrap();
        let process = run(&directory);
        let waf = Self {
            process,
            proxy,
            tls,
            panel,
            directory,
            upstream,
            own_database,
        };
        waf.wait_until_ready();
        waf
    }

    fn wait_until_ready(&self) {
        let ready = eventually(|| {
            let open = |address: &SocketAddr| TcpStream::connect(address).is_ok();
            let config = std::fs::read_to_string(self.config()).unwrap();
            let panel = config.contains("web_ui: false") || open(&self.panel);
            [self.proxy, self.tls].iter().all(open) && panel && self.socket().exists()
        });
        assert!(ready, "rakitra-waf did not start: {}", self.logs());
        // The database is opened after the ports, and commands need it. A test that brings its
        // own storage may mean it to stay unavailable.
        if self.own_database {
            let stored = eventually(|| self.cli(&["config", "history"]).status.success());
            assert!(stored, "the database did not open: {}", self.logs());
        }
    }

    /// Stops gracefully and starts again with the same files.
    pub fn restart(&mut self) {
        self.stop();
        self.start_again();
    }

    /// After [`Self::stop`].
    pub fn start_again(&mut self) {
        self.process = run(&self.directory);
        self.wait_until_ready();
    }

    /// Runs a CLI command that has to succeed, and returns its answer.
    pub fn ask(&self, arguments: &[&str]) -> serde_json::Value {
        let output = self.cli(&[arguments, &["--json"]].concat());
        assert!(output.status.success(), "{arguments:?}: {output:?}");
        serde_json::from_slice(&output.stdout).unwrap()
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.directory.join(name)
    }

    /// Runs a CLI command against this server.
    pub fn cli(&self, arguments: &[&str]) -> Output {
        Command::new(BINARY)
            .args(arguments)
            .arg("--socket")
            .arg(self.socket())
            .output()
            .unwrap()
    }

    pub fn edit_config(&self, from: &str, to: &str) {
        let text = std::fs::read_to_string(self.config()).unwrap();
        assert!(text.contains(from), "{text}");
        std::fs::write(self.config(), text.replace(from, to)).unwrap();
    }

    pub fn get(&self, host: &str, target: &str, headers: &str) -> String {
        get(self.proxy, host, target, headers)
    }

    pub fn panel_get(&self, host: &str, target: &str) -> String {
        get(self.panel, host, target, "")
    }

    pub fn panel_send(&self, request: &str) -> String {
        exchange(connect(self.panel), request.as_bytes())
    }

    pub fn socket(&self) -> PathBuf {
        self.directory.join("admin.sock")
    }

    pub fn config(&self) -> PathBuf {
        self.directory.join("rakitra-waf.yaml")
    }

    pub fn proxy_port(&self) -> u16 {
        self.proxy.port()
    }

    pub fn upstream_address(&self) -> SocketAddr {
        self.upstream.address
    }

    pub fn upstream_requests(&self) -> usize {
        self.upstream.received().len()
    }

    /// Stops gracefully, so that buffered log lines are written, and returns the log.
    pub fn stop(&mut self) -> String {
        let pid = self.process.id().to_string();
        assert!(
            Command::new("kill")
                .args(["-TERM", &pid])
                .status()
                .unwrap()
                .success()
        );
        assert!(self.process.wait().unwrap().success());
        self.logs()
    }

    /// Everything the upstream received, one entry per connection.
    pub fn upstream_received(&self) -> Vec<String> {
        self.upstream.received()
    }

    pub fn logs(&self) -> String {
        std::fs::read_to_string(self.directory.join("log")).unwrap()
    }
}

impl Drop for Waf {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
        let _ = std::fs::remove_dir_all(&self.directory);
    }
}

fn run(directory: &Path) -> Child {
    let log = File::options()
        .create(true)
        .append(true)
        .open(directory.join("log"))
        .unwrap();
    Command::new(BINARY)
        .args(["run", "--config"])
        .arg(directory.join("rakitra-waf.yaml"))
        // Only the tests of updates put a key there.
        .env(
            "RAKITRA_WAF_RELEASE_KEY_FILE",
            directory.join("release.pem"),
        )
        .stdout(log.try_clone().unwrap())
        .stderr(log)
        .spawn()
        .unwrap()
}

pub fn temporary_directory() -> PathBuf {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let number = NEXT.fetch_add(1, Ordering::SeqCst);
    let path = std::env::temp_dir().join(format!("rwaf-{}-{number}", std::process::id()));
    std::fs::create_dir(&path).unwrap();
    path
}

/// Addresses that nothing listens on. Their ports are below the ones that systems give to outgoing
/// connections, so that nobody else gets them while a server starts, or starts again.
pub fn free_addresses<const N: usize>() -> [SocketAddr; N] {
    const FIRST: u32 = 12_000;
    const COUNT: u32 = 20_000;
    static NEXT: AtomicU32 = AtomicU32::new(0);
    std::array::from_fn(|_| {
        // Tests that run at the same time in another process start somewhere else.
        let start = std::process::id().wrapping_mul(127);
        let free = (0..COUNT).find_map(|_| {
            let number = start.wrapping_add(NEXT.fetch_add(1, Ordering::SeqCst));
            let port = u16::try_from(FIRST + number % COUNT).unwrap();
            let listener = TcpListener::bind(("127.0.0.1", port)).ok()?;
            listener.local_addr().ok()
        });
        free.expect("a free port")
    })
}

/// Waits up to 15 seconds for something to become true.
pub fn eventually(mut condition: impl FnMut() -> bool) -> bool {
    (0..300).any(|attempt| {
        if attempt > 0 {
            std::thread::sleep(Duration::from_millis(50));
        }
        condition()
    })
}

/// Echoes each request, after its own name, and records every byte it receives.
pub struct Upstream {
    pub address: SocketAddr,
    received: Arc<Mutex<Vec<Vec<u8>>>>,
}

impl Upstream {
    pub fn start(name: &'static str) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let received = Arc::new(Mutex::new(Vec::new()));
        let record = received.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let record = record.clone();
                std::thread::spawn(move || serve(stream.unwrap(), name, &record));
            }
        });
        Self { address, received }
    }

    /// Answers these paths with their content, and others with 404.
    pub fn serving(files: Vec<(String, Vec<u8>)>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let received = Arc::new(Mutex::new(Vec::new()));
        let record = Arc::clone(&received);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut head = Vec::new();
                let mut byte = [0];
                while !head.ends_with(b"\r\n\r\n") && stream.read(&mut byte).unwrap_or(0) == 1 {
                    head.push(byte[0]);
                }
                let text = String::from_utf8_lossy(&head).into_owned();
                record.lock().unwrap().push(head);
                let path = text.split(' ').nth(1).unwrap_or_default();
                let found = files.iter().find(|(name, _)| name == path);
                let (status, body) = match found {
                    Some((_, body)) => ("200 OK", &body[..]),
                    None => ("404 Not Found", &b""[..]),
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(body);
            }
        });
        Self { address, received }
    }

    pub fn received(&self) -> Vec<String> {
        let received = self.received.lock().unwrap();
        received
            .iter()
            .map(|bytes| String::from_utf8_lossy(bytes).into_owned())
            .collect()
    }
}

/// Answers `/slow` after a second. After a WebSocket upgrade, everything is sent back.
fn serve(mut stream: TcpStream, name: &str, record: &Mutex<Vec<Vec<u8>>>) {
    let mut received = Vec::new();
    let mut byte = [0];
    while !received.ends_with(b"\r\n\r\n") {
        if stream.read(&mut byte).unwrap_or(0) == 0 {
            return;
        }
        received.push(byte[0]);
    }
    let head = String::from_utf8_lossy(&received).into_owned();
    if head.to_lowercase().contains("upgrade: websocket") {
        record.lock().unwrap().push(received);
        let answer = "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\n\
                      Connection: Upgrade\r\n\r\n";
        let _ = stream.write_all(answer.as_bytes());
        let _ = std::io::copy(&mut stream.try_clone().unwrap(), &mut stream);
        return;
    }
    // Only requests with a body are followed by more bytes. Whatever arrives is recorded,
    // because smuggled requests would be part of it.
    let lower = head.to_lowercase();
    if lower.contains("content-length") || lower.contains("transfer-encoding") {
        stream
            .set_read_timeout(Some(Duration::from_millis(200)))
            .unwrap();
        let mut buffer = [0; 4096];
        while let Ok(count @ 1..) = stream.read(&mut buffer) {
            received.extend_from_slice(&buffer[..count]);
        }
    }
    record.lock().unwrap().push(received);
    if head.starts_with("GET /slow") {
        std::thread::sleep(Duration::from_secs(1));
    }
    let (kind, body) = if head.starts_with("GET /error") {
        let trace = "java.lang.Error\n\tat com.shop.Secret.open(Secret.java:42)";
        ("text/html", trace.repeat(3))
    } else {
        ("text/plain", format!("upstream={name}\n{head}"))
    };
    let _ = write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}

/// Sends raw bytes and returns everything that comes back.
pub fn exchange(mut stream: impl Read + Write, request: &[u8]) -> String {
    stream.write_all(request).unwrap();
    let mut response = Vec::new();
    // The connection may be reset after a rejection. What was received until then counts.
    let _ = stream.read_to_end(&mut response);
    String::from_utf8_lossy(&response).into_owned()
}

pub fn connect(address: SocketAddr) -> TcpStream {
    let stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    stream
}

fn get(address: SocketAddr, host: &str, target: &str, headers: &str) -> String {
    let request =
        format!("GET {target} HTTP/1.1\r\nHost: {host}\r\n{headers}Connection: close\r\n\r\n");
    exchange(connect(address), request.as_bytes())
}
