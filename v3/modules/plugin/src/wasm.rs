//! A program in WebAssembly. It is given one function to say something with and
//! two that tell it the time and random bytes; it has no WASI, so no file, no
//! clock of its own and no network.
//!
//! ```text
//! it brings   memory
//!             alloc(size: i32) -> i32     room for `size` bytes, where the next event is put
//!             hear(at: i32, size: i32)    an event, as JSON
//! it may use  333.say(at: i32, size: i32) says something, as JSON
//!             333.now() -> i64            seconds since 1970
//!             333.random(at: i32, size: i32)
//! ```

use crate::run::{Guest, Said};
use wasmi::{Caller, Config, Engine, Error, Extern, Instance, Linker, Memory, Module, Store, StoreLimits, StoreLimitsBuilder};

/// Work one event may take: some seconds of this interpreter.
const FUEL: u64 = 3_000_000_000;
/// Elements a table may have.
const TABLE: usize = 1_000_000;

struct Inside {
    said: Said,
    limits: StoreLimits,
}

/// A program in WebAssembly, loaded.
pub(crate) struct Wasm {
    store: Store<Inside>,
    instance: Instance,
    memory: Memory,
}

fn wrong(e: &Error) -> String {
    let text = e.to_string();
    if text.contains("fuel") { "it did more work over one event than a program may".into() } else { text }
}

fn memory_of(c: &Caller<'_, Inside>) -> Result<Memory, Error> {
    c.get_export("memory").and_then(Extern::into_memory).ok_or_else(|| Error::new("it has no `memory`"))
}

/// The `size` bytes at `at` of the program's memory, as it says them.
fn span(at: i32, size: i32) -> (usize, usize) {
    (usize::try_from(at.cast_unsigned()).unwrap_or(usize::MAX), usize::try_from(size.cast_unsigned()).unwrap_or(usize::MAX))
}

fn linker(engine: &Engine) -> Result<Linker<Inside>, Error> {
    let mut l = Linker::new(engine);
    l.func_wrap("333", "say", |c: Caller<'_, Inside>, at: i32, size: i32| -> Result<(), Error> {
        let (at, size) = span(at, size);
        let bytes = memory_of(&c)?.data(&c).get(at..at.saturating_add(size)).ok_or_else(|| Error::new("`say` outside its memory"))?;
        let text = std::str::from_utf8(bytes).map_err(|_| Error::new("`say` of something that is not UTF-8"))?;
        c.data().said.put(text.to_string()).map_err(Error::new)
    })?;
    l.func_wrap("333", "now", || i64::try_from(crate::run::now()).unwrap_or(i64::MAX))?;
    l.func_wrap("333", "random", |mut c: Caller<'_, Inside>, at: i32, size: i32| -> Result<(), Error> {
        let (at, size) = span(at, size);
        let memory = memory_of(&c)?;
        let room = memory.data_mut(&mut c).get_mut(at..at.saturating_add(size.min(1 << 16))).ok_or_else(|| Error::new("`random` outside its memory"))?;
        getrandom::fill(room).map_err(|e| Error::new(e.to_string()))
    })?;
    Ok(l)
}

impl Wasm {
    /// Loads `bytes` (`.wasm`, or the text of `.wat`) with at most `memory` MB.
    pub(crate) fn new(bytes: &[u8], memory: u32, said: Said) -> Result<Self, String> {
        let mut config = Config::default();
        config.consume_fuel(true).set_max_recursion_depth(1000);
        let engine = Engine::new(&config);
        let module = Module::new(&engine, bytes).map_err(|e| wrong(&e))?;
        let most = usize::try_from(memory).unwrap_or(usize::MAX).saturating_mul(1 << 20);
        let limits = StoreLimitsBuilder::new().memory_size(most).table_elements(TABLE).instances(1).tables(16).memories(1).build();
        let mut store = Store::new(&engine, Inside { said, limits });
        store.limiter(|i| &mut i.limits);
        store.set_fuel(FUEL).map_err(|e| wrong(&e))?;
        let instance = linker(&engine)
            .and_then(|l| l.instantiate_and_start(&mut store, &module))
            .map_err(|e| format!("{} (a program may import only `say`, `now` and `random` from \"333\", and has no WASI)", wrong(&e)))?;
        let memory = instance.get_memory(&store, "memory").ok_or("it exports no `memory`")?;
        instance.get_typed_func::<i32, i32>(&store, "alloc").map_err(|_| "it exports no `alloc(size: i32) -> i32`")?;
        instance.get_typed_func::<(i32, i32), ()>(&store, "hear").map_err(|_| "it exports no `hear(at: i32, size: i32)`")?;
        Ok(Self { store, instance, memory })
    }
}

impl Guest for Wasm {
    fn hear(&mut self, event: &str) -> Result<(), String> {
        let step = |e: Error| wrong(&e);
        self.store.set_fuel(FUEL).map_err(step)?;
        let size = i32::try_from(event.len()).map_err(|_| "an event is too large".to_string())?;
        let alloc = self.instance.get_typed_func::<i32, i32>(&self.store, "alloc").map_err(step)?;
        let at = alloc.call(&mut self.store, size).map_err(step)?;
        let (from, len) = span(at, size);
        self.memory
            .data_mut(&mut self.store)
            .get_mut(from..from.saturating_add(len))
            .ok_or("`alloc` gave room outside its memory")?
            .copy_from_slice(event.as_bytes());
        let hear = self.instance.get_typed_func::<(i32, i32), ()>(&self.store, "hear").map_err(step)?;
        hear.call(&mut self.store, (at, size)).map_err(step)
    }
}
