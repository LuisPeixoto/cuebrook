//! The box where the code of a plugin runs. It has an input, an output, a clock and random numbers, and there is no other function to call.
//! The app never runs this in its own process: `cuebrook-cli plugin-host` does.

use std::io::{BufRead, Write};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use wasmi::{
    Caller, Engine, Error, Extern, ExternType, Func, Linker, Memory, Module, Store, StoreLimits, StoreLimitsBuilder,
    Val, ValType,
};

/// What a plugin can have in memory.
pub const MEMORY: usize = 512 << 20;
/// The table of its functions.
const TABLE: usize = 1 << 20;

const WASI: &str = "wasi_snapshot_preview1";
/// The answers of WASI, by their numbers.
const SUCCESS: i32 = 0;
const BAD_FILE: i32 = 8;
const FAULT: i32 = 21;
const BROKEN: i32 = 29;
const NOT_THERE: i32 = 52;
const NO_SEEK: i32 = 70;

/// The functions that do something. Any other answers that it is not here.
const OPEN: [&str; 14] = [
    "args_get",
    "args_sizes_get",
    "clock_time_get",
    "environ_get",
    "environ_sizes_get",
    "fd_close",
    "fd_fdstat_get",
    "fd_prestat_get",
    "fd_read",
    "fd_seek",
    "fd_write",
    "proc_exit",
    "random_get",
    "sched_yield",
];

struct Inside<'a> {
    input: Box<dyn BufRead + Send + 'a>,
    output: Box<dyn Write + Send + 'a>,
    limits: StoreLimits,
    start: Instant,
}

fn memory(caller: &Caller<'_, Inside<'_>>) -> Option<Memory> {
    caller.get_export("memory").and_then(Extern::into_memory)
}

fn at(place: i32) -> usize {
    usize::try_from(place.cast_unsigned()).unwrap_or(usize::MAX)
}

fn number(caller: &Caller<'_, Inside<'_>>, place: usize) -> Option<usize> {
    let mut bytes = [0; 4];
    memory(caller)?.read(caller, place, &mut bytes).ok()?;
    usize::try_from(u32::from_le_bytes(bytes)).ok()
}

fn put(caller: &mut Caller<'_, Inside<'_>>, place: i32, bytes: &[u8]) -> i32 {
    match memory(caller).map(|memory| memory.write(caller, at(place), bytes)) {
        Some(Ok(())) => SUCCESS,
        _ => FAULT,
    }
}

/// The stretches of memory that a reading or a writing is about.
fn stretches(caller: &Caller<'_, Inside<'_>>, list: i32, count: i32) -> Option<Vec<(usize, usize)>> {
    let count = usize::try_from(count).ok().filter(|count| *count <= 1_024)?;
    let size = memory(caller)?.data_size(caller);
    (0..count)
        .map(|one| {
            let place = at(list).checked_add(one * 8)?;
            let (from, length) = (number(caller, place)?, number(caller, place + 4)?);
            // It can only name its own memory, so nothing larger than it is ever set aside here.
            (from.checked_add(length)? <= size).then_some((from, length))
        })
        .collect()
}

fn write(mut caller: Caller<'_, Inside<'_>>, file: i32, list: i32, count: i32, written: i32) -> i32 {
    if !(1..=2).contains(&file) {
        return BAD_FILE;
    }
    let Some(places) = stretches(&caller, list, count) else { return FAULT };
    let mut total = 0_u32;
    for (from, length) in places {
        let mut bytes = vec![0; length];
        let Some(memory) = memory(&caller) else { return FAULT };
        if memory.read(&caller, from, &mut bytes).is_err() {
            return FAULT;
        }
        // What it says as an error is for who makes it, and the app does not listen to it.
        let said =
            if file == 1 { caller.data_mut().output.write_all(&bytes) } else { std::io::stderr().write_all(&bytes) };
        if said.is_err() {
            return BROKEN;
        }
        total = total.saturating_add(u32::try_from(length).unwrap_or(u32::MAX));
    }
    if file == 1 && caller.data_mut().output.flush().is_err() {
        return BROKEN;
    }
    put(&mut caller, written, &total.to_le_bytes())
}

fn read(mut caller: Caller<'_, Inside<'_>>, file: i32, list: i32, count: i32, got: i32) -> i32 {
    if file != 0 {
        return BAD_FILE;
    }
    let Some(places) = stretches(&caller, list, count) else { return FAULT };
    let Some((from, length)) = places.into_iter().find(|(_, length)| *length > 0) else {
        return put(&mut caller, got, &0_u32.to_le_bytes());
    };
    // What is there now is enough: who reads asks again.
    let bytes = match caller.data_mut().input.fill_buf() {
        Ok(bytes) => bytes[..bytes.len().min(length)].to_vec(),
        Err(_) => return BROKEN,
    };
    caller.data_mut().input.consume(bytes.len());
    let Some(memory) = memory(&caller) else { return FAULT };
    if memory.write(&mut caller, from, &bytes).is_err() {
        return FAULT;
    }
    put(&mut caller, got, &u32::try_from(bytes.len()).unwrap_or(u32::MAX).to_le_bytes())
}

