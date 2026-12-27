// SPDX-License-Identifier: AGPL-3.0-only
//! Standard mode with real processes: what happens to nodes when the control plane is away, and
//! who may take its configuration.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};

use crate::harness::{
    BINARY, TRAVERSAL_RULE, Upstream, connect, eventually, exchange, free_addresses,
    temporary_directory,
};

/// One server. Stopped when dropped.
struct Server(Child, PathBuf);

impl Server {
    fn start(folder: &Path, name: &str) -> Self {
        let log = folder.join(format!("{name}.log"));
        let out = File::options()
            .create(true)
            .append(true)
            .open(&log)
            .unwrap();
        let child = Command::new(BINARY)
            .args(["run", "--config"])
            .arg(folder.join(format!("{name}.yaml")))
            .stdout(out.try_clone().unwrap())
            .stderr(out)
            .spawn()
            .unwrap();
        Self(child, log)
    }

    fn logs(&self) -> String {
        std::fs::read_to_string(&self.1).unwrap_or_default()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn cluster(arguments: &[&str], folder: &Path) {
    let output = Command::new(BINARY)
        .arg("cluster")
        .args(arguments)
        .arg("--dir")
        .arg(folder)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
}

fn status(proxy: std::net::SocketAddr, host: &str, target: &str) -> String {
    let request = format!("GET {target} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n");
    if std::net::TcpStream::connect(proxy).is_err() {
        return String::new();
    }
    let answer = exchange(connect(proxy), request.as_bytes());
    answer.split(' ').nth(1).unwrap_or_default().to_owned()
}

#[test]
fn nodes_keep_serving_without_the_control_plane_and_catch_up() {
    let folder = temporary_directory();
    let certificates = folder.join("cluster");
    cluster(&["init", "--host", "127.0.0.1"], &certificates);
    for name in ["web1", "web2"] {
        cluster(&["add-node", name], &certificates);
    }
    let upstream = Upstream::start("one");
    let [
        link,
        proxy,
        stranger,
        unused_a,
        unused_b,
        unused_c,
        unused_d,
    ] = free_addresses();

    let write =
        |name: &str, listen: std::net::SocketAddr, panel: std::net::SocketAddr, rest: &str| {
            let text = format!(
                "version: 1
proxy: {{listen: ['{listen}']}}
admin: {{socket: '{folder}/{name}.sock', listen: '{panel}'}}
storage: {{path: '{folder}/{name}-data/waf.db'}}
{rest}",
                folder = folder.display()
            );
            std::fs::write(folder.join(format!("{name}.yaml")), text).unwrap();
        };
    let role = |name: &str, extra: &str| {
        let at = certificates.display();
        format!(
            "cluster: {{ca_file: '{at}/ca.crt', certificate_file: '{at}/{name}.crt', \
             key_file: '{at}/{name}.key', {extra}}}\n"
        )
    };
    let apps = |hosts: &[&str]| {
        let mut text = String::from("apps:\n");
        for host in hosts {
            text.push_str(&format!(
                "- {{name: {host}, domains: [{host}.test], upstreams: ['{}'], mode: block}}\n",
                upstream.address
            ));
        }
        text + TRAVERSAL_RULE + "\n"
    };
    let controller = |hosts: &[&str]| {
        let extra = format!("role: controller, listen: '{link}', nodes: [web1]");
        let text = role("server", &extra) + &apps(hosts);
        write("controller", unused_a, unused_b, &text);
    };
    controller(&["shop"]);
    let follow = format!("role: node, controller: 'https://{link}', interval_seconds: 1");
    write("web1", proxy, unused_c, &role("web1", &follow));
    write("web2", stranger, unused_d, &role("web2", &follow));

    // A node starts while the control plane is down, and has nothing yet.
    let node = Server::start(&folder, "web1");
    assert!(
        eventually(|| status(proxy, "shop.test", "/") == "421"),
        "{}",
        node.logs()
    );

    let control = Server::start(&folder, "controller");
    assert!(
        eventually(|| status(proxy, "shop.test", "/") == "200"),
        "{}\n{}",
        node.logs(),
        control.logs()
    );
    assert_eq!(status(proxy, "shop.test", "/a/../../etc/passwd"), "403");

    // A certificate of the cluster is not enough: the name has to be listed.
    let other = Server::start(&folder, "web2");
    assert!(
        eventually(|| other.logs().contains("this node is not registered")),
        "{}",
        other.logs()
    );
    assert_eq!(status(stranger, "shop.test", "/"), "421");
    drop(other);

    // The control plane dies: the node keeps serving, also after a restart of its own.
    drop(control);
    assert_eq!(status(proxy, "shop.test", "/"), "200");
    drop(node);
    let node = Server::start(&folder, "web1");
    assert!(
        eventually(|| status(proxy, "shop.test", "/") == "200"),
        "{}",
        node.logs()
    );
    assert_eq!(status(proxy, "shop.test", "/a/../../etc/passwd"), "403");

    // It takes what changed while it could not ask.
    controller(&["shop", "blog"]);
    let control = Server::start(&folder, "controller");
    assert!(
        eventually(|| status(proxy, "blog.test", "/") == "200"),
        "{}\n{}",
        node.logs(),
        control.logs()
    );

    drop((node, control));
    std::fs::remove_dir_all(&folder).unwrap();
}
