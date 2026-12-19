/* Fuzzing harness for split: builds one run from the input on stdin, then calls split's own main. */
#include <config.h>
#include <dirent.h>
#include <fcntl.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>
/* call libc's own functions, not gnulib replacements */
#undef open
#undef close
#undef read
#undef write
#undef dup2
#undef pipe
#undef fork
#undef mkdir
#undef chdir
#undef unlink
#undef rmdir
#undef chmod
#undef mkfifo
#undef opendir
#undef readdir
#undef closedir
#undef getenv
#undef setenv
#undef clearenv
#undef getppid
#undef usleep
#undef malloc
#undef realloc
#undef free
#undef snprintf
#undef pthread_create
#undef strchr
#undef strcspn

#define MAX_ARGS 48 /* the Rust start code gives argv room for 48 arguments */

int __real_main (int argc, char **argv);

static unsigned char *in;
static size_t in_len, pos;
static char *args[MAX_ARGS + 2];

static void *xm (size_t n)
{
  void *p = malloc (n);
  if (!p) abort ();
  return p;
}

/* little-endian number; bytes past the end of the input read as 0 */
static unsigned long long num (int n)
{
  unsigned long long v = 0;
  for (int i = 0; i < n; i++, pos++)
    if (pos < in_len) v |= (unsigned long long) in[pos] << (8 * i);
  return v;
}

/* byte string of length n, cut to what is left of the input */
static char *bytes (unsigned long long n, size_t *len)
{
  size_t rem = pos < in_len ? in_len - pos : 0;
  if (n > rem) n = rem;
  char *s = xm (n + 1);
  if (n) memcpy (s, in + pos, n);
  s[n] = 0;
  pos += n;
  if (len) *len = n;
  return s;
}

static char *cat (const char *a, const char *b)
{
  size_t x = strlen (a), y = strlen (b);
  char *s = xm (x + y + 1);
  memcpy (s, a, x);
  memcpy (s + x, b, y + 1);
  return s;
}

static void wall (int fd, const char *p, size_t n)
{
  while (n)
    {
      ssize_t r = write (fd, p, n);
      if (r <= 0) break;
      p += r;
      n -= r;
    }
}

static void mv (int fd, int t)
{
  if (fd < 0) close (t);
  else if (fd != t) { dup2 (fd, t); close (fd); }
}

/* a file of the call is made only if relative, without "..", and not the folder itself */
static int okp (const char *p)
{
  if (*p == '/') return 0;
  int real = 0;
  for (;;)
    {
      size_t k = strcspn (p, "/");
      if (k == 2 && p[0] == '.' && p[1] == '.') return 0;
      if (k && !(k == 1 && *p == '.')) real = 1;
      if (!p[k]) return real;
      p += k + 1;
    }
}

static void rm_rf (const char *p)
{
  if (unlink (p) == 0) return;
  chmod (p, 0700);
  DIR *d = opendir (p);
  if (d)
    {
      struct dirent *e;
      while ((e = readdir (d)))
        if (strcmp (e->d_name, ".") && strcmp (e->d_name, ".."))
          {
            char *a = cat (p, "/"), *c = cat (a, e->d_name);
            rm_rf (c);
            free (a);
            free (c);
          }
      closedir (d);
    }
  rmdir (p);
}

static void *watchdog (void *a)
{
  (void) a;
  usleep (900000);
  _exit (0);
}

