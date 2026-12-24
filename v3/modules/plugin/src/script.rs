//! A program as a script in Rhai, for a maker with no compiler: the same events
//! and the same words as a program in WebAssembly, with `hear(event)` and
//! `say(#{ ... })`. What it keeps between events is `this`.

use crate::run::{Guest, Said};
use rhai::module_resolvers::DummyModuleResolver;
use rhai::{AST, CallFnOptions, Dynamic, Engine, EvalAltResult, Map, Scope};

/// Work one event may take.
const STEPS: u64 = 20_000_000;
/// The longest text, and the most things in one list or map.
const TEXT: usize = 4 << 20;
const THINGS: usize = 200_000;

/// A script, loaded.
pub(crate) struct Script {
    engine: Engine,
    ast: AST,
    memory: Dynamic,
}

type Wrong = Box<EvalAltResult>;

impl Script {
    /// Loads the script `text`.
    pub(crate) fn new(text: &str, said: Said) -> Result<Self, String> {
        let mut e = Engine::new();
        e.set_module_resolver(DummyModuleResolver::new());
        e.disable_symbol("eval").disable_symbol("import");
        e.set_max_operations(STEPS).set_max_call_levels(48).set_max_expr_depths(128, 64).set_max_variables(1000).set_max_functions(2000).set_max_modules(0);
        e.set_max_string_size(TEXT).set_max_array_size(THINGS).set_max_map_size(THINGS);
        let log = said.clone();
        e.on_print(move |s| drop(log.put(serde_json::json!({ "do": "log", "text": s }).to_string())));
        e.on_debug(|_, _, _| ());
        e.register_fn("say", move |what: Map| -> Result<(), Wrong> {
            let v: serde_json::Value = rhai::serde::from_dynamic(&Dynamic::from_map(what))?;
            said.put(v.to_string()).map_err(Into::into)
        });
        e.register_fn("now", || i64::try_from(crate::run::now()).unwrap_or(i64::MAX));
        e.register_fn("random", |below: i64| -> Result<i64, Wrong> {
            let mut b = [0u8; 8];
            getrandom::fill(&mut b).map_err(|e| e.to_string())?;
            let r = i64::try_from(u64::from_le_bytes(b) >> 1).unwrap_or(0);
            Ok(if below > 0 { r % below } else { 0 })
        });
        e.register_fn("to_json", |what: Dynamic| -> Result<String, Wrong> {
            let v: serde_json::Value = rhai::serde::from_dynamic(&what)?;
            Ok(v.to_string())
        });
        e.register_fn("from_json", |text: &str| -> Result<Dynamic, Wrong> {
            let v: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
            rhai::serde::to_dynamic(v)
        });
        let ast = e.compile(text).map_err(|e| e.to_string())?;
        if !ast.iter_functions().any(|f| f.name == "hear" && f.params.len() == 1) {
            return Err("it has no `fn hear(event)`".into());
        }
        Ok(Self { engine: e, ast, memory: Dynamic::from_map(Map::new()) })
    }
}

impl Guest for Script {
    fn hear(&mut self, event: &str) -> Result<(), String> {
        let v: serde_json::Value = serde_json::from_str(event).map_err(|e| e.to_string())?;
        let v = rhai::serde::to_dynamic(v).map_err(|e| e.to_string())?;
        let how = CallFnOptions::new().eval_ast(true).bind_this_ptr(&mut self.memory);
        self.engine.call_fn_with_options::<Dynamic>(how, &mut Scope::new(), &self.ast, "hear", (v,)).map(drop).map_err(|e| match *e {
            EvalAltResult::ErrorTooManyOperations(_) => "it did more work over one event than a program may".into(),
            other => other.to_string(),
        })
    }
}
