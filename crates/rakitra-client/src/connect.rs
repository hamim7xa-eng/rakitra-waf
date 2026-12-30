// SPDX-License-Identifier: AGPL-3.0-only
//! Where the server is: a Unix socket on this computer, or another computer over TLS.

use std::fmt;
use std::net::Ipv6Addr;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Arc, OnceLock};
use std::task::{Context, Poll};

use openssl::hash::MessageDigest;
use openssl::ssl::{SslConnector, SslMethod, SslVerifyMode};
use openssl::x509::X509VerifyResult;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::{TcpStream, UnixStream};
use tokio_openssl::SslStream;

use crate::{ClientError, USER_HEADER, user};

/// The start of the cookie of a session, up to its value.
pub(crate) const COOKIE: &str = "rakitra_waf_session=";

/// Address of a server, always `https`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Url {
    /// Without the brackets of an IPv6 address.
    host: String,
    port: u16,
}

impl Url {
    /// Explains what is wrong with an address.
    pub fn parse(text: &str) -> Result<Self, String> {
        let text = text.trim();
        let Some(rest) = text.strip_prefix("https://") else {
            return Err(format!(
                "\"{text}\" must start with https://, for example https://waf.example.com:9443"
            ));
        };
        let wrong = || format!("invalid server address \"{text}\"");
        let uri: http::Uri = text.parse().map_err(|_| wrong())?;
        let authority = uri.authority().ok_or_else(wrong)?;
        // Also refuses a name and password in front of the host.
        if rest.trim_end_matches('/') != authority.as_str() || rest.contains('@') {
            return Err(format!("{}, give only the name and port", wrong()));
        }
        let host = authority.host().to_ascii_lowercase();
        let host = match host.strip_prefix('[') {
            Some(rest) => {
                let inner = rest.trim_end_matches(']');
                inner.parse::<Ipv6Addr>().map_err(|_| wrong())?.to_string()
            }
            None => host,
        };
        let port = match authority.as_str().rsplit_once(':') {
            Some((_, port)) if !port.contains(']') => port.parse().map_err(|_| wrong())?,
            _ => 443,
        };
        if host.is_empty() || port == 0 {
            return Err(wrong());
        }
        Ok(Self { host, port })
    }

    fn authority(&self) -> String {
        let port = match self.port {
            443 => String::new(),
            port => format!(":{port}"),
        };
        if self.host.contains(':') {
            format!("[{}]{port}", self.host)
        } else {
            format!("{}{port}", self.host)
        }
    }
}

impl fmt::Display for Url {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "https://{}", self.authority())
    }
}

#[derive(Clone, Default, PartialEq, Eq)]
pub enum Credential {
    #[default]
    None,
    /// Made with `rakitra-waf token add`.
    Token(String),
    /// Of someone who logged in with a code.
    Session(String),
}

/// Never shows the secret.
impl fmt::Debug for Credential {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::None => "None",
            Self::Token(_) => "Token",
            Self::Session(_) => "Session",
        })
    }
}

/// A server on another computer.
#[derive(Clone)]
pub struct Remote {
    pub url: Url,
    pub credential: Credential,
    fingerprint: Option<String>,
    /// Reading the trusted authorities takes a while.
    connector: Arc<OnceLock<SslConnector>>,
}

impl fmt::Debug for Remote {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({:?})", self.url, self.credential)
    }
}

impl Remote {
    /// With a fingerprint (SHA-256, in hexadecimal), exactly that certificate is trusted.
    /// Otherwise the authorities that this computer trusts have to vouch for it.
    pub fn new(url: Url, fingerprint: Option<&str>) -> Result<Self, String> {
        let fingerprint = fingerprint.map(|text| {
            let hex: String = text.chars().filter(|c| !matches!(c, ':' | ' ')).collect();
            if hex.len() == 64 && hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                Ok(hex.to_ascii_lowercase())
            } else {
                Err("the fingerprint must be SHA-256: 64 hexadecimal digits".to_owned())
            }
        });
        Ok(Self {
            url,
            credential: Credential::None,
            fingerprint: fingerprint.transpose()?,
            connector: Arc::default(),
        })
    }

    pub fn fingerprint(&self) -> Option<&str> {
        self.fingerprint.as_deref()
    }

    fn connector(&self) -> Result<&SslConnector, String> {
        if let Some(connector) = self.connector.get() {
            return Ok(connector);
        }
        let failed = |error: openssl::error::ErrorStack| error.to_string();
        let mut builder = SslConnector::builder(SslMethod::tls_client()).map_err(failed)?;
        // The OpenSSL in this binary does not know where the system keeps them.
        if self.fingerprint.is_none()
            && let Some(file) = rakitra_rules::system_authorities()
        {
            builder
                .set_ca_file(&file)
                .map_err(|error| format!("{}: {error}", file.display()))?;
        }
        // What does not verify is refused in `connect`, with its fingerprint.
        builder.set_verify(SslVerifyMode::NONE);
        Ok(self.connector.get_or_init(|| builder.build()))
    }

    async fn connect(&self) -> Result<SslStream<TcpStream>, ClientError> {
        let server = self.url.to_string();
        let tls = |reason: String| ClientError::Tls {
            server: server.clone(),
            reason,
        };
        let failed = |error: openssl::error::ErrorStack| tls(error.to_string());
        let connector = self.connector().map_err(tls)?;
        let host = self.url.host.as_str();
        let ssl = connector
            .configure()
            .map_err(failed)?
            .into_ssl(host)
            .map_err(failed)?;
        let stream = TcpStream::connect((host, self.url.port))
            .await
            .map_err(|reason| ClientError::Connect {
                server: server.clone(),
                reason,
            })?;
        let mut stream = SslStream::new(ssl, stream).map_err(failed)?;
        Pin::new(&mut stream)
            .connect()
            .await
            .map_err(|error| tls(error.to_string()))?;
        let certificate = stream.ssl().peer_certificate();
        let certificate = certificate.ok_or_else(|| tls("there is no certificate".into()))?;
        let digest = certificate
            .digest(MessageDigest::sha256())
            .map_err(failed)?;
        let found: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
        let reason = match &self.fingerprint {
            Some(expected) if *expected == found => None,
            Some(_) => Some("it differs from the saved fingerprint".to_owned()),
            None => match stream.ssl().verify_result() {
                X509VerifyResult::OK => None,
                problem => Some(problem.error_string().to_owned()),
            },
        };
        // Nothing was sent yet.
        match reason {
            None => Ok(stream),
            Some(reason) => Err(ClientError::Untrusted {
                server,
                reason,
                fingerprint: found,
            }),
        }
    }
}

