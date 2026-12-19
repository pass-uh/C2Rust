// Fuzzing harness: runs from .init_array before the version's main.
unsafe extern "C" {
    fn read(fd: i32, buf: *mut u8, n: usize) -> isize;
    fn write(fd: i32, buf: *const u8, n: usize) -> isize;
    fn open(path: *const u8, flags: i32, ...) -> i32;
    fn close(fd: i32) -> i32;
    fn dup2(a: i32, b: i32) -> i32;
    fn pipe(p: *mut i32) -> i32;
    fn mkdir(p: *const u8, m: u32) -> i32;
    fn rmdir(p: *const u8) -> i32;
    fn unlink(p: *const u8) -> i32;
    fn chdir(p: *const u8) -> i32;
    fn fchdir(fd: i32) -> i32;
    fn chmod(p: *const u8, m: u32) -> i32;
    fn opendir(p: *const u8) -> *mut u8;
    fn readdir(d: *mut u8) -> *const u8;
    fn closedir(d: *mut u8) -> i32;
    fn getenv(n: *const u8) -> *const u8;
    fn setenv(n: *const u8, v: *const u8, o: i32) -> i32;
    fn clearenv() -> i32;
    fn getppid() -> i32;
    fn exit(c: i32) -> !;
    fn __errno_location() -> *mut i32;
    fn strlen(s: *const u8) -> usize;
}

const O_RDONLY: i32 = 0;
const O_WRONLY: i32 = 1;
const O_CREAT: i32 = 0o100;
const O_TRUNC: i32 = 0o1000;
const O_APPEND: i32 = 0o2000;
const O_CLOEXEC: i32 = 0o2000000;
const ENOENT: i32 = 2;
const EISDIR: i32 = 21;
const DNAME_OFF: usize = 19;

fn errno() -> i32 {
    unsafe { *__errno_location() }
}

fn cs(b: &[u8]) -> Vec<u8> {
    let mut v = b.to_vec();
    v.push(0);
    v
}

fn wr(fd: i32, mut b: &[u8]) {
    while !b.is_empty() {
        let w = unsafe { write(fd, b.as_ptr(), b.len()) };
        if w <= 0 {
            return;
        }
        b = &b[w as usize..];
    }
}

fn to_fd(fd: i32, t: i32) {
    unsafe {
        if fd < 0 {
            close(t);
        } else if fd != t {
            dup2(fd, t);
            close(fd);
        }
    }
}

fn rm_inside() {
    unsafe {
        let d = opendir(b".\0".as_ptr());
        let mut names: Vec<Vec<u8>> = Vec::new();
        if !d.is_null() {
            loop {
                let e = readdir(d);
                if e.is_null() {
                    break;
                }
                let n = e.add(DNAME_OFF);
                let s = std::slice::from_raw_parts(n, strlen(n));
                if s == b"." || s == b".." {
                    continue;
                }
                names.push(cs(s));
            }
            closedir(d);
        }
        for n in names.iter() {
            rm_entry(n);
        }
    }
}

fn rm_entry(n: &[u8]) {
    unsafe {
        if unlink(n.as_ptr()) == 0 || errno() != EISDIR {
            return;
        }
        chmod(n.as_ptr(), 0o700);
        if chdir(n.as_ptr()) != 0 {
            return;
        }
        rm_inside();
        if chdir(b"..\0".as_ptr()) == 0 {
            rmdir(n.as_ptr());
        }
    }
}

fn rm_top(p: &[u8]) -> bool {
    unsafe {
        if unlink(p.as_ptr()) == 0 || errno() == ENOENT {
            return true;
        }
        if errno() != EISDIR {
            return false;
        }
        let o = open(b".\0".as_ptr(), O_RDONLY | O_CLOEXEC);
        if o < 0 {
            return false;
        }
        chmod(p.as_ptr(), 0o700);
        let mut r = false;
        if chdir(p.as_ptr()) == 0 {
            rm_inside();
            if fchdir(o) == 0 && rmdir(p.as_ptr()) == 0 {
                r = true;
            }
        }
        close(o);
        r
    }
}

struct Rec<'a> {
    tag: u8,
    aux: u32,
    name: &'a [u8],
    data: &'a [u8],
}

fn parse(b: &[u8]) -> Vec<Rec<'_>> {
    let mut p = b.len().min(3);
    let mut v = Vec::new();
    let int = |p: &mut usize, n: usize| -> u32 {
        let mut x = 0u32;
        for i in 0..n {
            if *p < b.len() {
                x |= (b[*p] as u32) << (8 * i);
                *p += 1;
            }
        }
        x
    };
    while p < b.len() {
        let tag = b[p] % 5;
        p += 1;
        let aux = int(&mut p, 2);
        let n = (int(&mut p, 2) as usize).min(b.len() - p);
        let name = &b[p..p + n];
        p += n;
        let n = (int(&mut p, 4) as usize).min(b.len() - p);
        let data = &b[p..p + n];
        p += n;
        v.push(Rec { tag, aux, name, data });
    }
    v
}

fn clean(p: &[u8]) -> Vec<u8> {
    let p = match p.iter().position(|&c| c == 0) {
        Some(i) => &p[..i],
        None => p,
    };
    let mut o = Vec::new();
    for c in p.split(|&x| x == b'/') {
        if c.is_empty() || c == b"." || c == b".." {
            continue;
        }
        if !o.is_empty() {
            o.push(b'/');
        }
        o.extend_from_slice(c);
    }
    o
}

