// SPDX-License-Identifier: AGPL-3.0-only
//! Repeatable measurements of the engine, or of a proxy that runs it (G2, G3, G5, NF-09).

use std::collections::BTreeMap;
use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use rakitra_engine::{Action, Mode, Policy, Request};
use rakitra_rules::{Config, Snapshot};

use crate::wire;

/// The rules users start with, so that the result is about what they get.
fn policy(config: &Path) -> Result<Policy> {
    let snapshot = Snapshot::compile(&Config::load(config)?)?;
    let mut policy = snapshot
        .apps
        .into_iter()
        .next()
        .context("the configuration has no application")?
        .policy;
    policy.mode = Mode::Block;
    Ok(policy)
}

/// A request as it is on the wire.
struct Sample {
    method: String,
    target: Vec<u8>,
    headers: Vec<(String, Vec<u8>)>,
    body: Vec<u8>,
}

impl Sample {
    fn parse(raw: &[u8]) -> Option<Self> {
        let mut rest = raw;
        let mut line = || {
            let end = rest.iter().position(|byte| *byte == b'\n')?;
            let line = rest[..end].strip_suffix(b"\r").unwrap_or(&rest[..end]);
            rest = &rest[end + 1..];
            Some(line)
        };
        let first = line()?;
        let start = first.iter().position(|byte| *byte == b' ')?;
        let end = first.iter().rposition(|byte| *byte == b' ')?;
        let target = first.get(start + 1..end)?.to_vec();
        let mut headers = Vec::new();
        while let Some(line) = line()
            && !line.is_empty()
        {
            let colon = line.iter().position(|byte| *byte == b':')?;
            headers.push((
                String::from_utf8_lossy(&line[..colon]).into_owned(),
                line[colon + 1..].trim_ascii().to_vec(),
            ));
        }
        Some(Self {
            method: String::from_utf8_lossy(&first[..start]).into_owned(),
            target,
            headers,
            body: rest.to_vec(),
        })
    }

    fn evaluate(&self, policy: &Policy) -> Result<(Action, Vec<String>)> {
        let headers: Vec<_> = self
            .headers
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_slice()))
            .collect();
        let query = self.target.iter().position(|byte| *byte == b'?');
        let (path, query) = match query {
            Some(index) => (&self.target[..index], Some(&self.target[index + 1..])),
            None => (&self.target[..], None),
        };
        let verdict = policy.evaluate(&Request {
            method: &self.method,
            path,
            query,
            headers: &headers,
            body: &self.body,
            ..Request::default()
        })?;
        let rules = verdict
            .hits
            .iter()
            .map(|hit| format!("{} {}", hit.rule_id, hit.location))
            .collect();
        Ok((verdict.action, rules))
    }
}

impl Sample {
    /// The request for the application of the example, with the length its body really has.
    fn to_wire(&self) -> Vec<u8> {
        let mut raw = Vec::new();
        for part in [self.method.as_bytes(), b" ", &self.target, b" HTTP/1.1\r\n"] {
            raw.extend_from_slice(part);
        }
        raw.extend_from_slice(b"Host: shop.example.com\r\nConnection: close\r\n");
        for (name, value) in &self.headers {
            let replaced = ["host", "connection", "content-length", "transfer-encoding"];
            if replaced.contains(&name.to_ascii_lowercase().as_str()) {
                continue;
            }
            for part in [name.as_bytes(), b": ", value, b"\r\n"] {
                raw.extend_from_slice(part);
            }
        }
        if !self.body.is_empty() {
            raw.extend_from_slice(format!("Content-Length: {}\r\n", self.body.len()).as_bytes());
        }
        raw.extend_from_slice(b"\r\n");
        raw.extend_from_slice(&self.body);
        raw
    }

    /// Whether a running proxy blocks the request, and the status when that is unusual.
    fn send(&self, address: &str) -> Result<(Action, Vec<String>)> {
        Ok(match wire::send(address, &self.to_wire())? {
            Some(200) => (Action::Allow, Vec::new()),
            Some(403) => (Action::Block, vec!["status 403".into()]),
            // A visitor is refused as well when the inspection fails.
            Some(status) if status >= 500 => (Action::Block, vec![format!("status {status}")]),
            Some(status) => (Action::Allow, vec![format!("status {status}")]),
            None => (Action::Allow, vec!["no response".into()]),
        })
    }
}

/// Enough to keep the proxy busy, few enough that requests do not wait for each other.
const CONNECTIONS: usize = 8;

type Judged = (PathBuf, Option<(Action, Vec<String>)>);

