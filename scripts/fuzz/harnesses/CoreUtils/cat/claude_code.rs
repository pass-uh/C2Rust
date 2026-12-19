use core::ptr::{null, null_mut};

unsafe extern "C" {
    fn read(fd: i32, buf: *mut u8, n: usize) -> isize;
    fn write(fd: i32, buf: *const u8, n: usize) -> isize;
    fn open(path: *const u8, flags: i32, ...) -> i32;
    fn openat(dfd: i32, path: *const u8, flags: i32, ...) -> i32;
    fn close(fd: i32) -> i32;
    fn mkdir(path: *const u8, mode: u32) -> i32;
    fn chdir(path: *const u8) -> i32;
    fn chmod(path: *const u8, mode: u32) -> i32;
    fn fchmod(fd: i32, mode: u32) -> i32;
    fn unlinkat(dfd: i32, path: *const u8, flags: i32) -> i32;
    fn fdopendir(fd: i32) -> *mut u8;
    fn readdir(d: *mut u8) -> *const u8;
    fn rewinddir(d: *mut u8);
    fn closedir(d: *mut u8) -> i32;
    fn dirfd(d: *mut u8) -> i32;
    fn dup2(a: i32, b: i32) -> i32;
    fn pipe(p: *mut i32) -> i32;
    fn fork() -> i32;
    fn _exit(code: i32) -> !;
    fn getppid() -> i32;
    fn getenv(n: *const u8) -> *const u8;
    fn setenv(n: *const u8, v: *const u8, o: i32) -> i32;
    fn clearenv() -> i32;
    fn nanosleep(req: *const [i64; 2], rem: *mut [i64; 2]) -> i32;
    fn pthread_create(t: *mut u64, attr: *const u8, f: extern "C" fn(*mut u8) -> *mut u8, arg: *mut u8) -> i32;
    fn __errno_location() -> *mut i32;
    fn strlen(s: *const u8) -> usize;
}

const O_WRONLY: i32 = 1;
const O_CREAT: i32 = 0o100;
const O_TRUNC: i32 = 0o1000;
const O_APPEND: i32 = 0o2000;
#[cfg(target_arch = "aarch64")]
const O_DIRECTORY: i32 = 0o40000;
#[cfg(target_arch = "aarch64")]
const O_NOFOLLOW: i32 = 0o100000;
#[cfg(not(target_arch = "aarch64"))]
const O_DIRECTORY: i32 = 0o200000;
#[cfg(not(target_arch = "aarch64"))]
const O_NOFOLLOW: i32 = 0o400000;
const AT_FDCWD: i32 = -100;
const AT_REMOVEDIR: i32 = 0x200;

struct R {
    d: Vec<u8>,
    p: usize,
}

impl R {
    fn num(&mut self, n: usize) -> u64 {
        let mut v = 0u64;
        for i in 0..n {
            if self.p < self.d.len() {
                v |= (self.d[self.p] as u64) << (8 * i);
                self.p += 1;
            }
        }
        v
    }
    fn bytes(&mut self, n: usize) -> Vec<u8> {
        let l = (self.num(n) as usize).min(self.d.len() - self.p);
        let v = self.d[self.p..self.p + l].to_vec();
        self.p += l;
        v
    }
}

struct F {
    path: Vec<u8>,
    mode: u32,
    dir: bool,
    data: Vec<u8>,
    made: bool,
}

fn cstr(mut v: Vec<u8>) -> Vec<u8> {
    if let Some(i) = v.iter().position(|&b| b == 0) {
        v.truncate(i);
    }
    v.push(0);
    v
}

fn cdup(p: *const u8) -> Vec<u8> {
    let mut v = unsafe { core::slice::from_raw_parts(p, strlen(p)) }.to_vec();
    v.push(0);
    v
}

fn cat2(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut v = a[..a.len() - 1].to_vec();
    v.extend_from_slice(b);
    v.push(0);
    v
}

