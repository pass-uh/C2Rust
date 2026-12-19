/* Fuzz harness for uniq (C): builds one run from the input, then calls the real main. */
#include <config.h>
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <dirent.h>
#include <unistd.h>
#include <sys/stat.h>
#include <sys/types.h>
#undef open
#undef close
#undef read
#undef write
#undef pipe
#undef fork
#undef dup2
#undef mkdir
#undef chdir
#undef chmod
#undef lstat
#undef unlink
#undef rmdir
#undef opendir
#undef readdir
#undef closedir
#undef malloc
#undef realloc
#undef free
#undef getenv
#undef setenv
#undef clearenv
#undef getppid
#undef getcwd
#undef snprintf
#undef strchr
#undef strcmp
#undef strlen
#undef memcpy

extern int __real_main (int, char **);
static unsigned char *in;
static size_t inlen, pos;
static char **keep_args;

static void *xm (size_t n) { void *p = malloc (n ? n : 1); if (!p) _exit (0); return p; }
static unsigned long rd (int k) { unsigned long v = 0; for (int i = 0; i < k; i++) if (pos < inlen) v |= (unsigned long) in[pos++] << (8 * i); return v; }
static const unsigned char *rb (size_t n, size_t *g) { size_t r = inlen - pos; if (n > r) n = r; const unsigned char *p = in + pos; pos += n; *g = n; return p; }
static char *cs (const unsigned char *p, size_t n) { char *s = xm (n + 1); memcpy (s, p, n); s[n] = 0; return s; }
static char *cat (const char *a, const char *b) { size_t x = strlen (a), y = strlen (b); char *s = xm (x + y + 1); memcpy (s, a, x); memcpy (s + x, b, y + 1); return s; }
static void wr (int fd, const unsigned char *p, size_t n) { while (n) { ssize_t r = write (fd, p, n); if (r < 0) { if (errno == EINTR) continue; return; } p += r; n -= r; } }

static int rmt (const char *p)
{
  struct stat st;
  if (lstat (p, &st) != 0) return errno == ENOENT ? 0 : -1;
  if (!S_ISDIR (st.st_mode)) return unlink (p);
  chmod (p, 0700);
  DIR *d = opendir (p);
  if (!d) return -1;
  int r = 0; struct dirent *e;
  while ((e = readdir (d)))
    {
      if (!strcmp (e->d_name, ".") || !strcmp (e->d_name, "..")) continue;
      char *a = cat (p, "/"), *c = cat (a, e->d_name);
      free (a);
      if (rmt (c)) r = -1;
      free (c);
    }
  closedir (d);
  return r ? r : rmdir (p);
}

static int skip (const char *p)
{
  if (!*p || *p == '/') return 1;
  int alldot = 1; const char *s = p;
  for (;;)
    {
      const char *e = strchr (s, '/');
      size_t l = e ? (size_t) (e - s) : strlen (s);
      if (l == 2 && s[0] == '.' && s[1] == '.') return 1;
      if (l && !(l == 1 && s[0] == '.')) alldot = 0;
      if (!e) break;
      s = e + 1;
    }
  return alldot;
}

static void mkpar (char *p) { for (char *s = p + 1; *s; s++) if (*s == '/') { *s = 0; mkdir (p, 0755); *s = '/'; } }