fn judge(
    files: &[PathBuf],
    evaluate: &(impl Fn(&Sample) -> Result<(Action, Vec<String>)> + Sync),
) -> Result<Vec<Judged>> {
    let next = AtomicUsize::new(0);
    let work = || -> Result<Vec<Judged>> {
        let mut judged = Vec::new();
        while let Some(path) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
            let result = Sample::parse(&std::fs::read(path)?)
                .map(|sample| evaluate(&sample).with_context(|| path.display().to_string()))
                .transpose()?;
            judged.push((path.clone(), result));
        }
        Ok(judged)
    };
    let mut judged = Vec::new();
    thread::scope(|scope| -> Result<()> {
        let workers: Vec<_> = (0..CONNECTIONS).map(|_| scope.spawn(work)).collect();
        for worker in workers {
            let part = worker.join().map_err(|_| anyhow!("a worker panicked"))?;
            judged.extend(part?);
        }
        Ok(())
    })?;
    judged.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(judged)
}

#[derive(Default)]
struct Group {
    total: usize,
    blocked: usize,
    rules: BTreeMap<String, usize>,
    /// Attacks that got through, or harmless requests that did not.
    wrong: Vec<(PathBuf, String)>,
}

/// Whether rules may be improved with this sample. The others only measure, so that the result is
/// not about samples the rules were written for. The first folder name decides, `00` to `7f`.
fn is_for_tuning(directory: &Path, path: &Path) -> bool {
    path.strip_prefix(directory)
        .ok()
        .and_then(|path| path.components().next())
        .and_then(|first| u8::from_str_radix(first.as_os_str().to_str()?, 16).ok())
        .is_some_and(|number| number < 0x80)
}

/// Evaluates a data set of raw requests: `*.black` are attacks and `*.white` are not.
pub fn dataset(directory: &Path, config: &Path, through: Option<&str>, list: bool) -> Result<()> {
    let policy = policy(config)?;
    let mut files = Vec::new();
    collect(directory, &mut files)?;
    let (mut attacks, mut harmless) = (Group::default(), Group::default());
    // Blocked and all: attacks and harmless requests, for tuning and for measuring.
    let mut halves = [[(0usize, 0usize); 2]; 2];
    let mut unreadable = 0usize;
    let started = Instant::now();
    let judged = judge(&files, &|sample: &Sample| match through {
        Some(address) => sample.send(address),
        None => sample.evaluate(&policy),
    })?;
    for (path, result) in judged {
        let is_attack = path.extension().is_some_and(|kind| kind == "black");
        let Some((action, rules)) = result else {
            unreadable += 1;
            continue;
        };
        let group = if is_attack {
            &mut attacks
        } else {
            &mut harmless
        };
        group.total += 1;
        let blocked = action == Action::Block;
        if blocked {
            group.blocked += 1;
        }
        if blocked || through.is_some() {
            for rule in &rules {
                // Without the name of the parameter or header.
                let kind = rule.split(':').next().unwrap_or_default();
                *group.rules.entry(kind.to_owned()).or_default() += 1;
            }
        }
        let tuning = is_for_tuning(directory, &path);
        let half = &mut halves[usize::from(!tuning)][usize::from(!is_attack)];
        half.0 += usize::from(blocked);
        half.1 += 1;
        if blocked != is_attack && tuning {
            group.wrong.push((path, rules.join(", ")));
        }
    }
    if attacks.total == 0 || harmless.total == 0 {
        bail!("{} has no *.black or no *.white files", directory.display());
    }
    println!(
        "{} samples in {:.1?}, {unreadable} unreadable",
        attacks.total + harmless.total,
        started.elapsed()
    );
    for (name, group) in [("detection", &attacks), ("false positives", &harmless)] {
        println!("{name}: {}", share(group.blocked, group.total));
        for (rule, count) in &group.rules {
            println!("  {count:>6}  {rule}");
        }
    }
    for (name, [attacks, harmless]) in ["tuning half", "measuring half"].iter().zip(halves) {
        println!(
            "{name}: detection {}, false positives {}",
            share(attacks.0, attacks.1),
            share(harmless.0, harmless.1)
        );
    }
    if list {
        for (name, group) in [("missed", attacks), ("false positive", harmless)] {
            for (path, rules) in group.wrong {
                println!("{name}: {} [{rules}]", path.display());
            }
        }
    }
    Ok(())
}

#[allow(clippy::cast_precision_loss)]
fn share(part: usize, all: usize) -> String {
    format!(
        "{:.3}% ({part} of {all})",
        part as f64 * 100.0 / all.max(1) as f64
    )
}

