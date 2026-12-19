// AFL++ harness for head: one input -> one run of the version's own main.
use core::sync::atomic::{AtomicPtr, Ordering};

unsafe extern "C" {
    fn read(fd: i32, buf: *mut u8, n: usize) -> isize;
    fn write(fd: i32, buf: *const u8, n: usize) -> isize;
    fn open(path: *const u8, flags: i32, ...) -> i32;
    fn openat(dfd: i32, path: *const u8, flags: i32, ...) -> i32;
    fn close(fd: i32) -> i32;
    fn dup2(a: i32, b: i32) -> i32;
    fn pipe(p: *mut i32) -> i32;
    fn fork() -> i32;
    fn _exit(c: i32) -> !;
    fn exit(c: i32) -> !;
    fn unlinkat(dfd: i32, p: *const u8, f: i32) -> i32;
    fn fchmodat(dfd: i32, p: *const u8, m: u32, f: i32) -> i32;
    fn fdopendir(fd: i32) -> *mut u8;
    fn readdir(d: *mut u8) -> *const u8;
    fn closedir(d: *mut u8) -> i32;
    fn mkdir(p: *const u8, m: u32) -> i32;
    fn chdir(p: *const u8) -> i32;
    fn chmod(p: *const u8, m: u32) -> i32;
    fn getenv(n: *const u8) -> *const u8;
    fn setenv(n: *const u8, v: *const u8, o: i32) -> i32;
    fn clearenv() -> i32;
    fn getppid() -> i32;
    fn strlen(s: *const u8) -> usize;
    fn pthread_create(t: *mut u64, a: *const u8, f: extern "C" fn(*mut u8) -> *mut u8, arg: *mut u8) -> i32;
    fn nanosleep(req: *const [i64; 2], rem: *mut [i64; 2]) -> i32;
}

const O_WRONLY: i32 = 1;
const O_CREAT: i32 = 0o100;
const O_EXCL: i32 = 0o200;
const O_TRUNC: i32 = 0o1000;
const O_APPEND: i32 = 0o2000;
const O_CLOEXEC: i32 = 0o2000000;
const O_PATH: i32 = 0o10000000;
const AT_FDCWD: i32 = -100;
const AT_REMOVEDIR: i32 = 0x200;

static KEEP: AtomicPtr<u8> = AtomicPtr::new(core::ptr::null_mut());

struct R<'a> {
    b: &'a [u8],
    p: usize,
}

impl<'a> R<'a> {
    fn num(&mut self, n: usize) -> u64 {
        let mut v = 0u64;
        for i in 0..n {
            if self.p < self.b.len() {
                v |= (self.b[self.p] as u64) << (8 * i);
                self.p += 1;
            }
        }
        v
    }
    fn bytes(&mut self, len: u64) -> &'a [u8] {
        let b: &'a [u8] = self.b;
        let r = ((b.len() - self.p) as u64).min(len) as usize;
        self.p += r;
        &b[self.p - r..self.p]
    }
}

fn cs(s: &[u8]) -> Vec<u8> {
    let mut v = s.to_vec();
    v.push(0);
    v
}

fn wr(fd: i32, mut s: &[u8]) {
    while !s.is_empty() {
        let r = unsafe { write(fd, s.as_ptr(), s.len()) };
        if r <= 0 {
            break;
        }
        s = &s[r as usize..];
    }
}

fn put(fd: i32, t: i32) {
    if fd >= 0 && fd != t {
        unsafe {
            dup2(fd, t);
            close(fd);
        }
    }
}

fn dotdot(p: &[u8]) -> bool {
    (0..p.len().saturating_sub(1)).any(|i| {
        p[i] == b'.' && p[i + 1] == b'.' && (i == 0 || p[i - 1] == b'/') && (i + 2 == p.len() || p[i + 2] == b'/')
    })
}

// Remove NAME under directory fd DFD, recursively, inside this process.
fn rm_at(dfd: i32, name: *const u8) {
    unsafe {
        if unlinkat(dfd, name, 0) == 0 || unlinkat(dfd, name, AT_REMOVEDIR) == 0 {
            return;
        }
        fchmodat(dfd, name, 0o700, 0);
        let fd = openat(dfd, name, O_CLOEXEC);
        if fd < 0 {
            return;
        }
        let d = fdopendir(fd);
        if d.is_null() {
            close(fd);
            return;
        }
        loop {
            let e = readdir(d);
            if e.is_null() {
                break;
            }
            let n = e.add(19);
            let s = core::slice::from_raw_parts(n, strlen(n));
            if s != b"." && s != b".." {
                rm_at(fd, n);
            }
        }
        closedir(d);
        unlinkat(dfd, name, AT_REMOVEDIR);
    }
}

extern "C" fn watch(_: *mut u8) -> *mut u8 {
    unsafe {
        let t: [i64; 2] = [0, 900_000_000];
        nanosleep(&t, core::ptr::null_mut());
        _exit(0)
    }
}

