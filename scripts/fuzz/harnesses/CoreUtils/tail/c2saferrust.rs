use std::ffi::OsStr;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::os::unix::io::FromRawFd;
use std::path::Path;

unsafe extern "C" {
    fn open(path: *const u8, flags: i32, ...) -> i32;
    fn read(fd: i32, buf: *mut u8, n: usize) -> isize;
    fn write(fd: i32, buf: *const u8, n: usize) -> isize;
    fn close(fd: i32) -> i32;
    fn dup2(a: i32, b: i32) -> i32;
    fn pipe(p: *mut i32) -> i32;
    fn fcntl(fd: i32, cmd: i32, ...) -> i32;
    fn mkdir(p: *const u8, m: u32) -> i32;
    fn chdir(p: *const u8) -> i32;
    fn mkfifo(p: *const u8, m: u32) -> i32;
    fn chmod(p: *const u8, m: u32) -> i32;
    fn setenv(n: *const u8, v: *const u8, o: i32) -> i32;
    fn unsetenv(n: *const u8) -> i32;
    fn getppid() -> i32;
    fn _exit(c: i32) -> !;
}

const O_RDONLY: i32 = 0;
const O_WRONLY: i32 = 1;
const O_CREAT: i32 = 0o100;
const O_TRUNC: i32 = 0o1000;
const O_APPEND: i32 = 0o2000;
const O_NONBLOCK: i32 = 0o4000;

struct R<'a> {
    d: &'a [u8],
    p: usize,
}
impl<'a> R<'a> {
    fn u8(&mut self) -> usize {
        if self.p < self.d.len() { self.p += 1; self.d[self.p - 1] as usize } else { 0 }
    }
    fn u16(&mut self) -> usize { let a = self.u8(); a | self.u8() << 8 }
    fn u32(&mut self) -> usize { let a = self.u16(); a | self.u16() << 16 }
    fn b(&mut self, n: usize) -> &'a [u8] {
        let n = n.min(self.d.len() - self.p);
        self.p += n;
        &self.d[self.p - n..self.p]
    }
}

fn cs(b: &[u8]) -> Vec<u8> { let mut v = b.to_vec(); v.push(0); v }
fn cz(b: &[u8]) -> &[u8] {
    match b.iter().position(|&c| c == 0) { Some(i) => &b[..i], None => b }
}
fn sub(p: &[u8], w: &[u8]) -> Vec<u8> {
    let mut v = Vec::new();
    for &c in p { if c == 1 { v.extend_from_slice(w) } else { v.push(c) } }
    v
}
fn rmr(p: &Path) {
    let m = match std::fs::symlink_metadata(p) { Ok(m) => m, Err(_) => return };
    if m.is_dir() {
        let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o700));
        if let Ok(rd) = std::fs::read_dir(p) {
            for e in rd.flatten() { rmr(&e.path()); }
        }
        let _ = std::fs::remove_dir(p);
    } else {
        let _ = std::fs::remove_file(p);
    }
}
fn wall(fd: i32, mut d: &[u8]) {
    while !d.is_empty() {
        let k = unsafe { write(fd, d.as_ptr(), d.len()) };
        if k <= 0 { break; }
        d = &d[k as usize..];
    }
}
fn mv(fd: i32, t: i32) { if fd != t { unsafe { dup2(fd, t); close(fd); } } }
fn blk(fd: i32) {
    unsafe { let f = fcntl(fd, 3); if f >= 0 { fcntl(fd, 4, f & !O_NONBLOCK); } }
}
fn bad(p: &[u8]) -> bool {
    if p.is_empty() || p[0] == b'/' { return true; }
    let mut real = false;
    for s in p.split(|&c| c == b'/') {
        if s == b".." { return true; }
        if !s.is_empty() && s != b"." { real = true; }
    }
    !real
}
fn mkparents(p: &[u8]) {
    for i in 1..p.len() {
        if p[i] == b'/' { let c = cs(&p[..i]); unsafe { mkdir(c.as_ptr(), 0o755); } }
    }
}
fn is_fifo1() -> bool {
    let f = std::mem::ManuallyDrop::new(unsafe { std::fs::File::from_raw_fd(1) });
    f.metadata().map(|m| m.file_type().is_fifo()).unwrap_or(false)
}