fn wall(fd: i32, d: &[u8]) {
    let mut o = 0;
    while o < d.len() {
        let k = unsafe { write(fd, d.as_ptr().add(o), d.len() - o) };
        if k <= 0 {
            break;
        }
        o += k as usize;
    }
}

fn safe(p: &[u8]) -> bool {
    if p.first() == Some(&b'/') {
        return false;
    }
    let mut real = false;
    for c in p.split(|&b| b == b'/') {
        if c == &b".."[..] {
            return false;
        }
        if !c.is_empty() && c != &b"."[..] {
            real = true;
        }
    }
    real
}

fn mkparents(p: &[u8]) {
    for i in 1..p.len() {
        if p[i] == b'/' {
            let mut q = p[..i].to_vec();
            q.push(0);
            unsafe { mkdir(q.as_ptr(), 0o755) };
        }
    }
}

fn rm_at(dfd: i32, name: *const u8) -> bool {
    unsafe {
        if unlinkat(dfd, name, 0) == 0 || *__errno_location() == 2 {
            return true;
        }
        let fd = openat(dfd, name, O_DIRECTORY | O_NOFOLLOW);
        if fd >= 0 {
            fchmod(fd, 0o700);
            let d = fdopendir(fd);
            if d.is_null() {
                close(fd);
            } else {
                let mut again = true;
                while again {
                    again = false;
                    rewinddir(d);
                    loop {
                        let e = readdir(d);
                        if e.is_null() {
                            break;
                        }
                        let n = e.add(19);
                        let s = core::slice::from_raw_parts(n, strlen(n));
                        if s != &b"."[..] && s != &b".."[..] && rm_at(dirfd(d), n) {
                            again = true;
                        }
                    }
                }
                closedir(d);
            }
        }
        unlinkat(dfd, name, AT_REMOVEDIR) == 0
    }
}

extern "C" fn wd(_a: *mut u8) -> *mut u8 {
    unsafe {
        let t = [1i64, 0];
        nanosleep(&t, null_mut());
        _exit(0)
    }
}

