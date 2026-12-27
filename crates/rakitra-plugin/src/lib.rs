// SPDX-License-Identifier: AGPL-3.0-only
//! Rule plugins in WebAssembly (DT-17).
//!
//! A plugin is a module without imports, so it cannot reach files, the network or the clock. For
//! each request it gets a new instance with its own memory, which nothing can leak into the next.
//!
//! It exports:
//!
//! - `memory`
//! - `rk_alloc(length: i32) -> i32`: the address of `length` free bytes
//! - `rk_inspect(address: i32, length: i32) -> i32`: 1 when the request matches, otherwise 0
//!
//! The bytes are JSON: `{"method","path","query","headers":[["name","value"]],"body","client_ip",
//! "country","settings"}`. Text that is not UTF-8 is replaced, not refused.

use rakitra_engine::{Detector, Inspection, Location, Match, Source};
use serde::Serialize;
use wasmtime::{Config, Engine, Linker, Module, Store, StoreLimits, StoreLimitsBuilder};

#[derive(Debug, thiserror::Error)]
pub enum PluginError {
    #[error("the module cannot be read: {0}")]
    Module(String),
    #[error("the module must export memory, rk_alloc and rk_inspect, and import nothing")]
    Interface,
}

/// What one request may use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub memory_bytes: usize,
    /// Instructions, roughly. A plugin that needs more is stopped.
    pub fuel: u64,
}

pub struct Plugin {
    engine: Engine,
    module: Module,
    limits: Limits,
    settings: serde_json::Value,
}

#[derive(Serialize)]
struct Input<'a> {
    method: &'a str,
    path: std::borrow::Cow<'a, str>,
    query: Option<std::borrow::Cow<'a, str>>,
    headers: Vec<(&'a str, std::borrow::Cow<'a, str>)>,
    body: std::borrow::Cow<'a, str>,
    client_ip: Option<String>,
    country: Option<&'a str>,
    settings: &'a serde_json::Value,
}

struct Host {
    limits: StoreLimits,
}

impl Plugin {
    /// `bytes` is a `.wasm` module or its text form. Compiling takes a moment, so it happens
    /// when the configuration is loaded and not for each request.
    pub fn load(
        bytes: &[u8],
        limits: Limits,
        settings: serde_json::Value,
    ) -> Result<Self, PluginError> {
        let broken = |error: wasmtime::Error| PluginError::Module(error.to_string());
        let mut config = Config::new();
        config.consume_fuel(true);
        let engine = Engine::new(&config).map_err(broken)?;
        let module = Module::new(&engine, bytes).map_err(broken)?;
        let exported = |name: &str| module.get_export(name).is_some();
        if module.imports().next().is_some()
            || !["memory", "rk_alloc", "rk_inspect"]
                .into_iter()
                .all(exported)
        {
            return Err(PluginError::Interface);
        }
        Ok(Self {
            engine,
            module,
            limits,
            settings,
        })
    }

    /// Whether the plugin says that this matches.
    fn run(&self, input: &[u8]) -> Result<bool, String> {
        let broken = |error: wasmtime::Error| error.to_string();
        let limits = StoreLimitsBuilder::new()
            .memory_size(self.limits.memory_bytes)
            .instances(1)
            .memories(1)
            .build();
        let mut store = Store::new(&self.engine, Host { limits });
        store.limiter(|host| &mut host.limits);
        store.set_fuel(self.limits.fuel).map_err(broken)?;
        let instance = Linker::new(&self.engine)
            .instantiate(&mut store, &self.module)
            .map_err(broken)?;
        let memory = instance
            .get_memory(&mut store, "memory")
            .ok_or("memory is missing")?;
        let alloc = instance
            .get_typed_func::<i32, i32>(&mut store, "rk_alloc")
            .map_err(broken)?;
        let inspect = instance
            .get_typed_func::<(i32, i32), i32>(&mut store, "rk_inspect")
            .map_err(broken)?;
        let length = i32::try_from(input.len()).map_err(|_| "the request is too large")?;
        let address = alloc.call(&mut store, length).map_err(broken)?;
        let start = usize::try_from(address).map_err(|_| "invalid address")?;
        memory
            .write(&mut store, start, input)
            .map_err(|error| error.to_string())?;
        let answer = inspect
            .call(&mut store, (address, length))
            .map_err(broken)?;
        Ok(answer != 0)
    }
}

impl Detector for Plugin {
    /// A plugin that fails or uses too much is an error, so `on_engine_error` decides.
    fn inspect(&self, inspection: &Inspection<'_>) -> Result<Option<Match>, String> {
        let request = inspection.request;
        let text = String::from_utf8_lossy;
        let input = Input {
            method: request.method,
            path: text(request.path),
            query: request.query.map(text),
            headers: request
                .headers
                .iter()
                .map(|(name, value)| (*name, text(value)))
                .collect(),
            body: text(request.body),
            client_ip: request.client.ip.map(|ip| ip.to_canonical().to_string()),
            country: request.client.country,
            settings: &self.settings,
        };
        let input = serde_json::to_vec(&input).map_err(|error| error.to_string())?;
        Ok(self.run(&input)?.then(|| Match {
            location: Location::new(Source::Request, ""),
        }))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const LIMITS: Limits = Limits {
        memory_bytes: 1 << 20,
        fuel: 100_000,
    };

    fn module(inspect: &str) -> String {
        format!(
            "(module (memory (export \"memory\") 1)
               (func (export \"rk_alloc\") (param i32) (result i32) (i32.const 0))
               (func (export \"rk_inspect\") (param i32 i32) (result i32) {inspect}))"
        )
    }

    fn run(inspect: &str) -> Result<bool, String> {
        let plugin = Plugin::load(module(inspect).as_bytes(), LIMITS, serde_json::Value::Null);
        plugin.unwrap().run(b"{}")
    }

    #[test]
    fn a_plugin_that_never_ends_is_stopped() {
        assert_eq!(run("(i32.const 1)"), Ok(true));
        assert!(run("(loop $again (br $again)) (i32.const 0)").is_err());
    }

    #[test]
    fn memory_stops_at_the_limit() {
        // 15 more pages of 64 KiB fit in a megabyte, one more does not.
        let grow =
            |pages: u32| format!("(i32.eq (memory.grow (i32.const {pages})) (i32.const -1))");
        assert_eq!(run(&grow(15)), Ok(false));
        assert_eq!(run(&grow(16)), Ok(true));
    }

    #[test]
    fn nothing_of_the_server_can_be_imported() {
        let asking = "(module (import \"wasi_snapshot_preview1\" \"fd_write\" (func))
            (memory (export \"memory\") 1)
            (func (export \"rk_alloc\") (param i32) (result i32) (i32.const 0))
            (func (export \"rk_inspect\") (param i32 i32) (result i32) (i32.const 0)))";
        let loaded = Plugin::load(asking.as_bytes(), LIMITS, serde_json::Value::Null);
        assert!(matches!(loaded, Err(PluginError::Interface)));
    }
}
