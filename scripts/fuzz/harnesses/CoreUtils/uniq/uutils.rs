// Fuzz harness for uniq (Rust): runs from .init_array, sets up the run, writes argv in place.
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

unsafe extern "C" {
    fn read(fd: i32, buf: *mut u8, n: usize) -> isize;
    fn write(fd: i32, buf: *const u8, n: usize) -> isize;
    fn open(path: *const u8, flags: i32, ...) -> i32;
    fn close(fd: i32) -> i32;
    fn dup2(a: i32, b: i32) -> i32;
    fn pipe(fds: *mut i32) -> i32;
    fn fork() -> i32;
    fn _exit(code: i32) -> !;
    fn mkdir(path: *const u8, mode: u32) -> i32;
    fn chdir(path: *const u8) -> i32;
    fn chmod(path: *const u8, mode: u32) -> i32;
    fn getppid() -> i32;
    fn getenv(name: *const u8) -> *const u8;
    fn setenv(name: *const u8, val: *const u8, over: i32) -> i32;
    fn clearenv() -> i32;
    fn getcwd(buf: *mut u8, n: usize) -> *mut u8;
    fn strlen(s: *const u8) -> usize;
}

const O_WRONLY: i32 = 1;
const O_CREAT: i32 = 0o100;
const O_TRUNC: i32 = 0o1000;
const O_APPEND: i32 = 0o2000;

struct R<'a> {
    d: &'a [u8],
    p: usize,
}

impl<'a> R<'a> {
    fn n(&mut self, k: usize) -> u64 {
        let mut v = 0u64;
        for i in 0..k {
            if self.p < self.d.len() {
                v |= (self.d[self.p] as u64) << (8 * i);
                self.p += 1;
            }
        }
        v
    }
    fn b(&mut self, n: usize) -> &'a [u8] {
        let n = n.min(self.d.len() - self.p);
        let s = &self.d[self.p..self.p + n];
        self.p += n;
        s
    }
}

fn cs(b: &[u8]) -> Vec<u8> {
    let e = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    let mut v = b[..e].to_vec();
    v.push(0);
    v
}

fn bare(v: &[u8]) -> &[u8] {
    &v[..v.len() - 1]
}

fn pth(v: &[u8]) -> &Path {
    Path::new(std::ffi::OsStr::from_bytes(bare(v)))
}

fn errno() -> i32 {
    std::io::Error::last_os_error().raw_os_error().unwrap_or(0)
}

fn wr(fd: i32, mut d: &[u8]) {
    while !d.is_empty() {
        let r = unsafe { write(fd, d.as_ptr(), d.len()) };
        if r < 0 {
            if errno() == 4 {
                continue;
            }
            return;
        }
        d = &d[r as usize..];
    }
}

fn rmt(p: &Path) -> bool {
    let md = match std::fs::symlink_metadata(p) {
        Ok(m) => m,
        Err(e) => return e.kind() == std::io::ErrorKind::NotFound,
    };
    if !md.is_dir() {
        return std::fs::remove_file(p).is_ok();
    }
    let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o700));
    let rd = match std::fs::read_dir(p) {
        Ok(r) => r,
        Err(_) => return false,
    };
    let mut ok = true;
    for e in rd {
        match e {
            Ok(e) => {
                if !rmt(&e.path()) {
                    ok = false;
                }
            }
            Err(_) => ok = false,
        }
    }
    ok && std::fs::remove_dir(p).is_ok()
}

fn skip(v: &[u8]) -> bool {
    let p = bare(v);
    if p.is_empty() || p[0] == b'/' {
        return true;
    }
    let mut alldot = true;
    for c in p.split(|&x| x == b'/') {
        if c == b".." {
            return true;
        }
        if !c.is_empty() && c != b"." {
            alldot = false;
        }
    }
    alldot
}

fn mkpar(v: &mut Vec<u8>) {
    let l = v.len() - 1;
    for i in 1..l {
        if v[i] == b'/' {
            v[i] = 0;
            unsafe {
                mkdir(v.as_ptr(), 0o755);
            }
            v[i] = b'/';
        }
    }
}