extern "C" fn fuzz_init(_argc: i32, argv: *mut *mut u8, _envp: *mut *mut u8) {
    let mut inp: Vec<u8> = Vec::new();
    let mut buf = vec![0u8; 65536];
    loop {
        let k = unsafe { read(0, buf.as_mut_ptr(), buf.len()) };
        if k <= 0 { break; }
        inp.extend_from_slice(&buf[..k as usize]);
    }
    let w: Vec<u8> = match std::env::var_os("CQ_WORK") {
        Some(v) => v.into_vec(),
        None => format!("/tmp/cqh.{}", unsafe { getppid() }).into_bytes(),
    };
    let mut win = w.clone();
    win.extend_from_slice(b".in");
    let mut wout = w.clone();
    wout.extend_from_slice(b".out");
    for p in [&w, &win, &wout] { rmr(Path::new(OsStr::from_bytes(p))); }
    let wc = cs(&w);
    if unsafe { mkdir(wc.as_ptr(), 0o755) != 0 || chdir(wc.as_ptr()) != 0 } {
        std::process::exit(0);
    }
    let mut r = R { d: &inp, p: 0 };
    let sin = r.u8() % 4;
    let mut sout = r.u8() % 7;
    let sidx = r.u8();
    let na = r.u8();
    let ne = r.u8();
    let nf = r.u8();

    let mut n = 0usize;
    for _ in 0..na {
        let l = r.u16();
        let s = cs(&sub(r.b(l), &w));
        if n < 47 {
            n += 1;
            unsafe { *argv.add(n) = s.leak().as_mut_ptr(); }
        }
    }
    unsafe { *argv.add(n + 1) = std::ptr::null_mut(); }

    let names: Vec<Vec<u8>> = std::env::vars_os().map(|(k, _)| k.into_vec()).collect();
    for k in &names {
        if k.as_slice() != b"PATH" { unsafe { unsetenv(cs(k).as_ptr()); } }
    }
    for _ in 0..ne {
        let l = r.u16();
        let s = sub(r.b(l), &w);
        let s = cz(&s);
        let (a, b) = match s.iter().position(|&c| c == b'=') {
            Some(i) => (&s[..i], &s[i + 1..]),
            None => (s, &s[s.len()..]),
        };
        unsafe { setenv(cs(a).as_ptr(), cs(b).as_ptr(), 1); }
    }

    let mut files: Vec<(Vec<u8>, u32, bool)> = Vec::new();
    for _ in 0..nf {
        let l = r.u16();
        let p = cz(r.b(l)).to_vec();
        let kind = r.u8() % 3;
        let mode = (r.u16() & 0o7777) as u32;
        let l = r.u32();
        let d = r.b(l);
        let ok = !bad(&p);
        if ok {
            mkparents(&p);
            let c = cs(&p);
            unsafe {
                if kind == 0 {
                    let fd = open(c.as_ptr(), O_WRONLY | O_CREAT | O_TRUNC | O_NONBLOCK, 0o600u32);
                    if fd >= 0 { wall(fd, d); close(fd); }
                } else if kind == 1 {
                    mkdir(c.as_ptr(), 0o700);
                } else {
                    mkfifo(c.as_ptr(), 0o600);
                }
            }
        }
        files.push((p, mode, ok));
    }
    for f in &files { if f.2 { unsafe { chmod(cs(&f.0).as_ptr(), f.1); } } }
    let sd = r.b(usize::MAX);

    if (sout == 5 || sout == 6) && (nf == 0 || !files[sidx % nf].2) { sout = 0; }
    let mut leave = false;
    let mut pp = [0i32; 2];
    let fd = unsafe {
        match sout {
            0 => { let c = cs(&wout); open(c.as_ptr(), O_WRONLY | O_CREAT | O_TRUNC | O_NONBLOCK, 0o644u32) }
            1 => {
                if is_fifo1() { leave = true; -1 }
                else if pipe(pp.as_mut_ptr()) == 0 { pp[1] } else { -1 }
            }
            2 => open(b"/dev/null\0".as_ptr(), O_WRONLY | O_NONBLOCK),
            3 => open(b"/dev/full\0".as_ptr(), O_WRONLY | O_NONBLOCK),
            4 => -1,
            _ => {
                let c = cs(&files[sidx % nf].0);
                open(c.as_ptr(), O_WRONLY | O_NONBLOCK | if sout == 6 { O_APPEND } else { 0 })
            }
        }
    };
    if !leave { if fd < 0 { unsafe { close(1); } } else { blk(fd); mv(fd, 1); } }

    let fd = unsafe {
        match sin {
            0 => {
                if pipe(pp.as_mut_ptr()) == 0 {
                    wall(pp[1], &sd[..sd.len().min(65536)]);
                    close(pp[1]);
                    pp[0]
                } else { -1 }
            }
            1 => {
                let c = cs(&win);
                let f = open(c.as_ptr(), O_WRONLY | O_CREAT | O_TRUNC, 0o644u32);
                if f >= 0 { wall(f, sd); close(f); }
                open(c.as_ptr(), O_RDONLY)
            }
            2 => open(b"/dev/null\0".as_ptr(), O_RDONLY),
            _ => -1,
        }
    };
    if fd < 0 { unsafe { close(0); } } else { mv(fd, 0); }
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_millis(900));
        unsafe { _exit(0) }
    });
}

#[used]
#[unsafe(link_section = ".init_array")]
static FUZZ_HARNESS_INIT: extern "C" fn(i32, *mut *mut u8, *mut *mut u8) = fuzz_init;