int
__wrap_main (int argc, char **argv)
{
  (void) argc; (void) argv;
  size_t cap = 65536, g, dl;
  in = xm (cap);
  for (;;)
    {
      if (inlen == cap) { unsigned char *t = realloc (in, cap * 2); if (!t) _exit (0); in = t; cap *= 2; }
      ssize_t r = read (0, in + inlen, cap - inlen);
      if (r < 0) { if (errno == EINTR) continue; break; }
      if (r == 0) break;
      inlen += r;
    }
  char pid[32];
  const char *cw = getenv ("CQ_WORK");
  if (!cw) { snprintf (pid, sizeof pid, "/tmp/cqh.%d", (int) getppid ()); cw = pid; }
  char *w = cat (cw, ""), *wi = cat (cw, ".in"), *wo = cat (cw, ".out");
  if (rmt (w) || rmt (wi) || rmt (wo) || mkdir (w, 0700) || chdir (w))
    _exit (0);
  unsigned sin = rd (1) % 4, sout = rd (1) % 6, sidx = rd (1), sapp = rd (1);
  int n = rd (1) % 49;
  char **av = xm (sizeof (char *) * (n + 2));
  av[0] = (char *) "uniq";
  for (int i = 0; i < n; i++) { size_t l = rd (2); const unsigned char *p = rb (l, &g); av[i + 1] = cs (p, g); }
  av[n + 1] = NULL;
  keep_args = av;
  int ne = rd (1);
  char **ev = xm (sizeof (char *) * (ne + 1));
  for (int i = 0; i < ne; i++) { size_t l = rd (2); const unsigned char *p = rb (l, &g); ev[i] = cs (p, g); }
  int nf = rd (1);
  char **fp = xm (sizeof (char *) * (nf + 1));
  unsigned *fm = xm (sizeof (unsigned) * (nf + 1));
  for (int i = 0; i < nf; i++)
    {
      size_t l = rd (2); const unsigned char *p = rb (l, &g);
      fp[i] = cs (p, g);
      unsigned kind = rd (1) % 2;
      fm[i] = rd (2) & 07777;
      size_t ln = rd (4); const unsigned char *d = rb (ln, &g);
      if (skip (fp[i])) continue;
      mkpar (fp[i]);
      if (kind) mkdir (fp[i], 0755);
      else { int fd = open (fp[i], O_WRONLY | O_CREAT | O_TRUNC, 0600); if (fd >= 0) { wr (fd, d, g); close (fd); } }
    }
  const unsigned char *sd = rb (inlen, &dl);
  for (int i = nf - 1; i >= 0; i--) if (!skip (fp[i])) chmod (fp[i], fm[i]);
  if (sin == 0)
    {
      int pf[2];
      if (pipe (pf) == 0)
        {
          if (dl <= 4096) wr (pf[1], sd, dl);
          else if (fork () == 0) { close (pf[0]); wr (pf[1], sd, dl); _exit (0); }
          close (pf[1]);
          dup2 (pf[0], 0);
          if (pf[0] != 0) close (pf[0]);
        }
    }
  else if (sin < 3)
    {
      int fd;
      if (sin == 1) { fd = open (wi, O_WRONLY | O_CREAT | O_TRUNC, 0644); if (fd >= 0) { wr (fd, sd, dl); close (fd); } fd = open (wi, O_RDONLY); }
      else fd = open ("/dev/null", O_RDONLY);
      if (fd < 0) close (0); else if (fd != 0) { dup2 (fd, 0); close (fd); }
    }
  const char *op = NULL; int ofl = O_WRONLY;
  if (sout == 1 || (sout == 5 && (nf == 0 || skip (fp[sidx % nf])))) { op = wo; ofl |= O_CREAT | O_TRUNC; }
  else if (sout == 2) op = "/dev/null";
  else if (sout == 3) op = "/dev/full";
  else if (sout == 5) { op = fp[sidx % nf]; if (sapp) ofl |= O_APPEND; }
  if (op) { int fd = open (op, ofl, 0644); if (fd < 0) close (1); else if (fd != 1) { dup2 (fd, 1); close (fd); } }
  if (sin == 3) close (0);
  if (sout == 4) close (1);
  const char *pa = getenv ("PATH"); char *pc = pa ? cat (pa, "") : NULL;
  clearenv ();
  if (pc) { setenv ("PATH", pc, 1); free (pc); }
  char cb[4096];
  for (int i = 0; i < ne; i++)
    {
      char *nm = ev[i], *eq = strchr (nm, '='); const char *v = "";
      if (eq) { *eq = 0; v = eq + 1; }
      if (!strcmp (nm, "PWD") && !strcmp (v, ".") && getcwd (cb, sizeof cb)) v = cb;
      setenv (nm, v, 1);
      free (ev[i]);
    }
  for (int i = 0; i < nf; i++) free (fp[i]);
  free (ev); free (fp); free (fm); free (w); free (wi); free (wo); free (in);
  in = NULL;
  return __real_main (n + 1, av);
}