extern "C" fn fuzz_init(_argc: i32, argv: *mut *mut u8, _envp: *mut *mut u8) {
    unsafe {
        let mut inp: Vec<u8> = Vec::new();
        let mut buf = [0u8; 65536];
        loop {
            let r = read(0, buf.as_mut_ptr(), buf.len());
            if r <= 0 {
                break;
            }
            inp.extend_from_slice(&buf[..r as usize]);
        }

        let cw = getenv(b"CQ_WORK\0".as_ptr());
        let w: Vec<u8> = if cw.is_null() {
            format!("/tmp/cqh.{}", getppid()).into_bytes()
        } else {
            std::slice::from_raw_parts(cw, strlen(cw)).to_vec()
        };
        if w.len() + 5 > 4096 {
            exit(0);
        }
        let wz = cs(&w);
        let mut wi = w.clone();
        wi.extend_from_slice(b".in\0");
        let mut wo = w.clone();
        wo.extend_from_slice(b".out\0");
        if !rm_top(&wz) || !rm_top(&wi) || !rm_top(&wo)
            || mkdir(wz.as_ptr(), 0o777) != 0 || chdir(wz.as_ptr()) != 0
        {
            exit(0);
        }

        let hdr = inp.len().min(3);
        let h = |i: usize| -> u8 { if i < hdr { inp[i] } else { 0 } };
        let recs = parse(&inp);

        // Files of the call.
        let mut fl: Vec<(Vec<u8>, u32, bool)> = Vec::new();
        for r in recs.iter() {
            if r.tag != 2 && r.tag != 3 {
                continue;
            }
            let c = clean(r.name);
            if c.is_empty() {
                continue;
            }
            for k in 0..c.len() {
                if c[k] == b'/' {
                    mkdir(cs(&c[..k]).as_ptr(), 0o700);
                }
            }
            let cz = cs(&c);
            if r.tag == 2 {
                let fd = open(cz.as_ptr(), O_WRONLY | O_CREAT | O_TRUNC | O_CLOEXEC, 0o600u32);
                if fd >= 0 {
                    wr(fd, r.data);
                    close(fd);
                }
            } else {
                mkdir(cz.as_ptr(), 0o700);
            }
            fl.push((cz, r.aux & 0o7777, r.tag == 2));
        }

        // Standard output.
        let regs: Vec<&Vec<u8>> = fl.iter().filter(|f| f.2).map(|f| &f.0).collect();
        let sk = h(1) % 7;
        if sk != 0 {
            let fd = match sk {
                2 => open(b"/dev/null\0".as_ptr(), O_WRONLY),
                3 => open(b"/dev/full\0".as_ptr(), O_WRONLY),
                4 => -1,
                5 | 6 if !regs.is_empty() => open(
                    regs[h(2) as usize % regs.len()].as_ptr(),
                    O_WRONLY | if sk == 6 { O_APPEND } else { 0 },
                ),
                _ => open(wo.as_ptr(), O_WRONLY | O_CREAT | O_TRUNC, 0o644u32),
            };
            to_fd(fd, 1);
        }

        // Modes, children before parents.
        for f in fl.iter().rev() {
            chmod(f.0.as_ptr(), f.1);
        }

        // Standard input.
        let sd = recs.iter().filter(|r| r.tag == 4);
        let fd = match h(0) % 4 {
            0 => {
                let mut p = [0i32; 2];
                if pipe(p.as_mut_ptr()) != 0 {
                    -1
                } else {
                    let mut left = 65536usize;
                    for r in sd {
                        let n = r.data.len().min(left);
                        wr(p[1], &r.data[..n]);
                        left -= n;
                    }
                    close(p[1]);
                    p[0]
                }
            }
            1 => {
                let o = open(wi.as_ptr(), O_WRONLY | O_CREAT | O_TRUNC | O_CLOEXEC, 0o644u32);
                if o >= 0 {
                    for r in sd {
                        wr(o, r.data);
                    }
                    close(o);
                }
                open(wi.as_ptr(), O_RDONLY)
            }
            2 => open(b"/dev/null\0".as_ptr(), O_RDONLY),
            _ => -1,
        };
        to_fd(fd, 0);

        // Environment.
        let pth = getenv(b"PATH\0".as_ptr());
        let pth = if pth.is_null() { None } else { Some(cs(std::slice::from_raw_parts(pth, strlen(pth)))) };
        clearenv();
        if let Some(p) = pth {
            setenv(b"PATH\0".as_ptr(), p.as_ptr(), 1);
        }
        for r in recs.iter().filter(|r| r.tag == 1) {
            let mut v: Vec<u8> = Vec::new();
            if r.aux & 1 != 0 {
                v.extend_from_slice(&w);
                if !r.data.is_empty() {
                    v.push(b'/');
                }
            }
            v.extend_from_slice(r.data);
            let nm = cs(r.name);
            let vz = cs(&v);
            setenv(nm.as_ptr(), vz.as_ptr(), 1);
        }

        // Arguments.
        let mut n = 0usize;
        for r in recs.iter().filter(|r| r.tag == 0) {
            if n == 47 {
                break;
            }
            n += 1;
            *argv.add(n) = Box::leak(cs(r.data).into_boxed_slice()).as_mut_ptr();
        }
        *argv.add(n + 1) = std::ptr::null_mut();
    }
}

#[used]
#[unsafe(link_section = ".init_array")]
static FUZZ_HARNESS_INIT: extern "C" fn(i32, *mut *mut u8, *mut *mut u8) = fuzz_init;
