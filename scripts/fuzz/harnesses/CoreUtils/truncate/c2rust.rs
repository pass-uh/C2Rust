#![allow(dead_code, clashing_extern_declarations)]
// Input: u8 stdin kind, u8 stdout kind, u8 stdout file, u8 append, u32le n + n stdin bytes,
// then records until end: u8 kind, u16le mode, u16le n + n name bytes, u32le m + m data bytes.
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

unsafe extern "C" {
    fn read(fd: i32, buf: *mut u8, n: usize) -> isize;
    fn write(fd: i32, buf: *const u8, n: usize) -> isize;
    fn open(path: *const u8, flags: i32, ...) -> i32;
    fn close(fd: i32) -> i32;
    fn dup2(a: i32, b: i32) -> i32;
    fn pipe(p: *mut i32) -> i32;
    fn mkdir(p: *const u8, m: u32) -> i32;
    fn rmdir(p: *const u8) -> i32;
    fn chdir(p: *const u8) -> i32;
    fn chmod(p: *const u8, m: u32) -> i32;
    fn mkfifo(p: *const u8, m: u32) -> i32;
    fn setenv(n: *const u8, v: *const u8, o: i32) -> i32;
    fn unsetenv(n: *const u8) -> i32;
    fn getppid() -> i32;
    fn exit(c: i32) -> !;
    static mut environ: *mut *mut u8;
}

const O_WRONLY: i32 = 1;
const O_CREAT: i32 = 0o100;
const O_TRUNC: i32 = 0o1000;
const O_APPEND: i32 = 0o2000;
const O_NONBLOCK: i32 = 0o4000;
const MAX_ARGS: usize = 48;
const PIPE_MAX: usize = 65536;

fn cs(b: &[u8]) -> Vec<u8> {
    let n = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    let mut v = b[..n].to_vec();
    v.push(0);
    v
}

fn cat(a: &[u8], b: &[u8]) -> Vec<u8> {
    [a, b].concat()
}

fn wr(fd: i32, mut d: &[u8]) {
    while !d.is_empty() {
        let r = unsafe { write(fd, d.as_ptr(), d.len()) };
        if r <= 0 {
            break;
        }
        d = &d[r as usize..];
    }
}

fn rmtree(p: &Path) {
    match std::fs::remove_file(p) {
        Ok(()) => return,
        Err(e) if e.raw_os_error() == Some(2) => return,
        Err(_) => {}
    }
    let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o700));
    if let Ok(rd) = std::fs::read_dir(p) {
        for e in rd.flatten() {
            rmtree(&e.path());
        }
    }
    let _ = std::fs::remove_dir(p);
}

fn safe(p: &[u8]) -> bool {
    if p.first() == Some(&b'/') {
        return false;
    }
    let mut real = false;
    for c in p.split(|&x| x == b'/') {
        if c == b".." {
            return false;
        }
        if !c.is_empty() && c != b"." {
            real = true;
        }
    }
    real
}

struct In<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> In<'a> {
    fn num(&mut self, n: usize) -> u64 {
        let mut v = 0u64;
        for k in 0..n {
            if self.i < self.b.len() {
                v |= (self.b[self.i] as u64) << (8 * k);
                self.i += 1;
            }
        }
        v
    }
    fn take(&mut self, n: u64) -> &'a [u8] {
        let a = std::cmp::min(n, (self.b.len() - self.i) as u64) as usize;
        let s = &self.b[self.i..self.i + a];
        self.i += a;
        s
    }
}

