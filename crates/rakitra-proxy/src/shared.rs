// SPDX-License-Identifier: AGPL-3.0-only
//! Rate limits that all nodes count together, in Redis or Valkey (OP-14).
//!
//! The few commands that are needed are written here, instead of a client library. Keys are sent
//! as hashes, so tokens do not end up in the database (SC-04). When the server is slow or gone,
//! each node counts for itself: a limit must never stop the traffic.

use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use openssl::sha::sha256;
use rakitra_bot::Quota;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::time::timeout;

/// Longer than this, and the request is counted here instead.
const PATIENCE: Duration = Duration::from_millis(100);
/// Time without trying after a failure.
const PAUSE: Duration = Duration::from_secs(5);
const CONNECTIONS: usize = 8;

/// The same sliding window as of one node: the window before counts for the part of it that is
/// still in view. Returns 0 when the request is counted, otherwise the milliseconds to wait.
const SCRIPT: &str = "local now=tonumber(ARGV[1]) local win=tonumber(ARGV[2]) \
local most=tonumber(ARGV[3]) local n=math.floor(now/win) \
local cur=KEYS[1]..':'..n local prev=KEYS[1]..':'..(n-1) \
local a=tonumber(redis.call('GET',cur) or '0') local b=tonumber(redis.call('GET',prev) or '0') \
local rest=1-(now-n*win)/win \
if a+b*rest+1>most then return win-(now-n*win) end \
redis.call('INCR',cur) redis.call('PEXPIRE',cur,win*2) return 0";

pub(crate) struct Shared {
    host: String,
    port: u16,
    password: Option<String>,
    idle: Mutex<Vec<BufReader<TcpStream>>>,
    failed: Mutex<Option<Instant>>,
}

impl Shared {
    /// Reads `redis://[:password@]host[:port]`. The connection is made at the first request.
    pub fn new(address: &str) -> Result<Self, String> {
        let rest = address
            .trim()
            .strip_prefix("redis://")
            .ok_or("the address must start with redis://")?
            .trim_end_matches('/');
        let (password, rest) = match rest.rsplit_once('@') {
            Some((user, rest)) => {
                let password = user.split_once(':').map_or(user, |(_, password)| password);
                (Some(password.to_owned()), rest)
            }
            None => (None, rest),
        };
        let (host, port) = match rest.rsplit_once(':') {
            Some((host, port)) if !port.contains(']') => {
                (host, port.parse().map_err(|_| "invalid Redis port")?)
            }
            _ => (rest, 6379),
        };
        let host = host.trim_matches(['[', ']']).to_owned();
        if host.is_empty() || host.contains('/') {
            return Err("invalid Redis address".into());
        }
        Ok(Self {
            host,
            port,
            password,
            idle: Mutex::default(),
            failed: Mutex::default(),
        })
    }

    /// `None` when Redis cannot be asked, otherwise what a limiter of one node answers.
    pub async fn hit(&self, key: &str, quota: Quota) -> Option<Result<(), Duration>> {
        let paused = self
            .failed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_some_and(|at| at.elapsed() < PAUSE);
        if paused {
            return None;
        }
        match timeout(PATIENCE, self.ask(key, quota)).await {
            Ok(Ok(0)) => Some(Ok(())),
            Ok(Ok(wait)) => Some(Err(Duration::from_millis(wait))),
            outcome => {
                let reason = match outcome {
                    Ok(Err(error)) => error,
                    _ => "no answer".into(),
                };
                tracing::warn!(reason, "shared rate limits unavailable, counting here");
                *self.failed.lock().unwrap_or_else(PoisonError::into_inner) = Some(Instant::now());
                None
            }
        }
    }

    async fn ask(&self, key: &str, quota: Quota) -> Result<u64, String> {
        let idle = self
            .idle
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop();
        let mut connection = match idle {
            Some(connection) => connection,
            None => self.connect().await?,
        };
        let window = quota.window.as_millis().max(1);
        let digest = sha256(format!("{key} {} {window}", quota.requests).as_bytes());
        let hashed: String = digest.iter().take(16).map(|b| format!("{b:02x}")).collect();
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |time| time.as_millis());
        let answer = command(
            &mut connection,
            &[
                "EVAL",
                SCRIPT,
                "1",
                &format!("rakitra:rate:{hashed}"),
                &now.to_string(),
                &window.to_string(),
                &quota.requests.to_string(),
            ],
        )
        .await?;
        let wait = answer
            .strip_prefix(':')
            .and_then(|number| number.parse().ok())
            .ok_or_else(|| format!("Redis answered: {answer}"))?;
        let mut idle = self.idle.lock().unwrap_or_else(PoisonError::into_inner);
        if idle.len() < CONNECTIONS {
            idle.push(connection);
        }
        Ok(wait)
    }

    async fn connect(&self) -> Result<BufReader<TcpStream>, String> {
        let stream = TcpStream::connect((self.host.as_str(), self.port))
            .await
            .map_err(|error| error.to_string())?;
        let _ = stream.set_nodelay(true);
        let mut connection = BufReader::new(stream);
        if let Some(password) = &self.password {
            let answer = command(&mut connection, &["AUTH", password]).await?;
            if answer != "+OK" {
                return Err("Redis rejected the password".into());
            }
        }
        Ok(connection)
    }
}

/// Sends one command and returns the first line of the answer, which is all of it for the
/// commands used here.
async fn command(connection: &mut BufReader<TcpStream>, words: &[&str]) -> Result<String, String> {
    let mut request = format!("*{}\r\n", words.len());
    for word in words {
        request.push_str(&format!("${}\r\n{word}\r\n", word.len()));
    }
    connection
        .write_all(request.as_bytes())
        .await
        .map_err(|error| error.to_string())?;
    let mut line = String::new();
    connection
        .take(512)
        .read_line(&mut line)
        .await
        .map_err(|error| error.to_string())?;
    let line = line
        .strip_suffix("\r\n")
        .ok_or("the Redis answer was cut off")?;
    Ok(line.to_owned())
}