extern "C" fn fuzz_harness_init(_argc: i32, argv: *mut *mut u8, _envp: *mut *mut u8) {
    unsafe {
        let mut inp: Vec<u8> = Vec::new();
        let mut buf = vec![0u8; 65536];
        loop {
            let r = read(0, buf.as_mut_ptr(), buf.len());
            if r < 0 {
                if errno() == 4 {
                    continue;
                }
                break;
            }
            if r == 0 {
                break;
            }
            inp.extend_from_slice(&buf[..r as usize]);
        }
        let cwp = getenv(b"CQ_WORK\0".as_ptr());
        let cw: Vec<u8> = if cwp.is_null() {
            format!("/tmp/cqh.{}", getppid()).into_bytes()
        } else {
            std::slice::from_raw_parts(cwp, strlen(cwp)).to_vec()
        };
        let cat = |s: &[u8]| -> Vec<u8> {
            let mut v = cw.clone();
            v.extend_from_slice(s);
            v.push(0);
            v
        };
        let (w, wi, wo) = (cat(b""), cat(b".in"), cat(b".out"));
        if !rmt(pth(&w)) || !rmt(pth(&wi)) || !rmt(pth(&wo)) || mkdir(w.as_ptr(), 0o700) != 0 || chdir(w.as_ptr()) != 0 {
            _exit(0);
        }
        let mut r = R { d: &inp, p: 0 };
        let sin = r.n(1) % 4;
        let sout = r.n(1) % 6;
        let sidx = r.n(1) as usize;
        let sapp = r.n(1);
        let n = (r.n(1) % 49) as usize;
        let mut av: Vec<*mut u8> = Vec::new();
        for _ in 0..n {
            let l = r.n(2) as usize;
            av.push(Box::leak(cs(r.b(l)).into_boxed_slice()).as_mut_ptr());
        }
        let ne = r.n(1) as usize;
        let mut ev: Vec<Vec<u8>> = Vec::new();
        for _ in 0..ne {
            let l = r.n(2) as usize;
            ev.push(cs(r.b(l)));
        }
        let nf = r.n(1) as usize;
        let mut fp: Vec<Vec<u8>> = Vec::new();
        let mut fm: Vec<u32> = Vec::new();
        for _ in 0..nf {
            let l = r.n(2) as usize;
            let mut p = cs(r.b(l));
            let kind = r.n(1) % 2;
            let mode = (r.n(2) & 0o7777) as u32;
            let ln = r.n(4) as usize;
            let d = r.b(ln);
            if !skip(&p) {
                mkpar(&mut p);
                if kind == 1 {
                    mkdir(p.as_ptr(), 0o755);
                } else {
                    let fd = open(p.as_ptr(), O_WRONLY | O_CREAT | O_TRUNC, 0o600u32);
                    if fd >= 0 {
                        wr(fd, d);
                        close(fd);
                    }
                }
            }
            fp.push(p);
            fm.push(mode);
        }
        let sd = r.b(inp.len());
        for i in (0..nf).rev() {
            if !skip(&fp[i]) {
                chmod(fp[i].as_ptr(), fm[i]);
            }
        }
        if sin == 0 {
            let mut pf = [0i32; 2];
            if pipe(pf.as_mut_ptr()) == 0 {
                if sd.len() <= 4096 {
                    wr(pf[1], sd);
                } else if fork() == 0 {
                    close(pf[0]);
                    wr(pf[1], sd);
                    _exit(0);
                }
                close(pf[1]);
                dup2(pf[0], 0);
                if pf[0] != 0 {
                    close(pf[0]);
                }
            }
        } else if sin < 3 {
            let fd = if sin == 1 {
                let f = open(wi.as_ptr(), O_WRONLY | O_CREAT | O_TRUNC, 0o644u32);
                if f >= 0 {
                    wr(f, sd);
                    close(f);
                }
                open(wi.as_ptr(), 0)
            } else {
                open(b"/dev/null\0".as_ptr(), 0)
            };
            if fd < 0 {
                close(0);
            } else if fd != 0 {
                dup2(fd, 0);
                close(fd);
            }
        }
        let mut op: Vec<u8> = Vec::new();
        let mut fl = O_WRONLY;
        if sout == 1 || (sout == 5 && (nf == 0 || skip(&fp[sidx % nf]))) {
            op = wo.clone();
            fl |= O_CREAT | O_TRUNC;
        } else if sout == 2 {
            op = b"/dev/null\0".to_vec();
        } else if sout == 3 {
            op = b"/dev/full\0".to_vec();
        } else if sout == 5 {
            op = fp[sidx % nf].clone();
            if sapp != 0 {
                fl |= O_APPEND;
            }
        }
        if !op.is_empty() {
            let fd = open(op.as_ptr(), fl, 0o644u32);
            if fd < 0 {
                close(1);
            } else if fd != 1 {
                dup2(fd, 1);
                close(fd);
            }
        }
        if sin == 3 {
            close(0);
        }
        if sout == 4 {
            close(1);
        }
        let pa = getenv(b"PATH\0".as_ptr());
        let pc: Option<Vec<u8>> = if pa.is_null() {
            None
        } else {
            let mut v = std::slice::from_raw_parts(pa, strlen(pa)).to_vec();
            v.push(0);
            Some(v)
        };
        clearenv();
        if let Some(v) = pc {
            setenv(b"PATH\0".as_ptr(), v.as_ptr(), 1);
        }
        let mut cb = [0u8; 4096];
        for e in &ev {
            let e = bare(e);
            let (mut nm, mut val) = match e.iter().position(|&c| c == b'=') {
                Some(i) => (e[..i].to_vec(), e[i + 1..].to_vec()),
                None => (e.to_vec(), Vec::new()),
            };
            nm.push(0);
            val.push(0);
            let mut vp = val.as_ptr();
            if nm == b"PWD\0" && val == b".\0" && !getcwd(cb.as_mut_ptr(), cb.len()).is_null() {
                vp = cb.as_ptr();
            }
            setenv(nm.as_ptr(), vp, 1);
        }
        *argv = b"uniq\0".as_ptr() as *mut u8;
        for (i, a) in av.iter().enumerate() {
            *argv.add(i + 1) = *a;
        }
        *argv.add(n + 1) = std::ptr::null_mut();
    }
}

#[used]
#[unsafe(link_section = ".init_array")]
static FUZZ_HARNESS_INIT: extern "C" fn(i32, *mut *mut u8, *mut *mut u8) = fuzz_harness_init;