extern "C" fn fuzz_harness_init(argc: i32, argv: *mut *mut u8, _envp: *mut *mut u8) {
    unsafe {
        let mut inp: Vec<u8> = Vec::new();
        let mut buf = vec![0u8; 65536];
        loop {
            let r = read(0, buf.as_mut_ptr(), buf.len());
            if r <= 0 {
                break;
            }
            inp.extend_from_slice(&buf[..r as usize]);
        }
        let mut w: Vec<u8> = match std::env::var_os("CQ_WORK") {
            Some(v) => v.as_bytes().to_vec(),
            None => format!("/tmp/cqh.{}", getppid()).into_bytes(),
        };
        if w.is_empty() {
            exit(0);
        }
        if w[0] != b'/' {
            match std::env::current_dir() {
                Ok(c) => {
                    w = [c.as_os_str().as_bytes(), b"/", &w[..]].concat();
                }
                Err(_) => exit(0),
            }
        }
        let win = cat(&w, b".in");
        let wout = cat(&w, b".out");
        for p in [&w, &win, &wout] {
            rmtree(Path::new(OsStr::from_bytes(p)));
        }
        if mkdir(cs(&w).as_ptr(), 0o700) != 0 {
            exit(0);
        }
        if chdir(cs(&w).as_ptr()) != 0 {
            rmdir(cs(&w).as_ptr());
            exit(0);
        }
        let mut p = In { b: &inp, i: 0 };
        let sin = p.num(1) % 4;
        let sout = p.num(1) % 6;
        let sfile = p.num(1) as usize;
        let sapp = p.num(1) & 1;
        let n4 = p.num(4);
        let sdata = p.take(n4);
        let maxa = if argc > 1 { std::cmp::min(MAX_ARGS, (argc - 1) as usize) } else { 0 };
        let mut args: Vec<Vec<u8>> = Vec::new();
        let mut envs: Vec<Vec<u8>> = Vec::new();
        let mut files: Vec<(Vec<u8>, u32, bool)> = Vec::new();
        while p.i < p.b.len() {
            let kind = p.num(1) % 5;
            let mode = (p.num(2) & 0o7777) as u32;
            let nl = p.num(2);
            let name = p.take(nl);
            let dl = p.num(4);
            let data = p.take(dl);
            let s = cs(name);
            if kind == 0 {
                if args.len() < maxa {
                    args.push(s);
                }
            } else if kind == 1 {
                envs.push(s);
            } else {
                let ok = safe(&s[..s.len() - 1]);
                if ok {
                    for j in 1..s.len() - 1 {
                        if s[j] == b'/' {
                            mkdir(cs(&s[..j]).as_ptr(), 0o700);
                        }
                    }
                    if kind == 2 {
                        let fd = open(s.as_ptr(), O_WRONLY | O_CREAT | O_TRUNC | O_NONBLOCK, 0o600u32);
                        if fd >= 0 {
                            wr(fd, data);
                            close(fd);
                        }
                    } else if kind == 3 {
                        mkdir(s.as_ptr(), 0o700);
                    } else {
                        mkfifo(s.as_ptr(), 0o600);
                    }
                }
                files.push((s, mode, ok));
            }
        }
        for f in files.iter().rev() {
            if f.2 {
                chmod(f.0.as_ptr(), f.1);
            }
        }
        let mut i = 0usize;
        loop {
            let ep = environ;
            let e = *ep.add(i);
            if e.is_null() {
                break;
            }
            let s = std::ffi::CStr::from_ptr(e as *const std::ffi::c_char).to_bytes();
            match s.iter().position(|&c| c == b'=') {
                Some(q) if q > 0 && &s[..q] != b"PATH" => {
                    unsetenv(cs(&s[..q]).as_ptr());
                }
                _ => i += 1,
            }
        }
        for e in &envs {
            let s = &e[..e.len() - 1];
            let (n, v) = match s.iter().position(|&c| c == b'=') {
                Some(q) => (&s[..q], &s[q + 1..]),
                None => (s, &b""[..]),
            };
            setenv(cs(n).as_ptr(), cs(v).as_ptr(), 1);
        }
        let mut pp = [0i32; 2];
        let mut fd: i32 = -1;
        if sin == 0 {
            fd = open(b"/dev/null\0".as_ptr(), 0);
        } else if sin == 1 && pipe(pp.as_mut_ptr()) == 0 {
            wr(pp[1], &sdata[..std::cmp::min(sdata.len(), PIPE_MAX)]);
            close(pp[1]);
            fd = pp[0];
        } else if sin == 2 {
            let f = open(cs(&win).as_ptr(), O_WRONLY | O_CREAT | O_TRUNC, 0o600u32);
            if f >= 0 {
                wr(f, sdata);
                close(f);
            }
            fd = open(cs(&win).as_ptr(), 0);
        }
        if sin == 3 {
            close(0);
        } else if fd >= 0 && fd != 0 {
            dup2(fd, 0);
            close(fd);
        }
        let app = if sapp != 0 { O_APPEND } else { 0 };
        fd = -1;
        if sout == 0 {
            fd = open(b"/dev/null\0".as_ptr(), O_WRONLY);
        } else if sout == 1 {
            fd = open(cs(&wout).as_ptr(), O_WRONLY | O_CREAT | O_TRUNC | app, 0o644u32);
        } else if sout == 2 && pipe(pp.as_mut_ptr()) == 0 {
            fd = pp[1];
        } else if sout == 3 {
            fd = open(b"/dev/full\0".as_ptr(), O_WRONLY);
        } else if sout == 5 {
            if sfile < files.len() && files[sfile].2 {
                fd = open(files[sfile].0.as_ptr(), O_WRONLY | O_NONBLOCK | app);
            }
            if fd < 0 {
                fd = open(b"/dev/null\0".as_ptr(), O_WRONLY);
            }
        }
        if sout == 4 {
            close(1);
        } else if fd >= 0 && fd != 1 {
            dup2(fd, 1);
            close(fd);
        }
        if argc > 0 {
            let n = args.len();
            for (k, a) in args.into_iter().enumerate() {
                *argv.add(k + 1) = Box::leak(a.into_boxed_slice()).as_mut_ptr();
            }
            *argv.add(n + 1) = std::ptr::null_mut();
        }
    }
}

#[used]
#[unsafe(link_section = ".init_array")]
static FUZZ_HARNESS_INIT: extern "C" fn(i32, *mut *mut u8, *mut *mut u8) = fuzz_harness_init;