int __wrap_main (int argc, char **argv)
{
  (void) argc; (void) argv;
  size_t cap = 65536;
  in = xm (cap);
  for (;;)
    {
      if (in_len == cap) { cap *= 2; in = realloc (in, cap); if (!in) abort (); }
      ssize_t r = read (0, in + in_len, cap - in_len);
      if (r <= 0) break;
      in_len += r;
    }
  unsigned sk = num (1) % 4, ok = num (1) % 6;
  unsigned long long of = num (1);
  int oa = num (1) != 0;
  size_t na = num (1), n = 0;
  static char name[] = "split";
  args[0] = name;
  for (size_t i = 0; i < na; i++)
    {
      char *s = bytes (num (2), NULL);
      if (n < MAX_ARGS) args[++n] = s; else free (s);
    }
  args[n + 1] = NULL;
  size_t ne = num (1);
  char *env[256];
  for (size_t i = 0; i < ne; i++) env[i] = bytes (num (2), NULL);
  size_t nf = num (1);
  struct { unsigned kind, mode; char *path, *data; size_t dlen; } f[256];
  for (size_t i = 0; i < nf; i++)
    {
      f[i].kind = num (1);
      f[i].mode = num (2);
      f[i].path = bytes (num (2), NULL);
      f[i].data = bytes (num (4), &f[i].dlen);
    }
  size_t sp = pos < in_len ? pos : in_len, sdl = in_len - sp;
  const char *sd = (const char *) in + sp;

  const char *cq = getenv ("CQ_WORK");
  char *w;
  if (cq) w = cat (cq, "");
  else { w = xm (32); snprintf (w, 32, "/tmp/cqh.%d", (int) getppid ()); }
  char *win = cat (w, ".in"), *wout = cat (w, ".out");
  rm_rf (w); rm_rf (win); rm_rf (wout);
  if (mkdir (w, 0755) != 0 || chdir (w) != 0) _exit (0);

  for (size_t i = 0; i < nf; i++)
    {
      if (!okp (f[i].path)) continue;
      if (f[i].kind == 0)
        {
          int fd = open (f[i].path, O_WRONLY | O_CREAT | O_TRUNC | O_NONBLOCK, 0600);
          if (fd >= 0) { wall (fd, f[i].data, f[i].dlen); close (fd); }
        }
      else if (f[i].kind == 1) mkdir (f[i].path, 0700);
      else if (f[i].kind == 2) mkfifo (f[i].path, 0600);
    }
  for (size_t i = nf; i-- > 0;)
    if (f[i].kind < 3 && okp (f[i].path)) chmod (f[i].path, f[i].mode & 07777);

  if (sk == 0) mv (open ("/dev/null", O_RDONLY), 0);
  else if (sk == 1)
    {
      int p[2];
      if (pipe (p) == 0)
        {
          if (fork () == 0) { close (p[0]); close (1); wall (p[1], sd, sdl); _exit (0); }
          close (p[1]);
          mv (p[0], 0);
        }
    }
  else if (sk == 2)
    {
      int fd = open (win, O_WRONLY | O_CREAT | O_TRUNC, 0644);
      if (fd >= 0) { wall (fd, sd, sdl); close (fd); }
      mv (open (win, O_RDONLY), 0);
    }
  else close (0);

  if (ok == 2) mv (open ("/dev/null", O_WRONLY), 1);
  else if (ok == 3) mv (open ("/dev/full", O_WRONLY), 1);
  else if (ok == 4) close (1);
  else if (ok != 1)
    {
      if (ok == 5 && nf && okp (f[of % nf].path))
        mv (open (f[of % nf].path, O_WRONLY | O_NONBLOCK | (oa ? O_APPEND : 0)), 1);
      else
        mv (open (wout, O_WRONLY | O_CREAT | O_TRUNC, 0644), 1);
    }

  char *path = getenv ("PATH");
  path = path ? cat (path, "") : NULL;
  clearenv ();
  if (path) setenv ("PATH", path, 1);
  free (path);
  for (size_t i = 0; i < ne; i++)
    {
      char *eq = strchr (env[i], '=');
      if (eq) *eq++ = 0;
      setenv (env[i], eq ? eq : "", 1);
      free (env[i]);
    }

  for (size_t i = 0; i < nf; i++) { free (f[i].path); free (f[i].data); }
  free (in); in = NULL;
  free (w); free (win); free (wout);

  pthread_t t;
  pthread_create (&t, NULL, watchdog, NULL);
  return __real_main ((int) n + 1, args);
}