/// The few functions that do something.
fn open_doors<'a>(linker: &mut Linker<Inside<'a>>) -> Result<(), Error> {
    type In<'b, 'a> = Caller<'b, Inside<'a>>;
    linker.func_wrap(WASI, "fd_write", |caller: In<'_, 'a>, file: i32, list: i32, count: i32, written: i32| {
        write(caller, file, list, count, written)
    })?;
    linker.func_wrap(WASI, "fd_read", |caller: In<'_, 'a>, file: i32, list: i32, count: i32, got: i32| {
        read(caller, file, list, count, got)
    })?;
    // No argument and no variable: two zeros.
    for name in ["args_sizes_get", "environ_sizes_get"] {
        linker.func_wrap(WASI, name, |mut caller: In<'_, 'a>, count: i32, size: i32| {
            let first = put(&mut caller, count, &[0; 4]);
            if first == SUCCESS { put(&mut caller, size, &[0; 4]) } else { first }
        })?;
    }
    for name in ["args_get", "environ_get"] {
        linker.func_wrap(WASI, name, |_: In<'_, 'a>, _: i32, _: i32| SUCCESS)?;
    }
    linker.func_wrap(WASI, "clock_time_get", |mut caller: In<'_, 'a>, clock: i32, _: i64, out: i32| {
        let time = if clock == 0 {
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default()
        } else {
            caller.data().start.elapsed()
        };
        let nanoseconds = u64::try_from(time.as_nanos()).unwrap_or(u64::MAX);
        put(&mut caller, out, &nanoseconds.to_le_bytes())
    })?;
    linker.func_wrap(WASI, "random_get", |mut caller: In<'_, 'a>, place: i32, length: i32| {
        let Some(memory) = memory(&caller) else { return FAULT };
        let length = at(length);
        if length > memory.data_size(&caller) {
            return FAULT;
        }
        let mut bytes = vec![0; length];
        if aws_lc_rs::rand::fill(&mut bytes).is_err() { BROKEN } else { put(&mut caller, place, &bytes) }
    })?;
    // The three lines that are there are of characters, and can be read or written. Everything else in the answer is zero.
    linker.func_wrap(WASI, "fd_fdstat_get", |mut caller: In<'_, 'a>, file: i32, out: i32| {
        if !(0..=2).contains(&file) {
            return BAD_FILE;
        }
        let mut answer = [0_u8; 24];
        answer[0] = 2;
        answer[8] = if file == 0 { 1 << 1 } else { 1 << 6 };
        put(&mut caller, out, &answer)
    })?;
    linker.func_wrap(WASI, "fd_prestat_get", |_: In<'_, 'a>, _: i32, _: i32| BAD_FILE)?;
    linker.func_wrap(WASI, "fd_seek", |_: In<'_, 'a>, _: i32, _: i64, _: i32, _: i32| NO_SEEK)?;
    linker.func_wrap(WASI, "fd_close", |_: In<'_, 'a>, _: i32| SUCCESS)?;
    linker.func_wrap(WASI, "sched_yield", |_: In<'_, 'a>| SUCCESS)?;
    linker
        .func_wrap(WASI, "proc_exit", |_: In<'_, 'a>, code: i32| -> Result<(), Error> { Err(Error::i32_exit(code)) })?;
    Ok(())
}

