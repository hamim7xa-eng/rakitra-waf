// SPDX-License-Identifier: AGPL-3.0-only
//! Connections to the providers that check who a visitor is.

use std::pin::Pin;
use std::time::Duration;

use bytes::Bytes;
use http::{Method, Request, StatusCode, Uri, header};
use http_body_util::{BodyExt, Full, Limited};
use hyper_util::rt::TokioIo;
use openssl::ssl::{SslConnector, SslMethod};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_openssl::SslStream;

/// Visitors are waiting for these.
const PATIENCE: Duration = Duration::from_secs(8);
const MAX_ANSWER: usize = 64 * 1024;

trait Stream: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Stream for T {}

async fn connect(host: &str, port: u16, tls: bool) -> Result<Box<dyn Stream>, String> {
    let stream = TcpStream::connect((host, port))
        .await
        .map_err(|error| format!("cannot connect: {error}"))?;
    if !tls {
        return Ok(Box::new(stream));
    }
    let failed = |error: openssl::error::ErrorStack| format!("TLS: {error}");
    let mut builder = SslConnector::builder(SslMethod::tls_client()).map_err(failed)?;
    // The OpenSSL in this binary does not know where the system keeps the authorities.
    if let Some(file) = rakitra_rules::system_authorities() {
        builder.set_ca_file(file).map_err(failed)?;
    }
    let ssl = builder.build().configure().map_err(failed)?;
    let ssl = ssl.into_ssl(host).map_err(failed)?;
    let mut stream = SslStream::new(ssl, stream).map_err(failed)?;
    let connected = Pin::new(&mut stream).connect().await;
    connected.map_err(|error| format!("TLS failed: {error}"))?;
    Ok(Box::new(stream))
}

/// Host and port of an address, and whether it needs TLS.
fn parts(url: &str, plain: &str, secure: &str, ports: (u16, u16)) -> Option<(bool, String, u16)> {
    let uri: Uri = url.parse().ok()?;
    let tls = match uri.scheme_str()? {
        scheme if scheme == secure => true,
        scheme if scheme == plain => false,
        _ => return None,
    };
    let authority = uri.authority()?;
    let host = authority.host().trim_matches(['[', ']']).to_owned();
    let port = uri
        .port_u16()
        .unwrap_or(if tls { ports.1 } else { ports.0 });
    // Without TLS, secrets would travel in the open to another computer.
    let local = matches!(host.as_str(), "127.0.0.1" | "localhost" | "::1");
    (!host.is_empty() && (tls || local)).then_some((tls, host, port))
}

/// Sends a request and returns the status and the answer. Redirects are not followed.
async fn send(
    method: Method,
    url: &str,
    form: Option<String>,
) -> Result<(StatusCode, Bytes), String> {
    let (tls, host, port) =
        parts(url, "http", "https", (80, 443)).ok_or("the address is not valid")?;
    let uri: Uri = url.parse().map_err(|_| "the address is not valid")?;
    let sending = async {
        let stream = connect(&host, port, tls).await?;
        let failed = |error: hyper::Error| format!("sending failed: {error}");
        let (mut sender, connection) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
            .await
            .map_err(failed)?;
        let authority = uri.authority().map_or("", |authority| authority.as_str());
        let mut request = Request::builder()
            .method(method)
            .uri(uri.path_and_query().map_or("/", |path| path.as_str()))
            .header(header::HOST, authority)
            .header(header::USER_AGENT, "rakitra-waf")
            .header(header::ACCEPT, "application/json")
            .header(header::CONNECTION, "close");
        if form.is_some() {
            request = request.header(header::CONTENT_TYPE, "application/x-www-form-urlencoded");
        }
        let request = request
            .body(Full::new(Bytes::from(form.unwrap_or_default())))
            .map_err(|_| "the address is not valid")?;
        let answering = async {
            let response = sender.send_request(request).await.map_err(failed)?;
            let status = response.status();
            let body = Limited::new(response.into_body(), MAX_ANSWER)
                .collect()
                .await
                .map_err(|error| format!("download failed: {error}"))?;
            Ok((status, body.to_bytes()))
        };
        let mut answering = std::pin::pin!(answering);
        tokio::select! {
            answer = &mut answering => answer,
            // It is over, but the answer may already be here.
            _ = connection => answering.await,
        }
    };
    timeout(PATIENCE, sending)
        .await
        .unwrap_or_else(|_| Err("the server did not answer".into()))
}

pub(crate) async fn get(url: &str) -> Result<(StatusCode, Bytes), String> {
    send(Method::GET, url, None).await
}

pub(crate) async fn post_form(
    url: &str,
    fields: &[(&str, &str)],
) -> Result<(StatusCode, Bytes), String> {
    let pairs: Vec<String> = fields
        .iter()
        .map(|(name, value)| format!("{}={}", encode(name), encode(value)))
        .collect();
    send(Method::POST, url, Some(pairs.join("&"))).await
}

/// Percent-encoding of everything that could be taken for something else.
pub(crate) fn encode(text: &str) -> String {
    text.bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}

/// Whether the LDAP server accepts the name and password.
pub(crate) async fn ldap_bind(url: &str, name: &str, password: &str) -> Result<bool, String> {
    let (tls, host, port) =
        parts(url, "ldap", "ldaps", (389, 636)).ok_or("invalid LDAP address")?;
    let Some(request) = rakitra_bot::ldap::bind_request(name, password) else {
        return Ok(false);
    };
    let binding = async {
        let mut stream = connect(&host, port, tls).await?;
        let failed = |error: std::io::Error| format!("LDAP: {error}");
        stream.write_all(&request).await.map_err(failed)?;
        let mut answer = Vec::new();
        let mut part = [0; 1024];
        loop {
            let read = stream.read(&mut part).await.map_err(failed)?;
            if read == 0 || answer.len() > MAX_ANSWER {
                return Err("LDAP: incomplete answer".into());
            }
            answer.extend_from_slice(&part[..read]);
            if let Some(accepted) = rakitra_bot::ldap::bind_succeeded(&answer) {
                return Ok(accepted);
            }
        }
    };
    timeout(PATIENCE, binding)
        .await
        .unwrap_or_else(|_| Err("the LDAP server did not answer".into()))
}
