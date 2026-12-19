// Fuzzing harness for split: builds one run from the input on stdin, before main.
use std::ffi::{CStr, OsStr};
use std::os::unix::ffi::OsStrExt;

unsafe extern "C" {
    fn open(path: *const u8, flags: i32, ...) -> i32;
    fn close(fd: i32) -> i32;
    fn read(fd: i32, buf: *mut u8, n: usize) -> isize;
    fn write(fd: i32, buf: *const u8, n: usize) -> isize;
    fn dup2(a: i32, b: i32) -> i32;
    fn pipe(p: *mut i32) -> i32;
    fn fork() -> i32;
    fn mkdir(p: *const u8, m: u32) -> i32;
    fn chdir(p: *const u8) -> i32;
    fn unlink(p: *const u8) -> i32;
    fn rmdir(p: *const u8) -> i32;
    fn chmod(p: *const u8, m: u32) -> i32;
    fn mkfifo(p: *const u8, m: u32) -> i32;
    fn getenv(n: *const u8) -> *const u8;
    fn setenv(n: *const u8, v: *const u8, o: i32) -> i32;
    fn clearenv() -> i32;
    fn getppid() -> i32;
    fn usleep(us: u32) -> i32;
    fn _exit(c: i32) -> !;
    fn pthread_create(t: *mut usize, a: *const u8, f: extern "C" fn(*mut u8) -> *mut u8, arg: *mut u8) -> i32;
}

const O_RDONLY: i32 = 0;
const O_WRONLY: i32 = 1;
const O_CREAT: i32 = 0o100;
const O_TRUNC: i32 = 0o1000;
const O_APPEND: i32 = 0o2000;
const O_NONBLOCK: i32 = 0o4000;
const MAX_ARGS: usize = 48; // argv has room for 48 arguments

struct In {
    d: Vec<u8>,
    p: usize,
}

impl In {
    // little-endian number; bytes past the end of the input read as 0
    fn num(&mut self, n: usize) -> u64 {
        let mut v = 0u64;
        for k in 0..n {
            if self.p < self.d.len() {
                v |= (self.d[self.p] as u64) << (8 * k);
            }
            self.p += 1;
        }
        v
    }
    // byte string of length n, cut to what is left of the input
    fn bytes(&mut self, n: u64) -> Vec<u8> {
        let s = self.p.min(self.d.len());
        let n = n.min((self.d.len() - s) as u64) as usize;
        self.p += n;
        self.d[s..s + n].to_vec()
    }
}

fn cz(b: &[u8]) -> Vec<u8> {
    let mut v = b.to_vec();
    v.push(0);
    v
}

fn trunc(b: &[u8]) -> Vec<u8> {
    b.split(|&c| c == 0).next().unwrap_or(&[]).to_vec()
}

fn wall(fd: i32, mut b: &[u8]) {
    while !b.is_empty() {
        let r = unsafe { write(fd, b.as_ptr(), b.len()) };
        if r <= 0 {
            break;
        }
        b = &b[r as usize..];
    }
}

fn mv(fd: i32, t: i32) {
    unsafe {
        if fd < 0 {
            close(t);
        } else if fd != t {
            dup2(fd, t);
            close(fd);
        }
    }
}

// a file of the call is made only if relative, without "..", and not the folder itself
fn okp(p: &[u8]) -> bool {
    if p.first() == Some(&b'/') {
        return false;
    }
    let mut real = false;
    for c in p.split(|&b| b == b'/') {
        if c == b".." {
            return false;
        }
        if !c.is_empty() && c != b"." {
            real = true;
        }
    }
    real
}

fn rm_rf(p: &[u8]) {
    let c = cz(p);
    unsafe {
        if unlink(c.as_ptr()) == 0 {
            return;
        }
        chmod(c.as_ptr(), 0o700);
    }
    if let Ok(rd) = std::fs::read_dir(OsStr::from_bytes(p)) {
        for e in rd.flatten() {
            let mut q = p.to_vec();
            q.push(b'/');
            q.extend_from_slice(e.file_name().as_bytes());
            rm_rf(&q);
        }
    }
    unsafe {
        rmdir(c.as_ptr());
    }
}

extern "C" fn watchdog(_a: *mut u8) -> *mut u8 {
    unsafe {
        usleep(900000);
        _exit(0)
    }
}