/// Runs a program until it ends. What it says goes to the output, line by line.
pub fn run<'a>(
    code: &[u8],
    memory: usize,
    input: impl BufRead + Send + 'a,
    output: impl Write + Send + 'a,
) -> Result<(), String> {
    let said = |error: Error| error.to_string().chars().take(300).collect::<String>();
    let engine = Engine::default();
    let module = Module::new(&engine, code).map_err(said)?;
    let limits =
        StoreLimitsBuilder::new().memory_size(memory).table_elements(TABLE).instances(1).memories(1).tables(8).build();
    let mut store =
        Store::new(&engine, Inside { input: Box::new(input), output: Box::new(output), limits, start: Instant::now() });
    store.limiter(|inside| &mut inside.limits);
    let mut linker = Linker::new(&engine);
    open_doors(&mut linker).map_err(said)?;
    for import in module.imports() {
        let (from, name) = (import.module(), import.name());
        if from == WASI && OPEN.contains(&name) {
            continue;
        }
        // The rest of WASI has the shape of a function that answers that there is no such thing: a program made with the common
        // tools names files and connections that it never uses.
        let ExternType::Func(shape) = import.ty() else {
            return Err(format!("it asks for {from}.{name}, that is not here"));
        };
        if from != WASI || shape.results() != [ValType::I32] {
            return Err(format!("it asks for {from}.{name}, that is not here"));
        }
        let closed = Func::new(&mut store, shape.clone(), |_, _, out| {
            out[0] = Val::I32(NOT_THERE);
            Ok(())
        });
        // The same name twice is the same closed door.
        linker.allow_shadowing(true);
        linker.define(from, name, closed).map_err(|error| error.to_string())?;
    }
    let instance = linker.instantiate_and_start(&mut store, &module).map_err(said)?;
    let start = instance
        .get_typed_func::<(), ()>(&store, "_start")
        .map_err(|_| "it has no _start: build it as a program, and not as a library".to_owned())?;
    match start.call(&mut store, ()) {
        Err(error) if error.i32_exit_status() != Some(0) => Err(said(error)),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_text(code: &str, input: &str) -> (Result<(), String>, String) {
        let mut out = Vec::new();
        let answer = run(&wat::parse_str(code).unwrap(), 4 << 20, input.as_bytes(), &mut out);
        (answer, String::from_utf8(out).unwrap())
    }

    /// Reads up to 64 bytes and writes them back.
    const ECHO: &str = r#"(module
        (import "wasi_snapshot_preview1" "fd_read" (func $read (param i32 i32 i32 i32) (result i32)))
        (import "wasi_snapshot_preview1" "fd_write" (func $write (param i32 i32 i32 i32) (result i32)))
        (memory (export "memory") 1)
        (func (export "_start")
            (i32.store (i32.const 0) (i32.const 100)) (i32.store (i32.const 4) (i32.const 64))
            (drop (call $read (i32.const 0) (i32.const 0) (i32.const 1) (i32.const 16)))
            (i32.store (i32.const 4) (i32.load (i32.const 16)))
            (drop (call $write (i32.const 1) (i32.const 0) (i32.const 1) (i32.const 20)))))"#;

    #[test]
    fn it_reads_and_writes_and_nothing_else() {
        assert_eq!(run_text(ECHO, "hello\n"), (Ok(()), "hello\n".into()));
    }

    /// A program that calls one function, and leaves with what it answered.
    fn calls(name: &str, shape: &str, arguments: &str) -> Result<(), String> {
        let code = format!(
            r#"(module (import "wasi_snapshot_preview1" "{name}" (func $f {shape}))
            (import "wasi_snapshot_preview1" "proc_exit" (func $exit (param i32)))
            (memory (export "memory") 1) (func (export "_start") (call $exit (call $f {arguments}))))"#
        );
        run_text(&code, "").0
    }

    #[test]
    fn every_other_door_is_closed() {
        let zeros = |count: usize| "(i32.const 0)".repeat(count);
        let open = "(param i32 i32 i32 i32 i32 i64 i64 i32 i32) (result i32)";
        let path = format!("{}(i64.const 0)(i64.const 0){}", zeros(5), zeros(2));
        for (name, shape, arguments) in [
            ("path_open", open, path.as_str()),
            ("sock_accept", "(param i32 i32 i32) (result i32)", &zeros(3)),
            ("path_unlink_file", "(param i32 i32 i32) (result i32)", &zeros(3)),
            ("poll_oneoff", "(param i32 i32 i32 i32) (result i32)", &zeros(4)),
        ] {
            assert!(calls(name, shape, arguments).unwrap_err().contains("52"), "{name}");
        }
        assert!(
            calls("fd_prestat_get", "(param i32 i32) (result i32)", "(i32.const 3)(i32.const 0)").is_err(),
            "there is no folder"
        );
        for (from, name) in [("env", "system"), ("wasi_snapshot_preview2", "x")] {
            let code = format!(r#"(module (import "{from}" "{name}" (func)) (func (export "_start")))"#);
            assert!(run_text(&code, "").0.unwrap_err().contains("not here"));
        }
    }

    #[test]
    fn hostile_code_ends_as_a_failure() {
        for (what, code) in [
            ("a trap", r#"(module (func (export "_start") unreachable))"#),
            ("no end of calls", r#"(module (func $f (export "_start") (call $f)))"#),
            ("no start", r#"(module (func (export "other")))"#),
            ("a memory too large", r#"(module (memory (export "memory") 200) (func (export "_start")))"#),
            (
                "a place out of its memory",
                r#"(module (import "wasi_snapshot_preview1" "fd_write" (func $write (param i32 i32 i32 i32) (result i32)))
                (memory (export "memory") 1) (func (export "_start")
                (i32.store (i32.const 0) (i32.const 0)) (i32.store (i32.const 4) (i32.const -1))
                (if (i32.ne (call $write (i32.const 1) (i32.const 0) (i32.const 1) (i32.const 20)) (i32.const 0)) (then unreachable))))"#,
            ),
        ] {
            let (answer, said) = run_text(code, "");
            assert!(answer.is_err() && said.is_empty(), "{what}");
        }
        // Growing the memory answers that it cannot, as in any computer that is full.
        let grow = r#"(module (memory (export "memory") 1) (func (export "_start")
            (if (i32.ne (memory.grow (i32.const 1000)) (i32.const -1)) (then unreachable))))"#;
        assert_eq!(run_text(grow, "").0, Ok(()));
        assert!(run(b"\0asm\x01\0\0\0\xff", MEMORY, &b""[..], Vec::new()).is_err(), "a module that is damaged");
    }
}