extern "C" fn fuzz_init(argc: i32, argv: *mut *mut u8, _envp: *mut *mut u8) {
    unsafe {
        let mut buf: Vec<u8> = Vec::with_capacity(1 << 16);
        loop {
            if buf.len() == buf.capacity() {
                buf.reserve(buf.capacity());
            }
            let l = buf.len();
            let r = read(0, buf.as_mut_ptr().add(l), buf.capacity() - l);
            if r <= 0 {
                break;
            }
            buf.set_len(l + r as usize);
        }

        let cw = getenv(b"CQ_WORK\0".as_ptr());
        let w0: Vec<u8> = if cw.is_null() {
            format!("/tmp/cqh.{}", getppid()).into_bytes()
        } else {
            core::slice::from_raw_parts(cw, strlen(cw)).to_vec()
        };
        let z = |s: &[u8], t: &[u8]| {
            let mut v = s.to_vec();
            v.extend_from_slice(t);
            v.push(0);
            v
        };
        let (w, win, wout) = (z(&w0, b""), z(&w0, b".in"), z(&w0, b".out"));
        let pe = getenv(b"PATH\0".as_ptr());
        let path = if pe.is_null() { None } else { Some(z(core::slice::from_raw_parts(pe, strlen(pe)), b"")) };
        rm_at(AT_FDCWD, w.as_ptr());
        rm_at(AT_FDCWD, win.as_ptr());
        rm_at(AT_FDCWD, wout.as_ptr());
        let od = open(b".\0".as_ptr(), O_PATH | O_CLOEXEC);
        if mkdir(w.as_ptr(), 0o700) != 0 || chdir(w.as_ptr()) != 0 {
            exit(0);
        }

        let mut r = R { b: &buf, p: 0 };
        let ik = r.num(1) % 4;
        let ok = r.num(1) % 6;
        let oi = r.num(1) as usize;
        let oa = r.num(1) != 0;
        let sl = r.num(8);
        let sd = r.bytes(sl);
        let ne = r.num(1);
        let mut env = Vec::new();
        for _ in 0..ne {
            let l = r.num(2);
            let n = cs(r.bytes(l));
            let l = r.num(2);
            env.push((n, cs(r.bytes(l))));
        }
        let na = r.num(1);
        let mut args: Vec<&[u8]> = Vec::new();
        for _ in 0..na {
            let l = r.num(2);
            args.push(r.bytes(l));
        }
        args.truncate(47);
        let nf = r.num(1);
        let mut files = Vec::new();
        for _ in 0..nf {
            let l = r.num(2);
            let p = cs(r.bytes(l));
            let k = r.num(1);
            let m = r.num(2) as u32;
            let l = r.num(8);
            files.push((p, k, m, r.bytes(l), false));
        }

        for f in files.iter_mut() {
            let e = f.0.iter().position(|&c| c == 0).unwrap();
            let t: &[u8] = &f.0[..e];
            if t.first() == Some(&b'/') || dotdot(t) {
                continue;
            }
            if f.1 == 1 {
                f.4 = mkdir(f.0.as_ptr(), 0o700) == 0;
            } else {
                let fd = open(f.0.as_ptr(), O_WRONLY | O_CREAT | O_EXCL | O_CLOEXEC, 0o600u32);
                if fd >= 0 {
                    f.4 = true;
                    wr(fd, f.3);
                    close(fd);
                }
            }
        }

        if ik == 0 {
            put(open(b"/dev/null\0".as_ptr(), 0), 0);
        } else if ik == 1 {
            let fd = openat(od, win.as_ptr(), O_WRONLY | O_CREAT | O_TRUNC | O_CLOEXEC, 0o600u32);
            if fd >= 0 {
                wr(fd, sd);
                close(fd);
            }
            put(openat(od, win.as_ptr(), 0), 0);
        } else if ik == 2 {
            let mut p = [0i32; 2];
            if pipe(p.as_mut_ptr()) == 0 {
                if fork() == 0 {
                    close(p[0]);
                    close(1);
                    wr(p[1], sd);
                    _exit(0);
                }
                close(p[1]);
                put(p[0], 0);
            }
        } else {
            close(0);
        }

        let af = if oa { O_APPEND } else { 0 };
        if ok == 0 {
            put(openat(od, wout.as_ptr(), O_WRONLY | O_CREAT | O_TRUNC | af, 0o644u32), 1);
        } else if ok == 1 {
            put(open(b"/dev/null\0".as_ptr(), O_WRONLY), 1);
        } else if ok == 2 {
            put(open(b"/dev/full\0".as_ptr(), O_WRONLY), 1);
        } else if ok == 4 {
            close(1);
        } else if ok == 5 && oi < files.len() {
            put(open(files[oi].0.as_ptr(), O_WRONLY | af), 1);
        }

        for f in files.iter().rev() {
            if f.4 {
                chmod(f.0.as_ptr(), f.2 & 0o7777);
            }
        }
        if od >= 0 {
            close(od);
        }

        clearenv();
        if let Some(p) = &path {
            setenv(b"PATH\0".as_ptr(), p.as_ptr(), 1);
        }
        for (n, v) in &env {
            setenv(n.as_ptr(), v.as_ptr(), 1);
        }

        let n = args.len().min((argc.max(1) - 1) as usize);
        let mut keep: Vec<u8> = Vec::new();
        let mut offs = Vec::new();
        for a in &args[..n] {
            offs.push(keep.len());
            keep.extend_from_slice(a);
            keep.push(0);
        }
        let k = keep.leak().as_mut_ptr();
        KEEP.store(k, Ordering::Relaxed);
        for (i, o) in offs.iter().enumerate() {
            *argv.add(1 + i) = k.add(*o);
        }
        *argv.add(1 + n) = core::ptr::null_mut();

        let mut t = 0u64;
        pthread_create(&mut t, core::ptr::null(), watch, core::ptr::null_mut());
    }
}

#[used]
#[unsafe(link_section = ".init_array")]
static FUZZ_HARNESS_INIT: extern "C" fn(i32, *mut *mut u8, *mut *mut u8) = fuzz_init;