extern "C" fn init(_argc: i32, argv: *mut *mut u8, _envp: *mut *mut u8) {
    unsafe {
        let mut d = vec![0u8; 65536];
        let mut len = 0usize;
        loop {
            if len == d.len() {
                d.resize(len * 2, 0);
            }
            let r = read(0, d.as_mut_ptr().add(len), d.len() - len);
            if r <= 0 {
                break;
            }
            len += r as usize;
        }
        d.truncate(len);
        let mut i = In { d, p: 0 };
        let sk = i.num(1) % 4;
        let ok = i.num(1) % 6;
        let of = i.num(1);
        let oa = i.num(1) != 0;
        let na = i.num(1);
        let mut args: Vec<Vec<u8>> = Vec::new();
        for _ in 0..na {
            let l = i.num(2);
            let a = i.bytes(l);
            if args.len() < MAX_ARGS {
                args.push(a);
            }
        }
        let ne = i.num(1);
        let mut env: Vec<Vec<u8>> = Vec::new();
        for _ in 0..ne {
            let l = i.num(2);
            env.push(trunc(&i.bytes(l)));
        }
        let nf = i.num(1);
        let mut f: Vec<(u64, u64, Vec<u8>, Vec<u8>)> = Vec::new();
        for _ in 0..nf {
            let k = i.num(1);
            let m = i.num(2);
            let l = i.num(2);
            let p = trunc(&i.bytes(l));
            let l = i.num(4);
            let data = i.bytes(l);
            f.push((k, m, p, data));
        }
        let sd = i.bytes(u64::MAX);

        let cq = getenv(b"CQ_WORK\0".as_ptr());
        let w: Vec<u8> = if cq.is_null() {
            format!("/tmp/cqh.{}", getppid()).into_bytes()
        } else {
            CStr::from_ptr(cq.cast()).to_bytes().to_vec()
        };
        let win = [&w[..], &b".in"[..]].concat();
        let wout = [&w[..], &b".out"[..]].concat();
        rm_rf(&w);
        rm_rf(&win);
        rm_rf(&wout);
        if mkdir(cz(&w).as_ptr(), 0o755) != 0 || chdir(cz(&w).as_ptr()) != 0 {
            _exit(0);
        }

        for x in &f {
            if !okp(&x.2) {
                continue;
            }
            let c = cz(&x.2);
            match x.0 {
                0 => {
                    let fd = open(c.as_ptr(), O_WRONLY | O_CREAT | O_TRUNC | O_NONBLOCK, 0o600u32);
                    if fd >= 0 {
                        wall(fd, &x.3);
                        close(fd);
                    }
                }
                1 => {
                    mkdir(c.as_ptr(), 0o700);
                }
                2 => {
                    mkfifo(c.as_ptr(), 0o600);
                }
                _ => {}
            }
        }
        for x in f.iter().rev() {
            if x.0 < 3 && okp(&x.2) {
                chmod(cz(&x.2).as_ptr(), (x.1 & 0o7777) as u32);
            }
        }

        match sk {
            0 => mv(open(b"/dev/null\0".as_ptr(), O_RDONLY), 0),
            1 => {
                let mut p = [0i32; 2];
                if pipe(p.as_mut_ptr()) == 0 {
                    if fork() == 0 {
                        close(p[0]);
                        close(1);
                        wall(p[1], &sd);
                        _exit(0);
                    }
                    close(p[1]);
                    mv(p[0], 0);
                }
            }
            2 => {
                let c = cz(&win);
                let fd = open(c.as_ptr(), O_WRONLY | O_CREAT | O_TRUNC, 0o644u32);
                if fd >= 0 {
                    wall(fd, &sd);
                    close(fd);
                }
                mv(open(c.as_ptr(), O_RDONLY), 0);
            }
            _ => {
                close(0);
            }
        }

        match ok {
            1 => {}
            2 => mv(open(b"/dev/null\0".as_ptr(), O_WRONLY), 1),
            3 => mv(open(b"/dev/full\0".as_ptr(), O_WRONLY), 1),
            4 => {
                close(1);
            }
            _ => {
                if ok == 5 && !f.is_empty() && okp(&f[(of % f.len() as u64) as usize].2) {
                    let c = cz(&f[(of % f.len() as u64) as usize].2);
                    mv(open(c.as_ptr(), O_WRONLY | O_NONBLOCK | if oa { O_APPEND } else { 0 }), 1);
                } else {
                    mv(open(cz(&wout).as_ptr(), O_WRONLY | O_CREAT | O_TRUNC, 0o644u32), 1);
                }
            }
        }

        let pp = getenv(b"PATH\0".as_ptr());
        let path = if pp.is_null() { None } else { Some(cz(CStr::from_ptr(pp.cast()).to_bytes())) };
        clearenv();
        if let Some(p) = &path {
            setenv(b"PATH\0".as_ptr(), p.as_ptr(), 1);
        }
        for e in &env {
            let (n, v) = match e.iter().position(|&c| c == b'=') {
                Some(k) => (&e[..k], &e[k + 1..]),
                None => (&e[..], &e[e.len()..]),
            };
            setenv(cz(n).as_ptr(), cz(v).as_ptr(), 1);
        }

        let mut t: usize = 0;
        pthread_create(&mut t, std::ptr::null(), watchdog, std::ptr::null_mut());

        let mut blob: Vec<u8> = Vec::new();
        let mut offs: Vec<usize> = Vec::new();
        for a in &args {
            offs.push(blob.len());
            blob.extend_from_slice(a);
            blob.push(0);
        }
        let base = Box::leak(blob.into_boxed_slice()).as_mut_ptr();
        for (k, o) in offs.iter().enumerate() {
            *argv.add(k + 1) = base.add(*o);
        }
        *argv.add(args.len() + 1) = std::ptr::null_mut();
    }
}

#[used]
#[unsafe(link_section = ".init_array")]
static FUZZ_HARNESS_INIT: extern "C" fn(i32, *mut *mut u8, *mut *mut u8) = init;