#[derive(Debug, Clone)]
pub enum Target {
    /// Path of the Unix socket.
    Local(PathBuf),
    Remote(Box<Remote>),
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Local(path) => write!(f, "{}", path.display()),
            Self::Remote(remote) => write!(f, "{}", remote.url),
        }
    }
}

impl Target {
    pub fn remote(&self) -> Option<&Remote> {
        match self {
            Self::Local(_) => None,
            Self::Remote(remote) => Some(remote),
        }
    }

    pub(crate) async fn connect(&self) -> Result<Stream, ClientError> {
        match self {
            Self::Local(path) => match UnixStream::connect(path).await {
                Ok(stream) => Ok(Stream::Local(stream)),
                Err(reason) => Err(ClientError::Connect {
                    server: self.to_string(),
                    reason,
                }),
            },
            Self::Remote(remote) => Ok(Stream::Remote(Box::new(remote.connect().await?))),
        }
    }

    /// Says who this is.
    pub(crate) fn identify(&self, request: http::request::Builder) -> http::request::Builder {
        let remote = match self {
            Self::Local(_) => {
                return request
                    .header(http::header::HOST, "localhost")
                    .header(USER_HEADER, user());
            }
            Self::Remote(remote) => remote,
        };
        let request = request.header(http::header::HOST, remote.url.authority());
        match &remote.credential {
            Credential::Token(token) => {
                request.header(http::header::AUTHORIZATION, format!("Bearer {token}"))
            }
            // The same as a browser, which has to come from the panel's own pages.
            credential => {
                let request = request.header(http::header::ORIGIN, remote.url.to_string());
                match credential {
                    Credential::Session(secret) => {
                        request.header(http::header::COOKIE, format!("{COOKIE}{secret}"))
                    }
                    _ => request,
                }
            }
        }
    }
}

pub(crate) enum Stream {
    Local(UnixStream),
    Remote(Box<SslStream<TcpStream>>),
}

macro_rules! forward {
    ($stream:expr, $inner:ident => $call:expr) => {
        match $stream.get_mut() {
            Stream::Local(stream) => {
                let $inner = Pin::new(stream);
                $call
            }
            Stream::Remote(stream) => {
                let $inner = Pin::new(&mut **stream);
                $call
            }
        }
    };
}

impl AsyncRead for Stream {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        forward!(self, stream => stream.poll_read(cx, buffer))
    }
}

impl AsyncWrite for Stream {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        forward!(self, stream => stream.poll_write(cx, bytes))
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        forward!(self, stream => stream.poll_flush(cx))
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        forward!(self, stream => stream.poll_shutdown(cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_addresses() {
        let read = |text| Url::parse(text).map(|url| url.to_string());
        for (text, same) in [
            (
                "https://WAF.example.com:9443",
                "https://waf.example.com:9443",
            ),
            ("https://waf.example.com/", "https://waf.example.com"),
            ("https://waf.example.com:443", "https://waf.example.com"),
            ("https://203.0.113.5:9443", "https://203.0.113.5:9443"),
            ("https://[2001:db8:0::5]:9443", "https://[2001:db8::5]:9443"),
            ("https://[2001:db8::5]", "https://[2001:db8::5]"),
        ] {
            assert_eq!(read(text), Ok(same.into()));
        }
        for text in [
            "http://waf.example.com",
            "waf.example.com:9443",
            "https://",
            "https://a:0",
            "https://a:99999",
            "https://a/panel",
            "https://ana:secret@a",
            "https://a?b",
            "https://[x]",
        ] {
            assert!(read(text).is_err(), "{text}");
        }
    }

    #[test]
    fn reads_fingerprints_the_way_other_programs_show_them() {
        let url = || Url::parse("https://a").unwrap();
        let shown = ["AB"; 32].join(":");
        let remote = Remote::new(url(), Some(&shown)).unwrap();
        assert_eq!(remote.fingerprint(), Some("ab".repeat(32).as_str()));
        assert!(Remote::new(url(), Some("ab")).is_err());
        assert!(Remote::new(url(), Some(&"x".repeat(64))).is_err());
    }

    #[test]
    fn does_not_show_secrets() {
        let mut remote = Remote::new(Url::parse("https://a").unwrap(), None).unwrap();
        remote.credential = Credential::Session("secret".into());
        let shown = format!("{:?}", Target::Remote(Box::new(remote)));
        assert!(!shown.contains("secret"), "{shown}");
    }
}