fn collect(directory: &Path, files: &mut Vec<PathBuf>) -> Result<()> {
    let entries = std::fs::read_dir(directory)
        .with_context(|| format!("cannot read {}", directory.display()))?;
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            collect(&path, files)?;
        } else if path
            .extension()
            .is_some_and(|kind| kind == "white" || kind == "black")
        {
            files.push(path);
        }
    }
    Ok(())
}

const BROWSER: &str = "Host: shop.example.com\r\n\
    User-Agent: Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36\r\n\
    Accept: text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8\r\n\
    Accept-Language: en-US,en;q=0.9\r\n\
    Accept-Encoding: gzip, deflate, br\r\n\
    Referer: https://shop.example.com/category?page=2\r\n\
    Cookie: session=2f8a91c0de; theme=dark\r\n";

/// Measures the time one evaluation takes, on the processor this runs on.
pub fn bench(config: &Path) -> Result<()> {
    if cfg!(debug_assertions) {
        bail!("run with --release, or the result means nothing");
    }
    let mut policy = policy(config)?;
    policy.limits.time = Duration::from_secs(60);
    let json = format!(
        "[{}]",
        vec![r#"{"name":"Gayo coffee 250 g","price":85000,"note":"it's fresh"}"#; 150].join(",")
    );
    let form = format!("comment={}", "Great product, thank you! ".repeat(35_000));
    // Punctuation keeps every detector busy.
    let hostile = "' or <a b=${{(".repeat(70_000);
    let inner = json.replace('"', "\\\"");
    let nested = format!("[{}]", vec![format!("\"{inner}\""); 80].join(","));
    let samples = [
        (
            "small GET",
            format!("GET /products/7?color=red&page=2 HTTP/1.1\r\n{BROWSER}\r\n"),
        ),
        (
            "JSON, 10 KB",
            format!("POST /api HTTP/1.1\r\n{BROWSER}Content-Type: application/json\r\n\r\n{json}"),
        ),
        (
            "form, 1 MB",
            format!("POST / HTTP/1.1\r\n{BROWSER}\r\n{form}"),
        ),
        (
            "JSON in JSON, 0.9 MB",
            format!(
                "POST /api HTTP/1.1\r\n{BROWSER}Content-Type: application/json\r\n\r\n{nested}"
            ),
        ),
        (
            "hostile text, 1 MB",
            format!("POST / HTTP/1.1\r\n{BROWSER}Content-Type: text/x\r\n\r\n{hostile}"),
        ),
    ];
    for (name, raw) in samples {
        let sample = Sample::parse(raw.as_bytes()).context("invalid sample")?;
        // Compiles patterns and fills caches first.
        for _ in 0..3 {
            sample.evaluate(&policy)?;
        }
        let mut times = Vec::new();
        let started = Instant::now();
        while times.len() < 100_000 && started.elapsed() < Duration::from_secs(3) {
            let start = Instant::now();
            black_box(sample.evaluate(&policy)?);
            times.push(start.elapsed());
        }
        times.sort_unstable();
        let count = u32::try_from(times.len())?;
        let mean = times.iter().sum::<Duration>() / count;
        let p99 = times[times.len() * 99 / 100];
        println!("{name:<21} mean {mean:>10.1?}  p99 {p99:>10.1?}  ({count} runs)");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_raw_requests() {
        let raw = b"POST /a b?q=1 HTTP/1.1\r\nHost: x\r\nX-Y:  z \r\n\r\nbody\r\n";
        let sample = Sample::parse(raw).unwrap();
        assert_eq!(sample.method, "POST");
        assert_eq!(sample.target, b"/a b?q=1");
        assert_eq!(sample.headers[1], ("X-Y".into(), b"z".to_vec()));
        assert_eq!(sample.body, b"body\r\n");
        assert!(Sample::parse(b"nothing").is_none());
    }

    #[test]
    fn the_example_configuration_tells_attacks_apart() {
        let config = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/rakitra-waf.yaml");
        let policy = policy(&config).unwrap();
        let action = |target: &str| {
            let raw = format!("GET {target} HTTP/1.1\r\n{BROWSER}\r\n");
            let sample = Sample::parse(raw.as_bytes()).unwrap();
            sample.evaluate(&policy).unwrap().0
        };
        assert_eq!(action("/products?id=7&q=it's+nice"), Action::Allow);
        for attack in [
            "/?id=1'+or+'1'='1",
            "/?q=<script>alert(1)</script>",
            "/?file=../../etc/passwd",
            "/?x=;cat+/etc/passwd",
            "/?url=http://169.254.169.254/",
            "/?u=*)(uid=*))(|(uid=*",
            "/?x=a%0d%0aSet-Cookie:b=c",
            "/uploads/c99.php",
        ] {
            assert_eq!(action(attack), Action::Block, "{attack}");
        }
    }
}