extern "C" fn fuzz_init(argc: i32, argv: *mut *mut u8, _envp: *mut *mut u8) {
    unsafe {
        let mut r = R { d: Vec::new(), p: 0 };
        let mut buf = vec![0u8; 65536];
        loop {
            let k = read(0, buf.as_mut_ptr(), buf.len());
            if k <= 0 {
                break;
            }
            r.d.extend_from_slice(&buf[..k as usize]);
        }
        let sk = r.num(1) % 4;
        let ko = r.num(1) % 6;
        let ofi = r.num(1) as usize;
        let oap = r.num(1) & 1;
        let na = (r.num(1) % 49) as usize;
        let args: Vec<Vec<u8>> = (0..na).map(|_| cstr(r.bytes(2))).collect();
        let ne = r.num(1) as usize;
        let env: Vec<Vec<u8>> = (0..2 * ne).map(|_| cstr(r.bytes(2))).collect();
        let nf = r.num(1) as usize;
        let mut fs: Vec<F> = Vec::new();
        for _ in 0..nf {
            let path = cstr(r.bytes(2));
            let mode = (r.num(2) & 0o7777) as u32;
            let dir = r.num(1) & 1 == 1;
            let data = r.bytes(4);
            fs.push(F { path, mode, dir, data, made: false });
        }
        let sd = &r.d[r.p..];

        let cq = getenv(b"CQ_WORK\0".as_ptr());
        let pa = getenv(b"PATH\0".as_ptr());
        let w = if cq.is_null() {
            let mut v = format!("/tmp/cqh.{}", getppid()).into_bytes();
            v.push(0);
            v
        } else {
            cdup(cq)
        };
        let path = if pa.is_null() { None } else { Some(cdup(pa)) };
        let wi = cat2(&w, b".in");
        let wo = cat2(&w, b".out");
        rm_at(AT_FDCWD, w.as_ptr());
        rm_at(AT_FDCWD, wi.as_ptr());
        rm_at(AT_FDCWD, wo.as_ptr());
        if mkdir(w.as_ptr(), 0o755) != 0 {
            _exit(0);
        }
        let mut sfd: i32 = -1;
        let mut ofd: i32 = -2;
        if sk == 2 {
            let fd = open(wi.as_ptr(), O_WRONLY | O_CREAT | O_TRUNC, 0o644u32);
            if fd >= 0 {
                wall(fd, sd);
                close(fd);
            }
            sfd = open(wi.as_ptr(), 0);
        }
        if ko == 0 {
            ofd = open(wo.as_ptr(), O_WRONLY | O_CREAT | O_TRUNC, 0o644u32);
        }
        if chdir(w.as_ptr()) != 0 {
            _exit(0);
        }
        for f in fs.iter_mut() {
            if !safe(&f.path[..f.path.len() - 1]) {
                continue;
            }
            mkparents(&f.path[..f.path.len() - 1]);
            f.made = true;
            if f.dir {
                mkdir(f.path.as_ptr(), 0o700);
            } else {
                let fd = open(f.path.as_ptr(), O_WRONLY | O_CREAT | O_TRUNC, 0o600u32);
                if fd >= 0 {
                    wall(fd, &f.data);
                    close(fd);
                }
            }
        }
        if ko == 2 {
            ofd = open(b"/dev/null\0".as_ptr(), O_WRONLY);
        }
        if ko == 3 {
            ofd = open(b"/dev/full\0".as_ptr(), O_WRONLY);
        }
        if ko == 4 {
            ofd = -1;
        }
        if ko == 5 {
            ofd = -1;
            if nf > 0 {
                let f = &fs[ofi % nf];
                if f.made && !f.dir {
                    ofd = open(f.path.as_ptr(), O_WRONLY | (if oap == 1 { O_APPEND } else { 0 }));
                }
            }
            if ofd < 0 {
                ofd = open(b"/dev/null\0".as_ptr(), O_WRONLY);
            }
        }
        for f in fs.iter().rev() {
            if f.made {
                chmod(f.path.as_ptr(), f.mode);
            }
        }
        clearenv();
        if let Some(p) = &path {
            setenv(b"PATH\0".as_ptr(), p.as_ptr(), 1);
        }
        for i in 0..ne {
            setenv(env[2 * i].as_ptr(), env[2 * i + 1].as_ptr(), 1);
        }
        if sk == 0 {
            sfd = open(b"/dev/null\0".as_ptr(), 0);
        }
        if sk == 1 {
            let mut p = [0i32; 2];
            if pipe(p.as_mut_ptr()) == 0 {
                if fork() == 0 {
                    close(p[0]);
                    close(1);
                    wall(p[1], sd);
                    _exit(0);
                }
                close(p[1]);
                sfd = p[0];
            }
        }
        if sfd >= 0 {
            if sfd != 0 {
                dup2(sfd, 0);
                close(sfd);
            }
        } else {
            close(0);
        }
        if ofd >= 0 {
            if ofd != 1 {
                dup2(ofd, 1);
                close(ofd);
            }
        } else if ofd == -1 {
            close(1);
        }
        let n = na.min(argc.max(1) as usize - 1);
        *argv = b"cat\0".to_vec().leak().as_mut_ptr();
        for (i, a) in args.into_iter().take(n).enumerate() {
            *argv.add(i + 1) = a.leak().as_mut_ptr();
        }
        *argv.add(n + 1) = null_mut();
        let mut t: u64 = 0;
        pthread_create(&mut t, null(), wd, null_mut());
    }
}

#[used]
#[unsafe(link_section = ".init_array")]
static FUZZ_HARNESS_INIT: extern "C" fn(i32, *mut *mut u8, *mut *mut u8) = fuzz_init;
